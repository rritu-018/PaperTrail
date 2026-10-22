use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::Row;
use uuid::Uuid;

use crate::auth::AuthContext;
use crate::error::{ApiError, ApiResult, FieldError};
use crate::routes::auth::enforce;
use crate::routes::documents::filters_from_query;
use crate::routes::{money, require_workspace, AuditDto};
use crate::services::documents::{self, DocumentFilters};
use crate::services::{audit, ExportRow};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/review", get(review_queue))
        .route("/duplicates", get(list_duplicates))
        .route("/duplicates/{id}/resolve", post(resolve_duplicate))
        .route("/exports", get(list_exports).post(create_export))
        .route("/exports/{id}/download", get(download_export))
        .route("/activity", get(activity))
        .route("/dashboard", get(dashboard))
}

#[derive(Serialize)]
pub struct ReviewQueueResponse {
    pub items: Vec<crate::routes::DocumentListItemDto>,
    pub total: i64,
    pub pending: i64,
    pub in_review: i64,
    pub failed: i64,
}

async fn review_queue(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
    Query(query): Query<crate::routes::documents::ListQuery>,
) -> ApiResult<Json<ReviewQueueResponse>> {
    let workspace = require_workspace(&ctx)?;
    let mut filters = filters_from_query(&query)?;
    filters.needs_review = true;
    filters.sort = "created_at".into();
    filters.direction = "asc".into();
    let (rows, total) =
        documents::list_documents(&state.pool, workspace.workspace_id, &filters).await?;
    let counts: (i64, i64, i64) = sqlx::query_as(
        "SELECT
            count(*) FILTER (WHERE processing_status = 'review_required'
                AND review_status IN ('not_reviewed','in_review'))::bigint,
            count(*) FILTER (WHERE processing_status = 'review_required'
                AND review_status = 'in_review')::bigint,
            count(*) FILTER (WHERE processing_status = 'failed')::bigint
         FROM documents WHERE workspace_id = $1",
    )
    .bind(workspace.workspace_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ReviewQueueResponse {
        items: rows
            .into_iter()
            .map(crate::routes::DocumentListItemDto::from)
            .collect(),
        total,
        pending: counts.0,
        in_review: counts.1,
        failed: counts.2,
    }))
}

#[derive(Serialize)]
pub struct DuplicateSideDto {
    pub id: Uuid,
    pub filename: String,
    pub vendor_name: Option<String>,
    pub document_number: Option<String>,
    pub total_amount: Option<String>,
    pub currency: Option<String>,
    pub document_date: Option<String>,
    pub processing_status: String,
    pub review_status: String,
}

