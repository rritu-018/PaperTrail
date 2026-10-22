use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

pub mod audit;
pub mod documents;
pub mod jobs;
pub mod seed;
pub mod worker;

#[derive(Debug, Clone, FromRow)]
pub struct DocumentRow {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub uploaded_by: Option<Uuid>,
    pub original_filename: String,
    pub storage_path: String,
    pub mime_type: String,
    pub file_size_bytes: i64,
    pub sha256: String,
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
    pub payment_terms: Option<String>,
    pub processing_status: String,
    pub review_status: String,
    pub validation_status: String,
    pub extracted_data: Option<Value>,
    pub schema_version: i32,
    pub provider: Option<String>,
    pub provider_model: Option<String>,
    pub processing_error: Option<String>,
    pub approved_by: Option<Uuid>,
    pub approved_at: Option<DateTime<Utc>>,
    pub rejection_reason: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub processed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, FromRow)]
pub struct DocumentListRow {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub original_filename: String,
    pub document_type: String,
    pub vendor_name: Option<String>,
    pub document_number: Option<String>,
    pub document_date: Option<NaiveDate>,
    pub due_date: Option<NaiveDate>,
    pub currency: Option<String>,
    pub total_amount: Option<Decimal>,
    pub payment_terms: Option<String>,
    pub processing_status: String,
    pub review_status: String,
    pub validation_status: String,
    pub created_at: DateTime<Utc>,
    pub approved_at: Option<DateTime<Utc>>,
    pub issue_count: i32,
    pub critical_count: i32,
    pub duplicate_count: i32,
    pub uploaded_by_name: Option<String>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct FieldRow {
    pub id: Uuid,
    pub field_key: String,
    pub original_value: Option<String>,
    pub current_value: Option<String>,
    pub confidence: Option<f64>,
    pub confidence_basis: String,
    pub source_page: Option<i32>,
    pub evidence: Option<String>,
    pub validation_status: String,
    pub validation_messages: Value,
    pub human_modified: bool,
    pub modified_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct LineItemRow {
    pub id: Uuid,
    pub position: i32,
    pub description: String,
    pub quantity: Option<Decimal>,
    pub unit_price: Option<Decimal>,
    pub tax_rate: Option<Decimal>,
    pub line_total: Option<Decimal>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct ValidationRow {
    pub id: Uuid,
    pub rule_id: String,
    pub field_key: Option<String>,
    pub severity: String,
    pub status: String,
    pub message: String,
    pub expected_value: Option<String>,
    pub actual_value: Option<String>,
    pub suggestion: Option<String>,
    pub rule_version: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct ExtractionRunRow {
    pub id: Uuid,
    pub provider: String,
    pub model_name: Option<String>,
    pub status: String,
    pub attempt_number: i32,
    pub started_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub processing_duration_ms: Option<i64>,
    pub safe_error_message: Option<String>,
}

#[derive(Debug, Clone, FromRow)]
pub struct DuplicateCandidateRow {
    pub id: Uuid,
    pub document_id: Uuid,
    pub candidate_document_id: Uuid,
    pub match_score: i32,
    pub match_reasons: Value,
    pub status: String,
    pub resolved_by: Option<Uuid>,
    pub resolved_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub left_filename: String,
    pub left_vendor: Option<String>,
    pub left_number: Option<String>,
    pub left_total: Option<Decimal>,
    pub left_currency: Option<String>,
    pub left_date: Option<NaiveDate>,
    pub left_processing_status: String,
    pub left_review_status: String,
    pub right_filename: String,
    pub right_vendor: Option<String>,
    pub right_number: Option<String>,
    pub right_total: Option<Decimal>,
    pub right_currency: Option<String>,
    pub right_date: Option<NaiveDate>,
    pub right_processing_status: String,
    pub right_review_status: String,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct AuditRow {
    pub id: Uuid,
    pub actor_id: Option<Uuid>,
    pub actor_name: Option<String>,
    pub entity_type: String,
    pub entity_id: Option<Uuid>,
    pub action: String,
    pub metadata: Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct ExportRow {
    pub id: Uuid,
    pub format: String,
    pub filter_metadata: Value,
    pub status: String,
    pub row_count: Option<i32>,
    pub error_message: Option<String>,
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub requested_by_name: Option<String>,
}

#[derive(Debug, Clone, FromRow)]
pub struct ExportJobRow {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub filter_metadata: Value,
    pub status: String,
}

#[derive(Debug, Clone, FromRow)]
pub struct SettingsRow {
    pub default_currency: String,
    pub locale: String,
    pub review_confidence_threshold: Decimal,
    pub rounding_tolerance: Decimal,
    pub suspicious_future_days: i32,
    pub enabled_document_types: Vec<String>,
    pub duplicate_detection_enabled: bool,
    pub duplicate_min_score: i32,
}

impl SettingsRow {
    pub fn validation_settings(&self) -> papertrail_core::models::ValidationSettings {
        use papertrail_core::models::DocumentType;
        let mut settings = papertrail_core::models::ValidationSettings {
            rounding_tolerance: self.rounding_tolerance,
            suspicious_future_days: self.suspicious_future_days as i64,
            review_confidence_threshold: self
                .review_confidence_threshold
                .to_string()
                .parse()
                .unwrap_or(0.65),
            enabled_document_types: [false; 7],
        };
        for (idx, t) in DocumentType::ALL.iter().enumerate() {
            settings.enabled_document_types[idx] =
                self.enabled_document_types.iter().any(|x| x == t.as_str());
        }
        settings
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ExportFilters {
    pub search: Option<String>,
    pub processing: Option<String>,
    pub review: Option<String>,
    pub document_type: Option<String>,
    pub validation: Option<String>,
    #[serde(default)]
    pub document_ids: Vec<Uuid>,
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    #[serde(default = "default_approved_only")]
    pub approved_only: bool,
}

fn default_approved_only() -> bool {
    true
}

impl Default for ExportFilters {
    fn default() -> Self {
        Self {
            search: None,
            processing: None,
            review: None,
            document_type: None,
            validation: None,
            document_ids: Vec::new(),
            from: None,
            to: None,
            approved_only: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_filters_default_to_approved_only() {
        let omitted: ExportFilters = serde_json::from_value(serde_json::json!({})).unwrap();
        assert!(omitted.approved_only);
        assert!(ExportFilters::default().approved_only);

        let explicit: ExportFilters =
            serde_json::from_value(serde_json::json!({"approved_only": false})).unwrap();
        assert!(!explicit.approved_only);
    }
}
