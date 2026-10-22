use chrono::NaiveDate;
use rust_decimal::Decimal;
use sqlx::{FromRow, PgPool, Postgres, QueryBuilder};
use uuid::Uuid;

use crate::error::ApiError;
use crate::services::{
    AuditRow, DocumentListRow, DocumentRow, DuplicateCandidateRow, ExtractionRunRow, FieldRow,
    LineItemRow, SettingsRow, ValidationRow,
};

#[derive(Debug, Clone, Default)]
pub struct DocumentFilters {
    pub search: Option<String>,
    pub processing: Vec<String>,
    pub review: Vec<String>,
    pub document_types: Vec<String>,
    pub validation: Option<String>,
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    pub ids: Vec<Uuid>,
    pub approved_only: bool,
    pub needs_review: bool,
    pub failed: bool,
    pub has_duplicates: bool,
    pub sort: String,
    pub direction: String,
    pub page: i64,
    pub page_size: i64,
}

impl DocumentFilters {
    pub fn normalized(mut self) -> Self {
        self.page = self.page.max(1);
        self.page_size = self.page_size.clamp(1, 100);
        self
    }
}

fn escape_like(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

fn apply_filters(qb: &mut QueryBuilder<'_, Postgres>, f: &DocumentFilters) {
    if let Some(search) = f.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let pattern = format!(
            "%{}%",
            escape_like(&search.chars().take(120).collect::<String>())
        );
        qb.push(" AND (d.original_filename ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" ESCAPE '\\' OR d.vendor_name ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" ESCAPE '\\' OR d.document_number ILIKE ");
        qb.push_bind(pattern);
        qb.push(" ESCAPE '\\')");
    }
    if !f.processing.is_empty() {
        qb.push(" AND d.processing_status = ANY(");
        qb.push_bind(f.processing.clone());
        qb.push(")");
    }
    if !f.review.is_empty() {
        qb.push(" AND d.review_status = ANY(");
        qb.push_bind(f.review.clone());
        qb.push(")");
    }
    if !f.document_types.is_empty() {
        qb.push(" AND d.document_type = ANY(");
        qb.push_bind(f.document_types.clone());
        qb.push(")");
    }
    if let Some(validation) = &f.validation {
        qb.push(" AND d.validation_status = ");
        qb.push_bind(validation.clone());
    }
    if let Some(from) = f.from {
        qb.push(" AND COALESCE(d.document_date, (d.created_at AT TIME ZONE 'UTC')::date) >= ");
        qb.push_bind(from);
    }
    if let Some(to) = f.to {
        qb.push(" AND COALESCE(d.document_date, (d.created_at AT TIME ZONE 'UTC')::date) <= ");
        qb.push_bind(to);
    }
    if !f.ids.is_empty() {
        qb.push(" AND d.id = ANY(");
        qb.push_bind(f.ids.clone());
        qb.push(")");
    }
    if f.approved_only {
        qb.push(" AND d.review_status = 'approved'");
    }
    if f.needs_review {
        qb.push(" AND d.processing_status = 'review_required' AND d.review_status IN ('not_reviewed','in_review')");
    }
    if f.failed {
        qb.push(" AND d.processing_status = 'failed'");
    }
    if f.has_duplicates {
        qb.push(
            " AND EXISTS (SELECT 1 FROM duplicate_candidates dc
                 WHERE dc.status = 'pending'
                   AND (dc.document_id = d.id OR dc.candidate_document_id = d.id))",
        );
    }
}

pub async fn list_documents(
    pool: &PgPool,
    workspace_id: Uuid,
    filters: &DocumentFilters,
) -> Result<(Vec<DocumentListRow>, i64), ApiError> {
    let mut count_qb =
        QueryBuilder::new("SELECT count(*) FROM documents d WHERE d.workspace_id = ");
    count_qb.push_bind(workspace_id);
    apply_filters(&mut count_qb, filters);
    let total: i64 = count_qb.build_query_scalar().fetch_one(pool).await?;

    let sort_column = match filters.sort.as_str() {
        "document_date" => "d.document_date",
        "total_amount" => "d.total_amount",
        "vendor_name" => "lower(d.vendor_name)",
        "filename" => "lower(d.original_filename)",
        "updated_at" => "d.updated_at",
        _ => "d.created_at",
    };
    let direction = if filters.direction.eq_ignore_ascii_case("asc") {
        "ASC"
    } else {
        "DESC"
    };

    let mut qb = QueryBuilder::new(
        "SELECT d.id, d.workspace_id, d.original_filename, d.document_type, d.vendor_name,
                d.document_number, d.document_date, d.due_date, d.currency, d.total_amount,
                d.payment_terms, d.processing_status, d.review_status, d.validation_status,
                d.created_at, d.approved_at,
                (SELECT count(*)::int FROM validation_results v
                    WHERE v.document_id = d.id AND v.status = 'failed') AS issue_count,
                (SELECT count(*)::int FROM validation_results v
                    WHERE v.document_id = d.id AND v.status = 'failed' AND v.severity = 'critical') AS critical_count,
                (SELECT count(*)::int FROM duplicate_candidates dc
                    WHERE dc.status = 'pending'
                      AND (dc.document_id = d.id OR dc.candidate_document_id = d.id)) AS duplicate_count,
                u.display_name AS uploaded_by_name
         FROM documents d LEFT JOIN users u ON u.id = d.uploaded_by
         WHERE d.workspace_id = ",
    );
    qb.push_bind(workspace_id);
    apply_filters(&mut qb, filters);
    qb.push(format!(
        " ORDER BY {sort_column} {direction} NULLS LAST, d.id {direction} LIMIT "
    ));
    qb.push_bind(filters.page_size);
    qb.push(" OFFSET ");
    qb.push_bind((filters.page - 1) * filters.page_size);

    let rows = qb
        .build_query_as::<DocumentListRow>()
        .fetch_all(pool)
        .await?;
    Ok((rows, total))
}

