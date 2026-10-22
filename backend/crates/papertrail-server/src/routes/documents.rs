use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use axum::body::Body;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use chrono::Utc;
use papertrail_core::models::{
    ConfidenceBasis, Extraction, FieldValue, ProcessingStatus, Severity, ValidationSettings,
};
use papertrail_core::validation::{confidence_review_issues, validate, ValidationContext};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::AuthContext;
use crate::error::{ApiError, ApiResult, FieldError};
use crate::routes::auth::enforce;
use crate::routes::{
    money, report_has_blockers, require_workspace, AuditDto, DocumentDto, DocumentListItemDto,
    FieldDto, LineItemDto, ValidationDto,
};
use crate::services::documents::{self, DocumentFilters};
use crate::services::jobs;
use crate::services::{audit, ExtractionRunRow, FieldRow};
use crate::state::AppState;
use crate::storage::{
    detect_mime, object_key, safe_filename, sha256_hex, sign_file_url, verify_file_url,
};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/documents", get(list_documents).post(upload_documents))
        .route("/documents/{id}", get(get_document).delete(delete_document))
        .route("/documents/{id}/file-url", get(file_url))
        .route("/documents/{id}/fields", patch(correct_fields))
        .route("/documents/{id}/validate", post(rerun_validation))
        .route("/documents/{id}/retry", post(retry_processing))
        .route("/documents/{id}/approve", post(approve_document))
        .route("/documents/{id}/reject", post(reject_document))
        .route("/documents/{id}/activity", get(document_activity))
        .route("/files/{token}", get(download_signed_file))
}