#[derive(Serialize)]
pub struct DuplicateDto {
    pub id: Uuid,
    pub document: DuplicateSideDto,
    pub candidate: DuplicateSideDto,
    pub match_score: i32,
    pub match_reasons: Vec<String>,
    pub status: String,
    pub resolved_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

impl From<crate::services::DuplicateCandidateRow> for DuplicateDto {
    fn from(d: crate::services::DuplicateCandidateRow) -> Self {
        let reasons = d
            .match_reasons
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        Self {
            id: d.id,
            document: DuplicateSideDto {
                id: d.document_id,
                filename: d.left_filename,
                vendor_name: d.left_vendor,
                document_number: d.left_number,
                total_amount: money(d.left_total),
                currency: d.left_currency,
                document_date: d.left_date.map(|v| v.to_string()),
                processing_status: d.left_processing_status,
                review_status: d.left_review_status,
            },
            candidate: DuplicateSideDto {
                id: d.candidate_document_id,
                filename: d.right_filename,
                vendor_name: d.right_vendor,
                document_number: d.right_number,
                total_amount: money(d.right_total),
                currency: d.right_currency,
                document_date: d.right_date.map(|v| v.to_string()),
                processing_status: d.right_processing_status,
                review_status: d.right_review_status,
            },
            match_score: d.match_score,
            match_reasons: reasons,
            status: d.status,
            resolved_at: d.resolved_at,
            created_at: d.created_at,
        }
    }
}

#[derive(Deserialize)]
pub struct DuplicateQuery {
    pub status: Option<String>,
    pub limit: Option<i64>,
}

async fn list_duplicates(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
    Query(query): Query<DuplicateQuery>,
) -> ApiResult<Json<Vec<DuplicateDto>>> {
    let workspace = require_workspace(&ctx)?;
    if let Some(status) = &query.status {
        papertrail_core::models::DuplicateStatus::parse(status)
            .map_err(|_| ApiError::BadRequest("Invalid duplicate status.".into()))?;
    }
    let rows = documents::duplicate_candidates(
        &state.pool,
        workspace.workspace_id,
        query.status.as_deref(),
        query.limit.unwrap_or(100).clamp(1, 200),
    )
    .await?;
    Ok(Json(rows.into_iter().map(DuplicateDto::from).collect()))
}

#[derive(Deserialize)]
pub struct ResolveDuplicateRequest {
    pub resolution: String,
}

async fn resolve_duplicate(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
    Path(id): Path<Uuid>,
    Json(body): Json<ResolveDuplicateRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let workspace = require_workspace(&ctx)?;
    let resolution =
        papertrail_core::models::DuplicateStatus::parse(&body.resolution).map_err(|_| {
            ApiError::BadRequest("Resolution must be confirmed, not_duplicate, or deferred.".into())
        })?;
    if resolution == papertrail_core::models::DuplicateStatus::Pending {
        return Err(ApiError::BadRequest("Choose a resolution.".into()));
    }
    let _row = sqlx::query(
        "SELECT document_id, candidate_document_id FROM duplicate_candidates
         WHERE id = $1 AND workspace_id = $2",
    )
    .bind(id)
    .bind(workspace.workspace_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| ApiError::NotFound("Duplicate candidate not found.".into()))?;
    let mut tx = state.pool.begin().await?;
    sqlx::query(
        "UPDATE duplicate_candidates
         SET status = $1, resolved_by = $2, resolved_at = now(), updated_at = now()
         WHERE id = $3 AND workspace_id = $4",
    )
    .bind(resolution.as_str())
    .bind(ctx.user.id)
    .bind(id)
    .bind(workspace.workspace_id)
    .execute(&mut *tx)
    .await?;
    let action = match resolution {
        papertrail_core::models::DuplicateStatus::Confirmed => "duplicate.confirmed",
        papertrail_core::models::DuplicateStatus::NotDuplicate => "duplicate.dismissed",
        _ => "duplicate.deferred",
    };
    audit::record(
        &mut *tx,
        workspace.workspace_id,
        Some(ctx.user.id),
        "duplicate",
        Some(id),
        action,
        json!({"status": resolution.as_str()}),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"id": id, "status": resolution.as_str()})))
}

#[derive(Serialize)]
pub struct ExportDto {
    pub id: Uuid,
    pub format: String,
    pub filter_metadata: serde_json::Value,
    pub status: String,
    pub row_count: Option<i32>,
    pub error_message: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub completed_at: Option<chrono::DateTime<chrono::Utc>>,
    pub requested_by_name: Option<String>,
}

impl From<ExportRow> for ExportDto {
    fn from(e: ExportRow) -> Self {
        Self {
            id: e.id,
            format: e.format,
            filter_metadata: e.filter_metadata,
            status: e.status,
            row_count: e.row_count,
            error_message: e.error_message,
            created_at: e.created_at,
            completed_at: e.completed_at,
            requested_by_name: e.requested_by_name,
        }
    }
}

#[derive(Deserialize)]
pub struct CreateExportRequest {
    #[serde(default)]
    pub filters: crate::services::ExportFilters,
}

async fn create_export(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
    Json(body): Json<CreateExportRequest>,
) -> ApiResult<Response> {
    let workspace = require_workspace(&ctx)?;
    enforce(&state.limiter, &format!("export:{}", ctx.user.id), 30, 3600)?;
    if body.filters.document_ids.len() > 200 {
        return Err(ApiError::Validation(vec![FieldError::new(
            "document_ids",
            "Select at most 200 documents per export.",
        )]));
    }
    let metadata = serde_json::to_value(&body.filters)
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("serialize export filters: {e}")))?;
    let export_id = Uuid::new_v4();
    let mut tx = state.pool.begin().await?;
    sqlx::query(
        "INSERT INTO exports (id, workspace_id, requested_by, format, filter_metadata, status)
         VALUES ($1, $2, $3, 'csv', $4, 'queued')",
    )
    .bind(export_id)
    .bind(workspace.workspace_id)
    .bind(ctx.user.id)
    .bind(&metadata)
    .execute(&mut *tx)
    .await?;
    crate::services::jobs::enqueue_export(&mut tx, workspace.workspace_id, export_id).await?;
    audit::record(
        &mut *tx,
        workspace.workspace_id,
        Some(ctx.user.id),
        "export",
        Some(export_id),
        "export.requested",
        json!({"format": "csv", "filters": metadata}),
    )
    .await?;
    tx.commit().await?;
    Ok((
        StatusCode::ACCEPTED,
        Json(json!({"id": export_id, "status": "queued"})),
    )
        .into_response())
}