pub async fn fetch_document(
    pool: &PgPool,
    workspace_id: Uuid,
    document_id: Uuid,
) -> Result<Option<DocumentRow>, ApiError> {
    Ok(sqlx::query_as::<_, DocumentRow>(
        "SELECT * FROM documents WHERE id = $1 AND workspace_id = $2",
    )
    .bind(document_id)
    .bind(workspace_id)
    .fetch_optional(pool)
    .await?)
}

pub async fn fetch_document_for_update(
    conn: &mut sqlx::PgConnection,
    workspace_id: Uuid,
    document_id: Uuid,
) -> Result<Option<DocumentRow>, ApiError> {
    Ok(sqlx::query_as::<_, DocumentRow>(
        "SELECT * FROM documents WHERE id = $1 AND workspace_id = $2 FOR UPDATE",
    )
    .bind(document_id)
    .bind(workspace_id)
    .fetch_optional(conn)
    .await?)
}

pub async fn fields(pool: &PgPool, document_id: Uuid) -> Result<Vec<FieldRow>, ApiError> {
    Ok(sqlx::query_as::<_, FieldRow>(
        "SELECT id, field_key, original_value, current_value, confidence, confidence_basis,
                source_page, evidence, validation_status, validation_messages, human_modified, modified_at
         FROM document_fields WHERE document_id = $1 ORDER BY field_key",
    )
    .bind(document_id)
    .fetch_all(pool)
    .await?)
}

pub async fn line_items(pool: &PgPool, document_id: Uuid) -> Result<Vec<LineItemRow>, ApiError> {
    Ok(sqlx::query_as::<_, LineItemRow>(
        "SELECT id, position, description, quantity, unit_price, tax_rate, line_total
         FROM document_line_items WHERE document_id = $1 ORDER BY position",
    )
    .bind(document_id)
    .fetch_all(pool)
    .await?)
}

pub async fn validations(pool: &PgPool, document_id: Uuid) -> Result<Vec<ValidationRow>, ApiError> {
    Ok(sqlx::query_as::<_, ValidationRow>(
        "SELECT id, rule_id, field_key, severity, status, message, expected_value, actual_value,
                suggestion, rule_version, created_at
         FROM validation_results WHERE document_id = $1
         ORDER BY CASE severity WHEN 'critical' THEN 0 WHEN 'error' THEN 1 WHEN 'warning' THEN 2 ELSE 3 END,
                  created_at",
    )
    .bind(document_id)
    .fetch_all(pool)
    .await?)
}

pub async fn extraction_runs(
    pool: &PgPool,
    document_id: Uuid,
) -> Result<Vec<ExtractionRunRow>, ApiError> {
    Ok(sqlx::query_as::<_, ExtractionRunRow>(
        "SELECT id, provider, model_name, status, attempt_number, started_at, completed_at,
                processing_duration_ms, safe_error_message
         FROM extraction_runs WHERE document_id = $1 ORDER BY started_at DESC LIMIT 20",
    )
    .bind(document_id)
    .fetch_all(pool)
    .await?)
}

pub async fn settings(pool: &PgPool, workspace_id: Uuid) -> Result<SettingsRow, ApiError> {
    let row = sqlx::query_as::<_, SettingsRow>(
        "SELECT default_currency, locale, review_confidence_threshold, rounding_tolerance,
                suspicious_future_days, enabled_document_types, duplicate_detection_enabled,
                duplicate_min_score
         FROM workspace_settings WHERE workspace_id = $1",
    )
    .bind(workspace_id)
    .fetch_optional(pool)
    .await?;
    row.ok_or_else(|| ApiError::Internal(anyhow::anyhow!("workspace settings missing")))
}

