use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::DomainError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentType {
    SupplierInvoice,
    SalesInvoice,
    Receipt,
    PurchaseOrder,
    CreditNote,
    Other,
    Unknown,
}

impl DocumentType {
    pub const ALL: [DocumentType; 7] = [
        Self::SupplierInvoice,
        Self::SalesInvoice,
        Self::Receipt,
        Self::PurchaseOrder,
        Self::CreditNote,
        Self::Other,
        Self::Unknown,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::SupplierInvoice => "supplier_invoice",
            Self::SalesInvoice => "sales_invoice",
            Self::Receipt => "receipt",
            Self::PurchaseOrder => "purchase_order",
            Self::CreditNote => "credit_note",
            Self::Other => "other",
            Self::Unknown => "unknown",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SupplierInvoice => "Supplier invoice",
            Self::SalesInvoice => "Sales invoice",
            Self::Receipt => "Receipt",
            Self::PurchaseOrder => "Purchase order",
            Self::CreditNote => "Credit note",
            Self::Other => "Other",
            Self::Unknown => "Unknown",
        }
    }

    pub fn parse(value: &str) -> Result<Self, DomainError> {
        match value {
            "supplier_invoice" => Ok(Self::SupplierInvoice),
            "sales_invoice" => Ok(Self::SalesInvoice),
            "receipt" => Ok(Self::Receipt),
            "purchase_order" => Ok(Self::PurchaseOrder),
            "credit_note" => Ok(Self::CreditNote),
            "other" => Ok(Self::Other),
            "unknown" => Ok(Self::Unknown),
            other => Err(DomainError::InvalidValue(format!(
                "unknown document type {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessingStatus {
    Uploaded,
    Queued,
    Extracting,
    Validating,
    ReviewRequired,
    Completed,
    Failed,
}

impl ProcessingStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Uploaded => "uploaded",
            Self::Queued => "queued",
            Self::Extracting => "extracting",
            Self::Validating => "validating",
            Self::ReviewRequired => "review_required",
            Self::Completed => "completed",
            Self::Failed => "failed",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Uploaded => "Uploaded",
            Self::Queued => "Queued",
            Self::Extracting => "Extracting",
            Self::Validating => "Validating",
            Self::ReviewRequired => "Review required",
            Self::Completed => "Completed",
            Self::Failed => "Failed",
        }
    }

    pub fn parse(value: &str) -> Result<Self, DomainError> {
        match value {
            "uploaded" => Ok(Self::Uploaded),
            "queued" => Ok(Self::Queued),
            "extracting" => Ok(Self::Extracting),
            "validating" => Ok(Self::Validating),
            "review_required" => Ok(Self::ReviewRequired),
            "completed" => Ok(Self::Completed),
            "failed" => Ok(Self::Failed),
            other => Err(DomainError::InvalidValue(format!(
                "unknown processing status {other}"
            ))),
        }
    }

    pub fn transition_allowed(self, next: Self) -> bool {
        use ProcessingStatus::*;
        matches!(
            (self, next),
            (Uploaded, Queued)
                | (Uploaded, Failed)
                | (Queued, Extracting)
                | (Queued, Failed)
                | (Extracting, Validating)
                | (Extracting, Failed)
                | (Extracting, Queued)
                | (Validating, ReviewRequired)
                | (Validating, Completed)
                | (Validating, Failed)
                | (Validating, Queued)
                | (ReviewRequired, Completed)
                | (ReviewRequired, Failed)
                | (Completed, ReviewRequired)
                | (Failed, Queued)
        )
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewStatus {
    NotReviewed,
    InReview,
    Approved,
    Rejected,
}

impl ReviewStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotReviewed => "not_reviewed",
            Self::InReview => "in_review",
            Self::Approved => "approved",
            Self::Rejected => "rejected",
        }
    }

    pub fn parse(value: &str) -> Result<Self, DomainError> {
        match value {
            "not_reviewed" => Ok(Self::NotReviewed),
            "in_review" => Ok(Self::InReview),
            "approved" => Ok(Self::Approved),
            "rejected" => Ok(Self::Rejected),
            other => Err(DomainError::InvalidValue(format!(
                "unknown review status {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Warning,
    Error,
    Critical,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
            Self::Critical => "critical",
        }
    }

    pub fn parse(value: &str) -> Result<Self, DomainError> {
        match value {
            "info" => Ok(Self::Info),
            "warning" => Ok(Self::Warning),
            "error" => Ok(Self::Error),
            "critical" => Ok(Self::Critical),
            other => Err(DomainError::InvalidValue(format!(
                "unknown severity {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceRole {
    Owner,
    Admin,
    Member,
    Reviewer,
}

impl WorkspaceRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Admin => "admin",
            Self::Member => "member",
            Self::Reviewer => "reviewer",
        }
    }

    pub fn parse(value: &str) -> Result<Self, DomainError> {
        match value {
            "owner" => Ok(Self::Owner),
            "admin" => Ok(Self::Admin),
            "member" => Ok(Self::Member),
            "reviewer" => Ok(Self::Reviewer),
            other => Err(DomainError::InvalidValue(format!("unknown role {other}"))),
        }
    }

    pub fn can_manage_workspace(self) -> bool {
        matches!(self, Self::Owner | Self::Admin)
    }

    pub fn can_approve(self) -> bool {
        matches!(
            self,
            Self::Owner | Self::Admin | Self::Member | Self::Reviewer
        )
    }

    pub fn can_override_critical(self) -> bool {
        matches!(self, Self::Owner | Self::Admin)
    }

    pub fn can_upload(self) -> bool {
        !matches!(self, Self::Reviewer)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Party {
    pub name: Option<String>,
    pub address: Option<String>,
    pub tax_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LineItem {
    pub description: String,
    #[serde(with = "rust_decimal::serde::str_option")]
    pub quantity: Option<Decimal>,
    #[serde(with = "rust_decimal::serde::str_option")]
    pub unit_price: Option<Decimal>,
    #[serde(with = "rust_decimal::serde::str_option")]
    pub tax_rate: Option<Decimal>,
    #[serde(with = "rust_decimal::serde::str_option")]
    pub line_total: Option<Decimal>,
}

/// Canonical extraction schema. Every field is optional because absence in the
/// source must remain absence: providers are never allowed to invent values.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Extraction {
    pub document_type: DocumentType,
    #[serde(default)]
    pub vendor: Party,
    #[serde(default)]
    pub buyer: Party,
    pub document_number: Option<String>,
    pub document_date: Option<NaiveDate>,
    pub due_date: Option<NaiveDate>,
    pub currency: Option<String>,
    #[serde(with = "rust_decimal::serde::str_option")]
    pub subtotal: Option<Decimal>,
    #[serde(with = "rust_decimal::serde::str_option")]
    pub tax_amount: Option<Decimal>,
    #[serde(with = "rust_decimal::serde::str_option")]
    pub total_amount: Option<Decimal>,
    pub purchase_order_number: Option<String>,
    pub payment_terms: Option<String>,
    #[serde(default)]
    pub line_items: Vec<LineItem>,
    pub notes: Option<String>,
}

impl Default for Extraction {
    fn default() -> Self {
        Self {
            document_type: DocumentType::Unknown,
            vendor: Party::default(),
            buyer: Party::default(),
            document_number: None,
            document_date: None,
            due_date: None,
            currency: None,
            subtotal: None,
            tax_amount: None,
            total_amount: None,
            purchase_order_number: None,
            payment_terms: None,
            line_items: Vec::new(),
            notes: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfidenceBasis {
    /// The provider reported this value as a calibrated probability.
    ProviderReported,
    /// A deterministic rule matched. This is a heuristic score, not a probability.
    Heuristic,
    /// No confidence information is available.
    Unavailable,
}

impl ConfidenceBasis {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ProviderReported => "provider_reported",
            Self::Heuristic => "heuristic",
            Self::Unavailable => "unavailable",
        }
    }

    pub fn parse(value: &str) -> Result<Self, DomainError> {
        match value {
            "provider_reported" => Ok(Self::ProviderReported),
            "heuristic" => Ok(Self::Heuristic),
            "unavailable" => Ok(Self::Unavailable),
            other => Err(DomainError::InvalidValue(format!(
                "unknown confidence basis {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldValue {
    pub field_key: String,
    pub original_value: Option<String>,
    pub current_value: Option<String>,
    pub confidence: Option<f64>,
    pub confidence_basis: ConfidenceBasis,
    pub source_page: Option<i32>,
    pub evidence: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationIssue {
    pub rule_id: String,
    pub field_key: Option<String>,
    pub severity: Severity,
    pub status: String,
    pub message: String,
    pub expected_value: Option<String>,
    pub actual_value: Option<String>,
    pub suggestion: Option<String>,
    pub rule_version: String,
}

impl ValidationIssue {
    pub fn failed(
        rule_id: &str,
        field_key: Option<&str>,
        severity: Severity,
        message: impl Into<String>,
    ) -> Self {
        Self {
            rule_id: rule_id.to_string(),
            field_key: field_key.map(str::to_string),
            severity,
            status: "failed".to_string(),
            message: message.into(),
            expected_value: None,
            actual_value: None,
            suggestion: None,
            rule_version: crate::validation::RULE_VERSION.to_string(),
        }
    }

    pub fn with_values(mut self, expected: impl Into<String>, actual: impl Into<String>) -> Self {
        self.expected_value = Some(expected.into());
        self.actual_value = Some(actual.into());
        self
    }

    pub fn with_suggestion(mut self, suggestion: impl Into<String>) -> Self {
        self.suggestion = Some(suggestion.into());
        self
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ValidationSettings {
    /// Absolute allowed difference between totals, in the document currency.
    #[serde(with = "rust_decimal::serde::str")]
    pub rounding_tolerance: Decimal,
    pub suspicious_future_days: i64,
    /// Below this heuristic score, a field is flagged for review.
    pub review_confidence_threshold: f64,
    pub enabled_document_types: [bool; 7],
}

impl Default for ValidationSettings {
    fn default() -> Self {
        Self {
            rounding_tolerance: Decimal::new(2, 2),
            suspicious_future_days: 7,
            review_confidence_threshold: 0.65,
            enabled_document_types: [true; 7],
        }
    }
}

impl ValidationSettings {
    pub fn is_type_enabled(&self, t: DocumentType) -> bool {
        let idx = DocumentType::ALL.iter().position(|x| *x == t).unwrap_or(6);
        self.enabled_document_types[idx]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateMatch {
    pub document_id: Uuid,
    pub candidate_document_id: Uuid,
    pub score: i32,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DuplicateStatus {
    Pending,
    Confirmed,
    NotDuplicate,
    Deferred,
}

impl DuplicateStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Confirmed => "confirmed",
            Self::NotDuplicate => "not_duplicate",
            Self::Deferred => "deferred",
        }
    }

    pub fn parse(value: &str) -> Result<Self, DomainError> {
        match value {
            "pending" => Ok(Self::Pending),
            "confirmed" => Ok(Self::Confirmed),
            "not_duplicate" => Ok(Self::NotDuplicate),
            "deferred" => Ok(Self::Deferred),
            other => Err(DomainError::InvalidValue(format!(
                "unknown duplicate status {other}"
            ))),
        }
    }
}

/// Values that are safe to compare across documents. Callers must only pass
/// documents from a single workspace.
#[derive(Debug, Clone)]
pub struct DuplicateFingerprint {
    pub document_id: Uuid,
    pub sha256: String,
    pub vendor_name: Option<String>,
    pub document_number: Option<String>,
    pub document_date: Option<NaiveDate>,
    pub currency: Option<String>,
    pub total_amount: Option<Decimal>,
}