async fn list_exports(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
) -> ApiResult<Json<Vec<ExportDto>>> {
    let workspace = require_workspace(&ctx)?;
    let rows = sqlx::query_as::<_, ExportRow>(
        "SELECT e.id, e.format, e.filter_metadata, e.status, e.row_count, e.error_message,
                e.created_at, e.completed_at, u.display_name AS requested_by_name
         FROM exports e LEFT JOIN users u ON u.id = e.requested_by
         WHERE e.workspace_id = $1 ORDER BY e.created_at DESC LIMIT 100",
    )
    .bind(workspace.workspace_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows.into_iter().map(ExportDto::from).collect()))
}

async fn download_export(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
    Path(id): Path<Uuid>,
) -> ApiResult<Response> {
    let workspace = require_workspace(&ctx)?;
    let row = sqlx::query(
        "SELECT status, storage_path, created_at FROM exports WHERE id = $1 AND workspace_id = $2",
    )
    .bind(id)
    .bind(workspace.workspace_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| ApiError::NotFound("Export not found.".into()))?;
    let status: String = row.get("status");
    if status != "completed" {
        return Err(ApiError::Conflict("This export is not ready yet.".into()));
    }
    let path: Option<String> = row.get("storage_path");
    let path = path
        .ok_or_else(|| ApiError::Internal(anyhow::anyhow!("completed export has no artifact")))?;
    let bytes = state
        .storage
        .get(&path)
        .await
        .map_err(|_| ApiError::NotFound("The export artifact is unavailable.".into()))?;
    let created_at: chrono::DateTime<chrono::Utc> = row.get("created_at");
    let filename = format!("papertrail-export-{}.csv", created_at.format("%Y%m%d-%H%M"));
    let mut response = Response::new(axum::body::Body::from(bytes));
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!("attachment; filename=\"{filename}\""))
            .unwrap_or(HeaderValue::from_static("attachment")),
    );
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    audit::record(
        &state.pool,
        workspace.workspace_id,
        Some(ctx.user.id),
        "export",
        Some(id),
        "export.downloaded",
        json!({}),
    )
    .await?;
    Ok(response)
}

#[derive(Deserialize)]
pub struct ActivityQuery {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
    pub entity_id: Option<Uuid>,
}

#[derive(Serialize)]
pub struct ActivityResponse {
    pub items: Vec<AuditDto>,
    pub limit: i64,
    pub offset: i64,
}

async fn activity(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
    Query(query): Query<ActivityQuery>,
) -> ApiResult<Json<ActivityResponse>> {
    let workspace = require_workspace(&ctx)?;
    let limit = query.limit.unwrap_or(50).clamp(1, 100);
    let offset = query.offset.unwrap_or(0).max(0);
    let rows = documents::audit_events(
        &state.pool,
        workspace.workspace_id,
        query.entity_id,
        limit,
        offset,
    )
    .await?;
    Ok(Json(ActivityResponse {
        items: rows.into_iter().map(AuditDto::from).collect(),
        limit,
        offset,
    }))
}

#[derive(Serialize)]
pub struct DashboardMetrics {
    pub total_documents: i64,
    pub processed_documents: i64,
    pub pending_review: i64,
    pub failed_processing: i64,
    pub approved_documents: i64,
    pub active_processing: i64,
    pub pending_duplicates: i64,
    pub avg_processing_ms: Option<f64>,
}

#[derive(Serialize)]
pub struct TrendPoint {
    pub date: String,
    pub uploaded: i64,
    pub approved: i64,
}

#[derive(Serialize)]
pub struct StatusCount {
    pub status: String,
    pub label: String,
    pub count: i64,
}

#[derive(Serialize)]
pub struct DashboardResponse {
    pub is_demo: bool,
    pub days: i64,
    pub metrics: DashboardMetrics,
    pub trend: Vec<TrendPoint>,
    pub status_distribution: Vec<StatusCount>,
    pub recent_documents: Vec<crate::routes::DocumentListItemDto>,
    pub recent_activity: Vec<AuditDto>,
    pub generated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Deserialize)]