pub async fn audit_events(
    pool: &PgPool,
    workspace_id: Uuid,
    entity_id: Option<Uuid>,
    limit: i64,
    offset: i64,
) -> Result<Vec<AuditRow>, ApiError> {
    if let Some(entity_id) = entity_id {
        Ok(sqlx::query_as::<_, AuditRow>(
            "SELECT a.id, a.actor_id, u.display_name AS actor_name, a.entity_type, a.entity_id,
                    a.action, a.metadata, a.created_at
             FROM audit_events a LEFT JOIN users u ON u.id = a.actor_id
             WHERE a.workspace_id = $1 AND a.entity_id = $2
             ORDER BY a.created_at DESC LIMIT $3 OFFSET $4",
        )
        .bind(workspace_id)
        .bind(entity_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await?)
    } else {
        Ok(sqlx::query_as::<_, AuditRow>(
            "SELECT a.id, a.actor_id, u.display_name AS actor_name, a.entity_type, a.entity_id,
                    a.action, a.metadata, a.created_at
             FROM audit_events a LEFT JOIN users u ON u.id = a.actor_id
             WHERE a.workspace_id = $1
             ORDER BY a.created_at DESC LIMIT $2 OFFSET $3",
        )
        .bind(workspace_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await?)
    }
}

pub async fn duplicate_candidates(
    pool: &PgPool,
    workspace_id: Uuid,
    status: Option<&str>,
    limit: i64,
) -> Result<Vec<DuplicateCandidateRow>, ApiError> {
    Ok(sqlx::query_as::<_, DuplicateCandidateRow>(
        "SELECT dc.id, dc.document_id, dc.candidate_document_id, dc.match_score, dc.match_reasons,
                dc.status, dc.resolved_by, dc.resolved_at, dc.created_at,
                l.original_filename AS left_filename, l.vendor_name AS left_vendor,
                l.document_number AS left_number, l.total_amount AS left_total,
                l.currency AS left_currency, l.document_date AS left_date,
                l.processing_status AS left_processing_status, l.review_status AS left_review_status,
                r.original_filename AS right_filename, r.vendor_name AS right_vendor,
                r.document_number AS right_number, r.total_amount AS right_total,
                r.currency AS right_currency, r.document_date AS right_date,
                r.processing_status AS right_processing_status, r.review_status AS right_review_status
         FROM duplicate_candidates dc
         JOIN documents l ON l.id = dc.document_id
         JOIN documents r ON r.id = dc.candidate_document_id
         WHERE dc.workspace_id = $1 AND ($2::text IS NULL OR dc.status = $2)
         ORDER BY CASE dc.status WHEN 'pending' THEN 0 ELSE 1 END, dc.match_score DESC, dc.created_at DESC
         LIMIT $3",
    )
    .bind(workspace_id)
    .bind(status)
    .bind(limit)
    .fetch_all(pool)
    .await?)
}

#[derive(Debug, Clone, FromRow)]
pub struct ExportDocumentRow {
    pub original_filename: String,
    pub document_type: String,
    pub vendor_name: Option<String>,
    pub document_number: Option<String>,
    pub document_date: Option<NaiveDate>,
    pub due_date: Option<NaiveDate>,
    pub currency: Option<String>,
    pub subtotal: Option<Decimal>,
    pub tax_amount: Option<Decimal>,
    pub total_amount: Option<Decimal>,
    pub purchase_order_number: Option<String>,
    pub processing_status: String,
    pub review_status: String,
    pub validation_status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub approved_at: Option<chrono::DateTime<chrono::Utc>>,
}

pub async fn export_rows(
    pool: &PgPool,
    workspace_id: Uuid,
    filters: &DocumentFilters,
) -> Result<Vec<papertrail_core::csv::ExportRow>, ApiError> {
    let mut qb = QueryBuilder::new(
        "SELECT d.original_filename, d.document_type, d.vendor_name, d.document_number,
                d.document_date, d.due_date, d.currency, d.subtotal, d.tax_amount, d.total_amount,
                d.purchase_order_number, d.processing_status, d.review_status, d.validation_status,
                d.created_at, d.approved_at
         FROM documents d WHERE d.workspace_id = ",
    );
    qb.push_bind(workspace_id);
    apply_filters(&mut qb, filters);
    qb.push(" ORDER BY d.created_at ASC, d.id ASC LIMIT 50000");
    let rows = qb
        .build_query_as::<ExportDocumentRow>()
        .fetch_all(pool)
        .await?;
    Ok(rows
        .into_iter()
        .map(|r| papertrail_core::csv::ExportRow {
            filename: r.original_filename,
            document_type: r.document_type,
            vendor_name: r.vendor_name.unwrap_or_default(),
            document_number: r.document_number.unwrap_or_default(),
            document_date: r.document_date.map(|d| d.to_string()).unwrap_or_default(),
            due_date: r.due_date.map(|d| d.to_string()).unwrap_or_default(),
            currency: r.currency.unwrap_or_default(),
            subtotal: r.subtotal.map(|v| format!("{v:.2}")).unwrap_or_default(),
            tax_amount: r.tax_amount.map(|v| format!("{v:.2}")).unwrap_or_default(),
            total_amount: r
                .total_amount
                .map(|v| format!("{v:.2}"))
                .unwrap_or_default(),
            purchase_order_number: r.purchase_order_number.unwrap_or_default(),
            processing_status: r.processing_status,
            review_status: r.review_status,
            validation_status: r.validation_status,
            uploaded_at: r.created_at.to_rfc3339(),
            approved_at: r.approved_at.map(|d| d.to_rfc3339()).unwrap_or_default(),
        })
        .collect())
}
