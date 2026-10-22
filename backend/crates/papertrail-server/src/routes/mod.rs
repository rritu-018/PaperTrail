use std::sync::Arc;

use axum::Router;
use chrono::{DateTime, Utc};
use papertrail_core::models::{DocumentType, ProcessingStatus, ReviewStatus, Severity};
use papertrail_core::validation::ValidationReport;
use rust_decimal::Decimal;
use serde::Serialize;
use uuid::Uuid;

use crate::error::ApiError;
use crate::services::{
    AuditRow, DocumentListRow, DocumentRow, FieldRow, LineItemRow, ValidationRow,
};
use crate::state::AppState;

pub mod auth;
pub mod documents;
pub mod review;
pub mod settings;
pub mod workspaces;

pub fn api_router() -> Router<Arc<AppState>> {
    Router::new()
        .merge(auth::router())
        .merge(workspaces::router())
        .merge(settings::router())
        .merge(documents::router())
        .merge(review::router())
}

pub fn money(value: Option<Decimal>) -> Option<String> {
    value.map(|v| format!("{v:.2}"))
}

pub fn required_money(value: Decimal) -> String {
    format!("{value:.2}")
}

pub fn processing_label(value: &str) -> String {
    ProcessingStatus::parse(value)
        .map(|s| s.label().to_string())
        .unwrap_or_else(|_| value.to_string())
}

pub fn review_label(value: &str) -> &'static str {
    match ReviewStatus::parse(value) {
        Ok(ReviewStatus::NotReviewed) => "Not reviewed",
        Ok(ReviewStatus::InReview) => "In review",
        Ok(ReviewStatus::Approved) => "Approved",
        Ok(ReviewStatus::Rejected) => "Rejected",
        Err(_) => "Unknown",
    }
}

pub fn doc_type_label(value: &str) -> &'static str {
    DocumentType::parse(value)
        .map(|t| t.label())
        .unwrap_or("Unknown")
}

pub fn validation_label(value: &str) -> &'static str {
    match value {
        "valid" => "No issues",
        "warnings" => "Warnings",
        "invalid" => "Needs correction",
        "not_validated" => "Not validated",
        _ => "Unknown",
    }
}

#[derive(Serialize, Clone)]
pub struct DocumentListItemDto {
    pub id: Uuid,
    pub filename: String,
    pub document_type: String,
    pub document_type_label: String,
    pub vendor_name: Option<String>,
    pub document_number: Option<String>,
    pub document_date: Option<String>,
    pub due_date: Option<String>,
    pub currency: Option<String>,
    pub total_amount: Option<String>,
    pub processing_status: String,
    pub processing_status_label: String,
    pub review_status: String,
    pub review_status_label: String,
    pub validation_status: String,
    pub validation_status_label: String,
    pub created_at: DateTime<Utc>,
    pub approved_at: Option<DateTime<Utc>>,
    pub issue_count: i32,
    pub critical_count: i32,
    pub duplicate_count: i32,
    pub uploaded_by_name: Option<String>,
}

impl From<DocumentListRow> for DocumentListItemDto {
    fn from(r: DocumentListRow) -> Self {
        Self {
            id: r.id,
            filename: r.original_filename,
            document_type_label: doc_type_label(&r.document_type).to_string(),
            document_type: r.document_type,
            vendor_name: r.vendor_name,
            document_number: r.document_number,
            document_date: r.document_date.map(|d| d.to_string()),
            due_date: r.due_date.map(|d| d.to_string()),
            currency: r.currency,
            total_amount: money(r.total_amount),
            processing_status_label: processing_label(&r.processing_status),
            processing_status: r.processing_status,
            review_status_label: review_label(&r.review_status).to_string(),
            review_status: r.review_status,
            validation_status_label: validation_label(&r.validation_status).to_string(),
            validation_status: r.validation_status,
            created_at: r.created_at,
            approved_at: r.approved_at,
            issue_count: r.issue_count,
            critical_count: r.critical_count,
            duplicate_count: r.duplicate_count,
            uploaded_by_name: r.uploaded_by_name,
        }
    }
}

#[derive(Serialize, Clone)]
pub struct DocumentDto {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub filename: String,
    pub mime_type: String,
    pub file_size_bytes: i64,
    pub sha256: String,
    pub document_type: String,
    pub document_type_label: String,
    pub vendor_name: Option<String>,
    pub document_number: Option<String>,
    pub document_date: Option<String>,
    pub due_date: Option<String>,
    pub currency: Option<String>,
    pub subtotal: Option<String>,
    pub tax_amount: Option<String>,
    pub total_amount: Option<String>,
    pub purchase_order_number: Option<String>,
    pub payment_terms: Option<String>,
    pub processing_status: String,
    pub processing_status_label: String,
    pub review_status: String,
    pub review_status_label: String,
    pub validation_status: String,
    pub validation_status_label: String,
    pub provider: Option<String>,
    pub provider_model: Option<String>,
    pub processing_error: Option<String>,
    pub approved_at: Option<DateTime<Utc>>,
    pub rejection_reason: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub processed_at: Option<DateTime<Utc>>,
}