#[derive(Deserialize)]
pub struct ListQuery {
    pub search: Option<String>,
    pub processing: Option<String>,
    pub review: Option<String>,
    pub document_type: Option<String>,
    pub validation: Option<String>,
    pub from: Option<chrono::NaiveDate>,
    pub to: Option<chrono::NaiveDate>,
    pub ids: Option<String>,
    pub approved_only: Option<bool>,
    pub needs_review: Option<bool>,
    pub failed: Option<bool>,
    pub has_duplicates: Option<bool>,
    pub sort: Option<String>,
    pub direction: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

fn split(value: Option<&String>) -> Vec<String> {
    value
        .map(|v| {
            v.split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

pub fn filters_from_query(q: &ListQuery) -> Result<DocumentFilters, ApiError> {
    let ids = match q.ids.as_deref().filter(|s| !s.is_empty()) {
        Some(raw) => raw
            .split(',')
            .map(|s| {
                Uuid::parse_str(s.trim())
                    .map_err(|_| ApiError::BadRequest("Invalid document id filter.".into()))
            })
            .collect::<Result<Vec<_>, _>>()?,
        None => Vec::new(),
    };
    if ids.len() > 200 {
        return Err(ApiError::BadRequest(
            "Too many document ids in filter.".into(),
        ));
    }
    let mut filters = DocumentFilters {
        search: q.search.clone(),
        processing: split(q.processing.as_ref()),
        review: split(q.review.as_ref()),
        document_types: split(q.document_type.as_ref()),
        validation: q.validation.clone(),
        from: q.from,
        to: q.to,
        ids,
        approved_only: q.approved_only.unwrap_or(false),
        needs_review: q.needs_review.unwrap_or(false),
        failed: q.failed.unwrap_or(false),
        has_duplicates: q.has_duplicates.unwrap_or(false),
        sort: q.sort.clone().unwrap_or_else(|| "created_at".into()),
        direction: q.direction.clone().unwrap_or_else(|| "desc".into()),
        page: q.page.unwrap_or(1),
        page_size: q.page_size.unwrap_or(25),
    };
    if filters.from.is_some() && filters.to.is_some() && filters.from > filters.to {
        return Err(ApiError::BadRequest(
            "The start date must be before the end date.".into(),
        ));
    }
    filters = filters.normalized();
    Ok(filters)
}

#[derive(Serialize)]
pub struct DocumentListResponse {
    pub items: Vec<DocumentListItemDto>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
    pub total_pages: i64,
}

async fn list_documents(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
    Query(query): Query<ListQuery>,
) -> ApiResult<Json<DocumentListResponse>> {
    let workspace = require_workspace(&ctx)?;
    let filters = filters_from_query(&query)?;
    let (rows, total) =
        documents::list_documents(&state.pool, workspace.workspace_id, &filters).await?;
    Ok(Json(DocumentListResponse {
        items: rows.into_iter().map(DocumentListItemDto::from).collect(),
        total,
        page: filters.page,
        page_size: filters.page_size,
        total_pages: ((total + filters.page_size - 1) / filters.page_size).max(1),
    }))
}

#[derive(Serialize)]
pub struct UploadResult {
    pub filename: String,
    pub document_id: Option<Uuid>,
    pub status: String,
    pub error: Option<String>,
}

async fn upload_documents(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
    mut multipart: Multipart,
) -> ApiResult<Response> {
    let workspace = require_workspace(&ctx)?;
    if !workspace.role.can_upload() {
        return Err(ApiError::Forbidden(
            "Reviewers cannot upload documents.".into(),
        ));
    }
    enforce(
        &state.limiter,
        &format!("upload:{}", ctx.user.id),
        120,
        3600,
    )?;
    enforce(
        &state.limiter,
        &format!("upload-ws:{}", workspace.workspace_id),
        600,
        3600,
    )?;

    // Phase 1: read the whole batch into memory before any storage or database
    // write. An over-limit or oversized batch must fail without leaving the
    // earlier files of that batch behind.
    let mut pending: Vec<(String, Vec<u8>)> = Vec::new();
    loop {
        let next = multipart
            .next_field()
            .await
            .map_err(|e| ApiError::BadRequest(format!("The upload could not be read: {e}")))?;
        let Some(field) = next else { break };
        let original_name = field.file_name().unwrap_or("document").to_string();
        if field.name().is_some_and(|n| n != "file" && n != "files") {
            continue;
        }
        if pending.len() >= state.config.max_files_per_upload {
            return Err(ApiError::BadRequest(format!(
                "Upload at most {} files at a time.",
                state.config.max_files_per_upload
            )));
        }
        let filename = safe_filename(&original_name);
        let mut bytes: Vec<u8> = Vec::new();
        let mut field = field;
        loop {
            let chunk = field
                .chunk()
                .await
                .map_err(|e| ApiError::BadRequest(format!("The upload could not be read: {e}")))?;
            let Some(chunk) = chunk else { break };
            if bytes.len() + chunk.len() > state.config.max_upload_bytes {
                return Err(ApiError::PayloadTooLarge(format!(
                    "{} exceeds the {} MB upload limit.",
                    filename,
                    state.config.max_upload_bytes / (1024 * 1024)
                )));
            }
            bytes.extend_from_slice(&chunk);
        }
        pending.push((filename, bytes));
    }

    if pending.is_empty() {
        return Err(ApiError::BadRequest(
            "No files were included in the upload.".into(),
        ));
    }

    // Phase 2: validate and persist. Invalid individual files are reported as
    // partial failures so the rest of the batch is still kept.
    let mut results: Vec<UploadResult> = Vec::with_capacity(pending.len());
    for (filename, bytes) in pending {
        if bytes.is_empty() {
            results.push(UploadResult {
                filename,
                document_id: None,
                status: "failed".into(),
                error: Some("The file is empty.".into()),
            });
            continue;
        }
        let Some(mime) = detect_mime(&bytes) else {
            results.push(UploadResult {
                filename,
                document_id: None,
                status: "failed".into(),
                error: Some("Unsupported file type. Upload a PDF, JPEG, PNG or WebP.".into()),
            });
            continue;
        };
        if mime == "application/pdf" {
            let tail = &bytes[bytes.len().saturating_sub(2048)..];
            if !tail.windows(5).any(|w| w == b"%%EOF") {
                results.push(UploadResult {
                    filename,
                    document_id: None,
                    status: "failed".into(),
                    error: Some("The PDF appears to be truncated or invalid.".into()),
                });
                continue;
            }
        }

        let doc_id = Uuid::new_v4();
        let key = object_key(doc_id, mime);
        if let Err(err) = state.storage.put(&key, mime, &bytes).await {
            tracing::error!(error = ?err, "document storage write failed");
            results.push(UploadResult {
                filename,
                document_id: None,
                status: "failed".into(),
                error: Some("The file could not be stored. Try again.".into()),
            });
            continue;
        }
        let sha = sha256_hex(&bytes);
        let stored = store_document(
            &state.pool,
            workspace.workspace_id,
            ctx.user.id,
            doc_id,
            &filename,
            &key,
            mime,
            bytes.len() as i64,
            &sha,
        )
        .await;
        match stored {
            Ok(()) => results.push(UploadResult {
                filename,
                document_id: Some(doc_id),
                status: "queued".into(),
                error: None,
            }),
            Err(err) => {
                let _ = state.storage.delete(&key).await;
                tracing::error!(error = ?err, "document record insert failed");
                results.push(UploadResult {
                    filename,
                    document_id: None,
                    status: "failed".into(),
                    error: Some("The document record could not be created.".into()),
                });
            }
        }
    }
    let successes = results.iter().filter(|r| r.document_id.is_some()).count();
    if successes == 0 {
        let errors = results
            .iter()
            .map(|r| FieldError::new(r.filename.clone(), r.error.clone().unwrap_or_default()))
            .collect();
        return Err(ApiError::Validation(errors));
    }
    let status = if successes == results.len() {
        StatusCode::CREATED
    } else {
        StatusCode::MULTI_STATUS
    };
    Ok((status, Json(json!({"results": results}))).into_response())
}

#[allow(clippy::too_many_arguments)]
async fn store_document(
    pool: &PgPool,
    workspace_id: Uuid,
    user_id: Uuid,
    doc_id: Uuid,
    filename: &str,
    key: &str,
    mime: &str,
    size: i64,
    sha: &str,
) -> Result<(), ApiError> {
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO documents
         (id, workspace_id, uploaded_by, original_filename, storage_path, mime_type,
          file_size_bytes, sha256, processing_status)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,'queued')",
    )
    .bind(doc_id)
    .bind(workspace_id)
    .bind(user_id)
    .bind(filename)
    .bind(key)
    .bind(mime)
    .bind(size)
    .bind(sha)
    .execute(&mut *tx)
    .await?;
    jobs::enqueue_process(&mut tx, workspace_id, doc_id).await?;
    audit::record(
        &mut *tx,
        workspace_id,
        Some(user_id),
        "document",
        Some(doc_id),
        "document.uploaded",
        json!({"filename": filename, "mime_type": mime, "file_size_bytes": size}),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

#[derive(Serialize)]
pub struct DuplicateLinkDto {
    pub id: Uuid,
    pub other_document_id: Uuid,
    pub other_filename: String,
    pub other_vendor: Option<String>,
    pub other_number: Option<String>,
    pub other_total: Option<String>,
    pub other_currency: Option<String>,
    pub other_date: Option<String>,
    pub score: i32,
    pub reasons: Vec<String>,
    pub status: String,
    pub created_at: chrono::DateTime<Utc>,
}

#[derive(Serialize)]
pub struct DetailResponse {
    pub document: DocumentDto,
    pub fields: Vec<FieldDto>,
    pub line_items: Vec<LineItemDto>,
    pub validations: Vec<ValidationDto>,
    pub extraction_runs: Vec<ExtractionRunRow>,
    pub duplicates: Vec<DuplicateLinkDto>,
    pub activity: Vec<AuditDto>,
    pub file_url: String,
    pub file_url_expires_at: chrono::DateTime<Utc>,
    pub approval_blockers: Vec<String>,
    pub can_approve: bool,
    pub can_override: bool,
    pub next_review_id: Option<Uuid>,
}

pub async fn build_detail(
    state: &AppState,
    ctx: &AuthContext,
    document_id: Uuid,
) -> ApiResult<DetailResponse> {
    let workspace = require_workspace(ctx)?;
    let doc = documents::fetch_document(&state.pool, workspace.workspace_id, document_id)
        .await?
        .ok_or_else(|| ApiError::NotFound("Document not found.".into()))?;
    let fields = documents::fields(&state.pool, doc.id).await?;
    let line_items = documents::line_items(&state.pool, doc.id).await?;
    let validations = documents::validations(&state.pool, doc.id).await?;
    let runs = documents::extraction_runs(&state.pool, doc.id).await?;
    let all_duplicates =
        documents::duplicate_candidates(&state.pool, workspace.workspace_id, None, 200).await?;
    let duplicates: Vec<DuplicateLinkDto> = all_duplicates
        .into_iter()
        .filter(|d| d.document_id == doc.id || d.candidate_document_id == doc.id)
        .map(|d| {
            let other_is_right = d.document_id == doc.id;
            let (other_id, filename, vendor, number, total, currency, date) = if other_is_right {
                (
                    d.candidate_document_id,
                    d.right_filename,
                    d.right_vendor,
                    d.right_number,
                    d.right_total,
                    d.right_currency,
                    d.right_date,
                )
            } else {
                (
                    d.document_id,
                    d.left_filename,
                    d.left_vendor,
                    d.left_number,
                    d.left_total,
                    d.left_currency,
                    d.left_date,
                )
            };
            let reasons = d
                .match_reasons
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            DuplicateLinkDto {
                id: d.id,
                other_document_id: other_id,
                other_filename: filename,
                other_vendor: vendor,
                other_number: number,
                other_total: money(total),
                other_currency: currency,
                other_date: date.map(|v| v.to_string()),
                score: d.match_score,
                reasons,
                status: d.status,
                created_at: d.created_at,
            }
        })
        .collect();

    let activity =
        documents::audit_events(&state.pool, workspace.workspace_id, Some(doc.id), 30, 0).await?;
    let critical_blockers: Vec<String> = validations
        .iter()
        .filter(|v| v.status == "failed" && v.severity == "critical")
        .map(|v| format!("{}: {}", v.rule_id, v.message))
        .collect();
    let file = sign_file_url(
        &state.config,
        doc.id,
        workspace.workspace_id,
        ctx.user.id,
        300,
    )
    .map_err(ApiError::internal)?;

    let next_review_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM documents
         WHERE workspace_id = $1 AND id <> $2 AND processing_status = 'review_required'
           AND review_status IN ('not_reviewed', 'in_review')
         ORDER BY created_at ASC LIMIT 1",
    )
    .bind(workspace.workspace_id)
    .bind(doc.id)
    .fetch_optional(&state.pool)
    .await?;

    Ok(DetailResponse {
        document: DocumentDto::from(doc),
        fields: fields.into_iter().map(FieldDto::from).collect(),
        line_items: line_items.into_iter().map(LineItemDto::from).collect(),
        validations: validations.into_iter().map(ValidationDto::from).collect(),
        extraction_runs: runs,
        duplicates,
        activity: activity.into_iter().map(AuditDto::from).collect(),
        file_url: file.url,
        file_url_expires_at: file.expires_at,
        approval_blockers: critical_blockers,
        can_approve: workspace.role.can_approve(),
        can_override: workspace.role.can_override_critical(),
        next_review_id,
    })
}

async fn get_document(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<DetailResponse>> {
    Ok(Json(build_detail(&state, &ctx, id).await?))
}

#[derive(Serialize)]
pub struct FileUrlResponse {
    pub url: String,
    pub expires_at: chrono::DateTime<Utc>,
}

async fn file_url(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<FileUrlResponse>> {
    let workspace = require_workspace(&ctx)?;
    documents::fetch_document(&state.pool, workspace.workspace_id, id)
        .await?
        .ok_or_else(|| ApiError::NotFound("Document not found.".into()))?;
    let file = sign_file_url(&state.config, id, workspace.workspace_id, ctx.user.id, 300)
        .map_err(ApiError::internal)?;
    Ok(Json(FileUrlResponse {
        url: file.url,
        expires_at: file.expires_at,
    }))
}

#[derive(Deserialize)]
pub struct Correction {
    pub field_key: String,
    pub value: Option<String>,
}

#[derive(Deserialize)]
pub struct CorrectionRequest {
    pub corrections: Vec<Correction>,
    pub note: Option<String>,
}

async fn correct_fields(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
    Path(id): Path<Uuid>,
    Json(body): Json<CorrectionRequest>,
) -> ApiResult<Json<DetailResponse>> {
    require_workspace(&ctx)?;
    if body.corrections.is_empty() {
        return Err(ApiError::BadRequest("No corrections were provided.".into()));
    }
    if body.corrections.len() > 20 {
        return Err(ApiError::BadRequest(
            "Too many fields in one correction.".into(),
        ));
    }
    let mut seen = HashSet::new();
    for correction in &body.corrections {
        if !seen.insert(correction.field_key.clone()) {
            return Err(ApiError::BadRequest(
                "Duplicate field in corrections.".into(),
            ));
        }
        if correction
            .value
            .as_deref()
            .is_some_and(|v| v.chars().count() > 500)
        {
            return Err(ApiError::Validation(vec![FieldError::new(
                correction.field_key.clone(),
                "Value is too long.",
            )]));
        }
    }
    if body
        .note
        .as_deref()
        .is_some_and(|n| n.chars().count() > 500)
    {
        return Err(ApiError::BadRequest("Note is too long.".into()));
    }
    if body.note.as_deref().map(str::trim).unwrap_or("").is_empty() {
        return Err(ApiError::Validation(vec![FieldError::new(
            "note",
            "Add a short note explaining each correction.",
        )]));
    }

    apply_corrections_and_validate(
        &state,
        &ctx,
        id,
        &body.corrections,
        body.note.as_deref(),
        true,
        "document.field_corrected",
    )
    .await?;
    Ok(Json(build_detail(&state, &ctx, id).await?))
}

async fn rerun_validation(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<DetailResponse>> {
    apply_corrections_and_validate(
        &state,
        &ctx,
        id,
        &[],
        None,
        false,
        "document.validation_rerun",
    )
    .await?;
    Ok(Json(build_detail(&state, &ctx, id).await?))
}

#[allow(clippy::too_many_arguments)]
async fn apply_corrections_and_validate(
    state: &AppState,
    ctx: &AuthContext,
    document_id: Uuid,
    corrections: &[Correction],
    note: Option<&str>,
    reset_review: bool,
    audit_action: &str,
) -> ApiResult<()> {
    let workspace = require_workspace(ctx)?;
    let settings = documents::settings(&state.pool, workspace.workspace_id).await?;
    let mut tx = state.pool.begin().await?;
    let doc = documents::fetch_document_for_update(&mut tx, workspace.workspace_id, document_id)
        .await?
        .ok_or_else(|| ApiError::NotFound("Document not found.".into()))?;
    if matches!(
        ProcessingStatus::parse(&doc.processing_status),
        Ok(ProcessingStatus::Queued
            | ProcessingStatus::Extracting
            | ProcessingStatus::Validating
            | ProcessingStatus::Uploaded)
    ) {
        return Err(ApiError::Conflict(
            "Wait for the current processing run to finish before editing.".into(),
        ));
    }
    let Some(mut extraction) = doc
        .extracted_data
        .as_ref()
        .and_then(|v| serde_json::from_value::<Extraction>(v.clone()).ok())
    else {
        return Err(ApiError::Conflict(
            "This document has no extracted data to review. Retry processing first.".into(),
        ));
    };

    let field_rows = sqlx::query_as::<_, FieldRow>(
        "SELECT id, field_key, original_value, current_value, confidence, confidence_basis,
                source_page, evidence, validation_status, validation_messages, human_modified, modified_at
         FROM document_fields WHERE document_id = $1",
    )
    .bind(document_id)
    .fetch_all(&mut *tx)
    .await?;
    let mut field_map: Vec<FieldValue> = field_rows
        .iter()
        .map(|f| FieldValue {
            field_key: f.field_key.clone(),
            original_value: f.original_value.clone(),
            current_value: f.current_value.clone(),
            confidence: f.confidence,
            confidence_basis: ConfidenceBasis::parse(&f.confidence_basis)
                .unwrap_or(ConfidenceBasis::Unavailable),
            source_page: f.source_page,
            evidence: f.evidence.clone(),
        })
        .collect();
    let previous_values: HashMap<&str, Option<String>> = field_rows
        .iter()
        .map(|f| (f.field_key.as_str(), f.current_value.clone()))
        .collect();
    let correction_note = if corrections.is_empty() {
        None
    } else {
        Some(
            note.map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| {
                    ApiError::Validation(vec![FieldError::new(
                        "note",
                        "Add a short note explaining each correction.",
                    )])
                })?,
        )
    };
    let mut changes: Vec<serde_json::Value> = Vec::with_capacity(corrections.len());

    for correction in corrections {
        papertrail_core::extraction::apply_correction(
            &mut extraction,
            &correction.field_key,
            correction.value.as_deref(),
        )
        .map_err(|message| {
            ApiError::Validation(vec![FieldError::new(correction.field_key.clone(), message)])
        })?;
        let previous_value = previous_values
            .get(correction.field_key.as_str())
            .cloned()
            .flatten();
        if let Some(field) = field_map
            .iter_mut()
            .find(|f| f.field_key == correction.field_key)
        {
            field.current_value = correction.value.clone();
        } else {
            field_map.push(FieldValue {
                field_key: correction.field_key.clone(),
                original_value: None,
                current_value: correction.value.clone(),
                confidence: None,
                confidence_basis: ConfidenceBasis::Unavailable,
                source_page: None,
                evidence: None,
            });
        }
        sqlx::query(
            "INSERT INTO document_fields
             (id, document_id, field_key, original_value, current_value, confidence, confidence_basis,
              human_modified, modified_by, modified_at)
             VALUES ($1,$2,$3,NULL,$4,NULL,'unavailable',TRUE,$5,now())
             ON CONFLICT (document_id, field_key) DO UPDATE SET
                current_value = EXCLUDED.current_value,
                human_modified = TRUE,
                modified_by = EXCLUDED.modified_by,
                modified_at = now(),
                updated_at = now()",
        )
        .bind(Uuid::new_v4())
        .bind(document_id)
        .bind(&correction.field_key)
        .bind(&correction.value)
        .bind(ctx.user.id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO document_field_corrections
             (id, document_id, field_key, previous_value, new_value, note, actor_id)
             VALUES ($1,$2,$3,$4,$5,$6,$7)",
        )
        .bind(Uuid::new_v4())
        .bind(document_id)
        .bind(&correction.field_key)
        .bind(&previous_value)
        .bind(&correction.value)
        .bind(correction_note)
        .bind(ctx.user.id)
        .execute(&mut *tx)
        .await?;
        changes.push(json!({
            "field_key": correction.field_key,
            "previous_value": previous_value,
            "new_value": correction.value,
        }));
    }

    papertrail_core::extraction::normalize_extraction(&mut extraction);
    let validation_settings: ValidationSettings = settings.validation_settings();
    let mut report = validate(
        &extraction,
        &ValidationContext {
            settings: &validation_settings,
            today: Utc::now().date_naive(),
        },
    );
    report
        .issues
        .extend(confidence_review_issues(&field_map, &validation_settings));
    let validation_status = if report
        .failed()
        .iter()
        .any(|i| matches!(i.severity, Severity::Critical | Severity::Error))
    {
        "invalid"
    } else if report.has_failures() {
        "warnings"
    } else {
        "valid"
    };
    let new_processing_status = if report.has_failures() {
        "review_required"
    } else {
        doc.processing_status.as_str()
    };
    let resetting_approval =
        reset_review && matches!(doc.review_status.as_str(), "approved" | "rejected");
    let new_review_status = if reset_review {
        "in_review"
    } else {
        doc.review_status.as_str()
    };
    let extracted_json = serde_json::to_value(&extraction)
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("serialize extraction: {e}")))?;

    sqlx::query(
        "UPDATE documents SET
            document_type = $1, vendor_name = $2, document_number = $3, document_date = $4,
            due_date = $5, currency = $6, subtotal = $7, tax_amount = $8, total_amount = $9,
            purchase_order_number = $10, payment_terms = $11, extracted_data = $12,
            validation_status = $13, processing_status = $14, review_status = $15,
            approved_at = CASE WHEN $16 THEN NULL ELSE approved_at END,
            approved_by = CASE WHEN $16 THEN NULL ELSE approved_by END,
            rejection_reason = CASE WHEN $16 THEN NULL ELSE rejection_reason END,
            updated_at = now()
         WHERE id = $17 AND workspace_id = $18",
    )
    .bind(extraction.document_type.as_str())
    .bind(&extraction.vendor.name)
    .bind(&extraction.document_number)
    .bind(extraction.document_date)
    .bind(extraction.due_date)
    .bind(&extraction.currency)
    .bind(extraction.subtotal)
    .bind(extraction.tax_amount)
    .bind(extraction.total_amount)
    .bind(&extraction.purchase_order_number)
    .bind(&extraction.payment_terms)
    .bind(&extracted_json)
    .bind(validation_status)
    .bind(new_processing_status)
    .bind(new_review_status)
    .bind(resetting_approval)
    .bind(document_id)
    .bind(workspace.workspace_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query("DELETE FROM validation_results WHERE document_id = $1")
        .bind(document_id)
        .execute(&mut *tx)
        .await?;
    for issue in report.issues.iter().filter(|i| i.status == "failed") {
        sqlx::query(
            "INSERT INTO validation_results
             (id, document_id, rule_id, field_key, severity, status, message,
              expected_value, actual_value, suggestion, rule_version)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
        )
        .bind(Uuid::new_v4())
        .bind(document_id)
        .bind(&issue.rule_id)
        .bind(&issue.field_key)
        .bind(issue.severity.as_str())
        .bind(&issue.status)
        .bind(&issue.message)
        .bind(&issue.expected_value)
        .bind(&issue.actual_value)
        .bind(&issue.suggestion)
        .bind(&issue.rule_version)
        .execute(&mut *tx)
        .await?;
    }

    let failing = report.failing_fields();
    for field in &field_map {
        let issues = failing.get(&field.field_key);
        let status = field_status(issues.map(|v| v.as_slice()));
        let messages = issues
            .map(|list| {
                json!(list
                    .iter()
                    .map(|i| json!({"rule_id": i.rule_id, "severity": i.severity.as_str(), "message": i.message}))
                    .collect::<Vec<_>>())
            })
            .unwrap_or_else(|| json!([]));
        sqlx::query(
            "UPDATE document_fields SET validation_status = $1, validation_messages = $2, updated_at = now()
             WHERE document_id = $3 AND field_key = $4",
        )
        .bind(status)
        .bind(messages)
        .bind(document_id)
        .bind(&field.field_key)
        .execute(&mut *tx)
        .await?;
    }

    let keys: Vec<&str> = corrections.iter().map(|c| c.field_key.as_str()).collect();
    audit::record(
        &mut *tx,
        workspace.workspace_id,
        Some(ctx.user.id),
        "document",
        Some(document_id),
        audit_action,
        json!({"fields": keys, "changes": changes, "note": correction_note}),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

fn field_status(issues: Option<&[&papertrail_core::models::ValidationIssue]>) -> &'static str {
    match issues {
        Some(list) if !list.is_empty() => {
            match list
                .iter()
                .map(|i| i.severity)
                .max()
                .unwrap_or(Severity::Info)
            {
                Severity::Critical => "critical",
                Severity::Error => "error",
                Severity::Warning => "warning",
                Severity::Info => "valid",
            }
        }
        _ => "valid",
    }
}

async fn retry_processing(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
    Path(id): Path<Uuid>,
) -> ApiResult<Response> {
    let workspace = require_workspace(&ctx)?;
    let mut tx = state.pool.begin().await?;
    let doc = documents::fetch_document_for_update(&mut tx, workspace.workspace_id, id)
        .await?
        .ok_or_else(|| ApiError::NotFound("Document not found.".into()))?;
    if doc.processing_status != "failed" {
        return Err(ApiError::Conflict(
            "Only documents with a failed processing run can be retried.".into(),
        ));
    }
    sqlx::query(
        "UPDATE documents SET processing_status = 'queued', processing_error = NULL,
            review_status = 'not_reviewed', rejection_reason = NULL, updated_at = now()
         WHERE id = $1",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    let enqueued = jobs::enqueue_process(&mut tx, workspace.workspace_id, id).await?;
    if !enqueued {
        return Err(ApiError::Conflict(
            "A processing job is already queued for this document.".into(),
        ));
    }
    audit::record(
        &mut *tx,
        workspace.workspace_id,
        Some(ctx.user.id),
        "document",
        Some(id),
        "processing.retry_requested",
        json!({}),
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::ACCEPTED, Json(json!({"status": "queued"}))).into_response())
}

#[derive(Deserialize)]
pub struct ApproveRequest {
    pub override_reason: Option<String>,
}

async fn approve_document(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
    Path(id): Path<Uuid>,
    Json(body): Json<ApproveRequest>,
) -> ApiResult<Json<DetailResponse>> {
    let workspace = require_workspace(&ctx)?;
    if !workspace.role.can_approve() {
        return Err(ApiError::Forbidden(
            "You do not have permission to approve documents.".into(),
        ));
    }
    let doc = documents::fetch_document(&state.pool, workspace.workspace_id, id)
        .await?
        .ok_or_else(|| ApiError::NotFound("Document not found.".into()))?;
    if doc.review_status == "approved" {
        return Ok(Json(build_detail(&state, &ctx, id).await?));
    }
    if !matches!(
        doc.processing_status.as_str(),
        "completed" | "review_required"
    ) {
        return Err(ApiError::Conflict(
            "This document cannot be approved until processing has completed.".into(),
        ));
    }
    let validations = documents::validations(&state.pool, id).await?;
    let blockers = report_has_blockers(&papertrail_core::validation::ValidationReport {
        issues: validations
            .iter()
            .filter(|v| v.status == "failed" && v.severity == "critical")
            .map(|v| papertrail_core::models::ValidationIssue {
                rule_id: v.rule_id.clone(),
                field_key: v.field_key.clone(),
                severity: Severity::Critical,
                status: "failed".into(),
                message: v.message.clone(),
                expected_value: None,
                actual_value: None,
                suggestion: None,
                rule_version: v.rule_version.clone(),
            })
            .collect(),
    });
    let override_reason = body
        .override_reason
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let mut waived = 0usize;
    if !blockers.is_empty() {
        if override_reason.is_none() {
            return Err(ApiError::Conflict(format!(
                "Critical validation failures must be explicitly overridden: {}",
                blockers.join("; ")
            )));
        }
        if !workspace.role.can_override_critical() {
            return Err(ApiError::Forbidden(
                "Only workspace owners and admins can override critical validation failures."
                    .into(),
            ));
        }
        if override_reason.is_some_and(|r| r.chars().count() < 10) {
            return Err(ApiError::Validation(vec![FieldError::new(
                "override_reason",
                "Explain the override in at least 10 characters.",
            )]));
        }
        waived = blockers.len();
    }
    let mut tx = state.pool.begin().await?;
    if waived > 0 {
        let updated = sqlx::query(
            "UPDATE validation_results SET status = 'waived'
             WHERE document_id = $1 AND status = 'failed' AND severity = 'critical'",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
        waived = updated.rows_affected() as usize;
        audit::record(
            &mut *tx,
            workspace.workspace_id,
            Some(ctx.user.id),
            "document",
            Some(id),
            "document.critical_override",
            json!({"reason": override_reason, "waived_count": waived}),
        )
        .await?;
    }
    let updated = sqlx::query(
        "UPDATE documents SET review_status = 'approved', processing_status = 'completed',
            approved_by = $1, approved_at = now(), rejection_reason = NULL, updated_at = now()
         WHERE id = $2 AND workspace_id = $3 AND review_status <> 'approved'",
    )
    .bind(ctx.user.id)
    .bind(id)
    .bind(workspace.workspace_id)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() != 1 {
        return Err(ApiError::Conflict(
            "The document could not be approved in its current state.".into(),
        ));
    }
    audit::record(
        &mut *tx,
        workspace.workspace_id,
        Some(ctx.user.id),
        "document",
        Some(id),
        "review.approved",
        json!({"override": waived > 0, "waived_count": waived}),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(build_detail(&state, &ctx, id).await?))
}

#[derive(Deserialize)]
pub struct RejectRequest {
    pub reason: String,
}

async fn reject_document(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
    Path(id): Path<Uuid>,
    Json(body): Json<RejectRequest>,
) -> ApiResult<Json<DetailResponse>> {
    let workspace = require_workspace(&ctx)?;
    if !workspace.role.can_approve() {
        return Err(ApiError::Forbidden(
            "You do not have permission to reject documents.".into(),
        ));
    }
    let reason = body.reason.trim();
    if reason.chars().count() < 3 || reason.chars().count() > 500 {
        return Err(ApiError::Validation(vec![FieldError::new(
            "reason",
            "Provide a reason between 3 and 500 characters.",
        )]));
    }
    let doc = documents::fetch_document(&state.pool, workspace.workspace_id, id)
        .await?
        .ok_or_else(|| ApiError::NotFound("Document not found.".into()))?;
    if !matches!(
        doc.processing_status.as_str(),
        "completed" | "review_required"
    ) {
        return Err(ApiError::Conflict(
            "This document cannot be rejected yet.".into(),
        ));
    }
    let mut tx = state.pool.begin().await?;
    sqlx::query(
        "UPDATE documents SET review_status = 'rejected', rejection_reason = $1,
            approved_at = NULL, approved_by = NULL, updated_at = now()
         WHERE id = $2 AND workspace_id = $3",
    )
    .bind(reason)
    .bind(id)
    .bind(workspace.workspace_id)
    .execute(&mut *tx)
    .await?;
    audit::record(
        &mut *tx,
        workspace.workspace_id,
        Some(ctx.user.id),
        "document",
        Some(id),
        "review.rejected",
        json!({"reason": reason}),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(build_detail(&state, &ctx, id).await?))
}

async fn document_activity(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Vec<AuditDto>>> {
    let workspace = require_workspace(&ctx)?;
    documents::fetch_document(&state.pool, workspace.workspace_id, id)
        .await?
        .ok_or_else(|| ApiError::NotFound("Document not found.".into()))?;
    let rows =
        documents::audit_events(&state.pool, workspace.workspace_id, Some(id), 100, 0).await?;
    Ok(Json(rows.into_iter().map(AuditDto::from).collect()))
}

async fn delete_document(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let workspace = require_workspace(&ctx)?;
    if !workspace.role.can_manage_workspace() {
        return Err(ApiError::Forbidden(
            "Only workspace owners and admins can delete documents.".into(),
        ));
    }
    let doc = documents::fetch_document(&state.pool, workspace.workspace_id, id)
        .await?
        .ok_or_else(|| ApiError::NotFound("Document not found.".into()))?;
    let mut tx = state.pool.begin().await?;
    sqlx::query("DELETE FROM documents WHERE id = $1 AND workspace_id = $2")
        .bind(id)
        .bind(workspace.workspace_id)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut *tx,
        workspace.workspace_id,
        Some(ctx.user.id),
        "document",
        Some(id),
        "document.deleted",
        json!({"filename": doc.original_filename}),
    )
    .await?;
    tx.commit().await?;
    if let Err(err) = state.storage.delete(&doc.storage_path).await {
        tracing::error!(error = ?err, document_id = %id, "orphan object could not be deleted");
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn download_signed_file(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
    Path(token): Path<String>,
) -> ApiResult<Response> {
    let verified = verify_file_url(&state.config.signing_secret, &token)
        .ok_or_else(|| ApiError::Forbidden("This file link is invalid or has expired.".into()))?;
    if verified.user_id != ctx.user.id
        || !ctx
            .memberships
            .iter()
            .any(|m| m.workspace_id == verified.workspace_id)
    {
        return Err(ApiError::Forbidden(
            "This file link is not valid for your session.".into(),
        ));
    }
    let doc = documents::fetch_document(&state.pool, verified.workspace_id, verified.document_id)
        .await?
        .ok_or_else(|| ApiError::NotFound("Document not found.".into()))?;
    let bytes = state
        .storage
        .get(&doc.storage_path)
        .await
        .map_err(|err| {
            tracing::error!(error = %err, storage_path = %doc.storage_path, root = ?state.config.storage_root, "stored file read failed");
            ApiError::NotFound("The stored file is unavailable.".into())
        })?;
    let disposition = format!(
        "inline; filename=\"{}\"",
        doc.original_filename.replace('"', "")
    );
    let mut response = Response::new(Body::from(bytes));
    *response.status_mut() = StatusCode::OK;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&doc.mime_type)
            .unwrap_or(HeaderValue::from_static("application/octet-stream")),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&disposition).unwrap_or(HeaderValue::from_static("inline")),
    );
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    headers.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    headers.insert("x-frame-options", HeaderValue::from_static("SAMEORIGIN"));
    Ok(response)
}