pub struct DashboardQuery {
    pub days: Option<i64>,
}

async fn dashboard(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
    Query(query): Query<DashboardQuery>,
) -> ApiResult<Json<DashboardResponse>> {
    let workspace = require_workspace(&ctx)?;
    let days = query.days.unwrap_or(30).clamp(7, 365);

    let counts = sqlx::query(
        "SELECT
            count(*)::bigint AS total,
            count(*) FILTER (WHERE processing_status IN ('completed','review_required'))::bigint AS processed,
            count(*) FILTER (WHERE processing_status = 'review_required'
                AND review_status IN ('not_reviewed','in_review'))::bigint AS pending_review,
            count(*) FILTER (WHERE processing_status = 'failed')::bigint AS failed,
            count(*) FILTER (WHERE review_status = 'approved')::bigint AS approved,
            count(*) FILTER (WHERE processing_status IN ('queued','extracting','validating','uploaded'))::bigint AS active
         FROM documents WHERE workspace_id = $1",
    )
    .bind(workspace.workspace_id)
    .fetch_one(&state.pool)
    .await?;
    let pending_duplicates: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM duplicate_candidates WHERE workspace_id = $1 AND status = 'pending'",
    )
    .bind(workspace.workspace_id)
    .fetch_one(&state.pool)
    .await?;
    let avg_processing: Option<f64> = sqlx::query_scalar(
        "SELECT avg(er.processing_duration_ms)::float8
         FROM extraction_runs er JOIN documents d ON d.id = er.document_id
         WHERE d.workspace_id = $1 AND er.status = 'succeeded' AND er.started_at > now() - interval '30 days'",
    )
    .bind(workspace.workspace_id)
    .fetch_one(&state.pool)
    .await?;

    let trend_rows = sqlx::query(
        "SELECT to_char(d.day, 'YYYY-MM-DD') AS day,
                count(x.id)::bigint AS uploaded,
                count(x.id) FILTER (WHERE x.review_status = 'approved')::bigint AS approved
         FROM generate_series(
                (now() AT TIME ZONE 'UTC')::date - ($2::int - 1),
                (now() AT TIME ZONE 'UTC')::date,
                interval '1 day') AS d(day)
         LEFT JOIN documents x
           ON x.workspace_id = $1 AND (x.created_at AT TIME ZONE 'UTC')::date = d.day
         GROUP BY d.day ORDER BY d.day",
    )
    .bind(workspace.workspace_id)
    .bind(days as i32)
    .fetch_all(&state.pool)
    .await?;
    let trend = trend_rows
        .into_iter()
        .map(|r| TrendPoint {
            date: r.get("day"),
            uploaded: r.get("uploaded"),
            approved: r.get("approved"),
        })
        .collect();

    let status_rows = sqlx::query(
        "SELECT processing_status, count(*)::bigint AS count
         FROM documents WHERE workspace_id = $1 GROUP BY processing_status ORDER BY count DESC",
    )
    .bind(workspace.workspace_id)
    .fetch_all(&state.pool)
    .await?;
    let status_distribution = status_rows
        .into_iter()
        .map(|r| {
            let status: String = r.get("processing_status");
            StatusCount {
                label: crate::routes::processing_label(&status),
                status,
                count: r.get("count"),
            }
        })
        .collect();

    let (recent_rows, _) = documents::list_documents(
        &state.pool,
        workspace.workspace_id,
        &DocumentFilters {
            page: 1,
            page_size: 6,
            ..Default::default()
        },
    )
    .await?;
    let recent_activity =
        documents::audit_events(&state.pool, workspace.workspace_id, None, 8, 0).await?;

    Ok(Json(DashboardResponse {
        is_demo: workspace.is_demo,
        days,
        metrics: DashboardMetrics {
            total_documents: counts.get("total"),
            processed_documents: counts.get("processed"),
            pending_review: counts.get("pending_review"),
            failed_processing: counts.get("failed"),
            approved_documents: counts.get("approved"),
            active_processing: counts.get("active"),
            pending_duplicates,
            avg_processing_ms: avg_processing,
        },
        trend,
        status_distribution,
        recent_documents: recent_rows
            .into_iter()
            .map(crate::routes::DocumentListItemDto::from)
            .collect(),
        recent_activity: recent_activity.into_iter().map(AuditDto::from).collect(),
        generated_at: chrono::Utc::now(),
    }))
}