impl From<DocumentRow> for DocumentDto {
    fn from(r: DocumentRow) -> Self {
        Self {
            id: r.id,
            workspace_id: r.workspace_id,
            filename: r.original_filename,
            mime_type: r.mime_type,
            file_size_bytes: r.file_size_bytes,
            sha256: r.sha256,
            document_type_label: doc_type_label(&r.document_type).to_string(),
            document_type: r.document_type,
            vendor_name: r.vendor_name,
            document_number: r.document_number,
            document_date: r.document_date.map(|d| d.to_string()),
            due_date: r.due_date.map(|d| d.to_string()),
            currency: r.currency,
            subtotal: money(r.subtotal),
            tax_amount: money(r.tax_amount),
            total_amount: money(r.total_amount),
            purchase_order_number: r.purchase_order_number,
            payment_terms: r.payment_terms,
            processing_status_label: processing_label(&r.processing_status),
            processing_status: r.processing_status,
            review_status_label: review_label(&r.review_status).to_string(),
            review_status: r.review_status,
            validation_status_label: validation_label(&r.validation_status).to_string(),
            validation_status: r.validation_status,
            provider: r.provider,
            provider_model: r.provider_model,
            processing_error: r.processing_error,
            approved_at: r.approved_at,
            rejection_reason: r.rejection_reason,
            created_at: r.created_at,
            updated_at: r.updated_at,
            processed_at: r.processed_at,
        }
    }
}

#[derive(Serialize)]
pub struct FieldDto {
    pub id: Uuid,
    pub field_key: String,
    pub original_value: Option<String>,
    pub current_value: Option<String>,
    pub confidence: Option<f64>,
    pub confidence_basis: String,
    pub source_page: Option<i32>,
    pub evidence: Option<String>,
    pub validation_status: String,
    pub validation_messages: serde_json::Value,
    pub human_modified: bool,
    pub modified_at: Option<DateTime<Utc>>,
}

impl From<FieldRow> for FieldDto {
    fn from(f: FieldRow) -> Self {
        Self {
            id: f.id,
            field_key: f.field_key,
            original_value: f.original_value,
            current_value: f.current_value,
            confidence: f.confidence,
            confidence_basis: f.confidence_basis,
            source_page: f.source_page,
            evidence: f.evidence,
            validation_status: f.validation_status,
            validation_messages: f.validation_messages,
            human_modified: f.human_modified,
            modified_at: f.modified_at,
        }
    }
}

#[derive(Serialize)]
pub struct LineItemDto {
    pub id: Uuid,
    pub position: i32,
    pub description: String,
    pub quantity: Option<String>,
    pub unit_price: Option<String>,
    pub tax_rate: Option<String>,
    pub line_total: Option<String>,
}

impl From<LineItemRow> for LineItemDto {
    fn from(l: LineItemRow) -> Self {
        Self {
            id: l.id,
            position: l.position,
            description: l.description,
            quantity: l.quantity.map(|v| v.normalize().to_string()),
            unit_price: l.unit_price.map(|v| format!("{v:.2}")),
            tax_rate: l.tax_rate.map(|v| v.normalize().to_string()),
            line_total: l.line_total.map(|v| format!("{v:.2}")),
        }
    }
}

#[derive(Serialize)]
pub struct ValidationDto {
    pub id: Uuid,
    pub rule_id: String,
    pub field_key: Option<String>,
    pub severity: String,
    pub severity_label: String,
    pub status: String,
    pub message: String,
    pub expected_value: Option<String>,
    pub actual_value: Option<String>,
    pub suggestion: Option<String>,
    pub rule_version: String,
    pub created_at: DateTime<Utc>,
}

impl From<ValidationRow> for ValidationDto {
    fn from(v: ValidationRow) -> Self {
        let severity_label = match Severity::parse(&v.severity) {
            Ok(Severity::Critical) => "Critical",
            Ok(Severity::Error) => "Error",
            Ok(Severity::Warning) => "Warning",
            _ => "Info",
        };
        Self {
            id: v.id,
            rule_id: v.rule_id,
            field_key: v.field_key,
            severity_label: severity_label.to_string(),
            severity: v.severity,
            status: v.status,
            message: v.message,
            expected_value: v.expected_value,
            actual_value: v.actual_value,
            suggestion: v.suggestion,
            rule_version: v.rule_version,
            created_at: v.created_at,
        }
    }
}

#[derive(Serialize)]
pub struct AuditDto {
    pub id: Uuid,
    pub actor_id: Option<Uuid>,
    pub actor_name: Option<String>,
    pub entity_type: String,
    pub entity_id: Option<Uuid>,
    pub action: String,
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

impl From<AuditRow> for AuditDto {
    fn from(a: AuditRow) -> Self {
        Self {
            id: a.id,
            actor_id: a.actor_id,
            actor_name: a.actor_name,
            entity_type: a.entity_type,
            entity_id: a.entity_id,
            action: a.action,
            metadata: a.metadata,
            created_at: a.created_at,
        }
    }
}

pub fn require_workspace(
    ctx: &crate::auth::AuthContext,
) -> Result<&crate::auth::Membership, ApiError> {
    ctx.require_workspace()
}

pub fn require_manage(ctx: &crate::auth::AuthContext) -> Result<(), ApiError> {
    let m = require_workspace(ctx)?;
    if !m.role.can_manage_workspace() {
        return Err(ApiError::Forbidden(
            "Only workspace owners and admins can perform this action.".into(),
        ));
    }
    Ok(())
}

pub fn report_has_blockers(report: &ValidationReport) -> Vec<String> {
    report
        .critical_failures()
        .into_iter()
        .map(|i| format!("{}: {}", i.rule_id, i.message))
        .collect()
}
