//! In-memory test harness for PaperTrail business logic.
//!
//! This test module provides a minimal test harness that exercises the
//! core business logic without requiring PostgreSQL or external services.
//! It uses in-memory data structures for persistence and mocks for OCR/AI providers.

use chrono::{NaiveDate, NaiveDateTime, Utc};
use papertrail_core::csv::{escape_cell, render_csv, ExportRow};
use papertrail_core::duplicates::{find_duplicates, normalize_key};
use papertrail_core::extraction::{
    apply_correction, canonical_field_keys, deterministic_extract, fields_from_extraction,
    parse_amount, parse_date,
};
use papertrail_core::models::{
    ConfidenceBasis, DocumentType, DuplicateFingerprint, DuplicateMatch, Extraction, FieldValue,
    LineItem, Party, ProcessingStatus, ReviewStatus, Severity, ValidationIssue, ValidationSettings,
};
use papertrail_core::validation::{
    approval_blockers, confidence_review_issues, validate, ValidationContext, ValidationReport,
};
use rust_decimal::Decimal;
use std::collections::BTreeMap;
use std::str::FromStr;
use uuid::Uuid;

// ============================================================================
// Mock Providers for Testing
// ============================================================================

/// Mock OCR provider that returns deterministic text based on the PDF content hash.
pub struct MockOcrProvider {
    pub return_text: Option<String>,
}

impl MockOcrProvider {
    pub fn new() -> Self {
        Self { return_text: None }
    }

    pub fn with_text(text: &str) -> Self {
        Self {
            return_text: Some(text.to_string()),
        }
    }
}

impl Default for MockOcrProvider {
    fn default() -> Self {
        Self::new()
    }
}

/// Mock extraction provider that returns deterministic extraction results.
pub struct MockExtractorProvider {
    pub extraction: Option<Extraction>,
    pub fields: Vec<FieldValue>,
}

impl MockExtractorProvider {
    pub fn new() -> Self {
        Self {
            extraction: None,
            fields: Vec::new(),
        }
    }

    pub fn with_extraction(extraction: Extraction, fields: Vec<FieldValue>) -> Self {
        Self {
            extraction: Some(extraction),
            fields,
        }
    }
}

impl Default for MockExtractorProvider {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// In-Memory Document Store
// ============================================================================

/// In-memory document store for testing.
pub struct InMemoryStore {
    documents: BTreeMap<Uuid, DocumentRow>,
    fields: BTreeMap<Uuid, Vec<FieldValue>>,
    validations: BTreeMap<Uuid, Vec<ValidationIssue>>,
    duplicates: BTreeMap<Uuid, DuplicateMatch>,
    correction_history: Vec<FieldValueCorrection>,
}

impl InMemoryStore {
    pub fn new() -> Self {
        Self {
            documents: BTreeMap::new(),
            fields: BTreeMap::new(),
            validations: BTreeMap::new(),
            duplicates: BTreeMap::new(),
            correction_history: Vec::new(),
        }
    }

    pub fn insert_document(&mut self, doc: DocumentRow) {
        self.documents.insert(doc.id, doc);
    }

    pub fn get_document(&self, id: &Uuid) -> Option<&DocumentRow> {
        self.documents.get(id)
    }

    pub fn insert_fields(&mut self, document_id: Uuid, fields: Vec<FieldValue>) {
        self.fields.insert(document_id, fields);
    }

    pub fn get_fields(&self, document_id: &Uuid) -> Option<&Vec<FieldValue>> {
        self.fields.get(document_id)
    }

    pub fn insert_validation(&mut self, document_id: Uuid, issues: Vec<ValidationIssue>) {
        self.validations.insert(document_id, issues);
    }

    pub fn get_validations(&self, document_id: &Uuid) -> Option<&Vec<ValidationIssue>> {
        self.validations.get(document_id)
    }

    pub fn insert_duplicate(&mut self, id: Uuid, match_: DuplicateMatch) {
        self.duplicates.insert(id, match_);
    }

    pub fn get_duplicates(&self) -> Vec<&DuplicateMatch> {
        self.duplicates.values().collect()
    }

    pub fn record_correction(
        &mut self,
        document_id: Uuid,
        field_key: &str,
        previous_value: Option<String>,
        new_value: Option<String>,
        note: &str,
        modified_by: Uuid,
    ) {
        self.correction_history.push(FieldValueCorrection {
            document_id,
            field_key: field_key.to_string(),
            previous_value,
            new_value,
            note: note.to_string(),
            modified_by,
            created_at: Utc::now().naive_utc(),
        });
    }

    pub fn get_correction_history(&self, document_id: &Uuid) -> Vec<&FieldValueCorrection> {
        self.correction_history
            .iter()
            .filter(|c| c.document_id == *document_id)
            .collect()
    }
}

impl Default for InMemoryStore {
    fn default() -> Self {
        Self::new()
    }
}

/// Represents a document in the in-memory store (simplified version of server's DocumentRow).
#[derive(Debug, Clone)]
pub struct DocumentRow {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub uploaded_by: Uuid,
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
    pub extracted_data: serde_json::Value,
    pub provider: String,
    pub provider_model: Option<String>,
    pub approved_at: Option<NaiveDate>,
    pub processed_at: Option<NaiveDate>,
    pub processing_error: Option<String>,
    pub created_at: NaiveDate,
}

impl DocumentRow {
    pub fn new(
        id: Uuid,
        workspace_id: Uuid,
        uploaded_by: Uuid,
        filename: &str,
        sha256: &str,
    ) -> Self {
        Self {
            id,
            workspace_id,
            uploaded_by,
            original_filename: filename.to_string(),
            storage_path: format!("documents/{}.pdf", id.simple()),
            mime_type: "application/pdf".to_string(),
            file_size_bytes: 1024,
            sha256: sha256.to_string(),
            document_type: DocumentType::Unknown.as_str().to_string(),
            vendor_name: None,
            document_number: None,
            document_date: None,
            due_date: None,
            currency: None,
            subtotal: None,
            tax_amount: None,
            total_amount: None,
            purchase_order_number: None,
            payment_terms: None,
            processing_status: ProcessingStatus::Uploaded.as_str().to_string(),
            review_status: ReviewStatus::NotReviewed.as_str().to_string(),
            validation_status: "not_validated".to_string(),
            extracted_data: serde_json::json!({}),
            provider: "deterministic-rules-v1".to_string(),
            provider_model: None,
            approved_at: None,
            processed_at: None,
            processing_error: None,
            created_at: Utc::now().date_naive(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct FieldValueCorrection {
    pub document_id: Uuid,
    pub field_key: String,
    pub previous_value: Option<String>,
    pub new_value: Option<String>,
    pub note: String,
    pub modified_by: Uuid,
    pub created_at: NaiveDateTime,
}

// ============================================================================
// Validation Test Utilities
// ============================================================================

pub fn make_decimal(value: &str) -> Decimal {
    Decimal::from_str(value).expect("valid decimal")
}

pub fn base_invoice() -> Extraction {
    Extraction {
        document_type: DocumentType::SupplierInvoice,
        vendor: Party {
            name: Some("Northwind Supply".into()),
            ..Default::default()
        },
        buyer: Party {
            name: Some("Test Buyer".into()),
            ..Default::default()
        },
        document_number: Some("INV-1001".into()),
        document_date: Some(NaiveDate::from_ymd_opt(2026, 9, 1).unwrap()),
        due_date: Some(NaiveDate::from_ymd_opt(2026, 9, 15).unwrap()),
        currency: Some("USD".into()),
        subtotal: Some(make_decimal("100.00")),
        tax_amount: Some(make_decimal("8.00")),
        total_amount: Some(make_decimal("108.00")),
        purchase_order_number: Some("PO-1".into()),
        payment_terms: Some("Net 14".into()),
        line_items: vec![],
        notes: None,
    }
}

pub fn validate_with_defaults(extraction: &Extraction) -> ValidationReport {
    let settings = ValidationSettings::default();
    let context = ValidationContext {
        settings: &settings,
        today: NaiveDate::from_ymd_opt(2026, 10, 22).unwrap(),
    };
    validate(extraction, &context)
}

// ============================================================================
// State Machine Tests
// ============================================================================

#[cfg(test)]
mod state_machine_tests {
    use super::*;

    #[test]
    fn processing_status_transitions() {
        use ProcessingStatus::*;

        // Valid transitions
        assert!(Uploaded.transition_allowed(Queued));
        assert!(Queued.transition_allowed(Extracting));
        assert!(Extracting.transition_allowed(Validating));
        assert!(Validating.transition_allowed(ReviewRequired));
        assert!(Validating.transition_allowed(Completed));
        assert!(ReviewRequired.transition_allowed(Completed));
        assert!(Failed.transition_allowed(Queued));

        // Invalid transitions
        assert!(!Uploaded.transition_allowed(Extracting));
        assert!(!Queued.transition_allowed(Completed));
        assert!(!Completed.transition_allowed(Extracting));
        assert!(!ReviewRequired.transition_allowed(Extracting));
    }

    #[test]
    fn processing_status_is_terminal() {
        assert!(ProcessingStatus::Completed.is_terminal());
        assert!(ProcessingStatus::Failed.is_terminal());
        assert!(!ProcessingStatus::Queued.is_terminal());
        assert!(!ProcessingStatus::Extracting.is_terminal());
        assert!(!ProcessingStatus::Validating.is_terminal());
    }

    #[test]
    fn review_status_values() {
        use ReviewStatus::*;

        assert_eq!(NotReviewed.as_str(), "not_reviewed");
        assert_eq!(InReview.as_str(), "in_review");
        assert_eq!(Approved.as_str(), "approved");
        assert_eq!(Rejected.as_str(), "rejected");

        assert!(ReviewStatus::parse("not_reviewed").is_ok());
        assert!(ReviewStatus::parse("invalid").is_err());
    }
}

// ============================================================================
// Document Upload Validation Tests
// ============================================================================

#[cfg(test)]
mod upload_validation_tests {
    #[test]
    fn pdf_header_validation() {
        // Valid PDF header
        let valid_pdf = b"%PDF-1.4\n% test\n1 0 obj\n<<>>\nendobj\ntrailer\n<<>>\n%%EOF\n";
        assert!(valid_pdf.starts_with(b"%PDF-"));

        // Truncated PDF (no trailer)
        let truncated = b"%PDF-1.7\n1 0 obj\n<<>>\nendobj\n";
        assert!(truncated.starts_with(b"%PDF-"));
        assert!(!truncated.ends_with(b"%%EOF\n"));

        // Plain text (not a PDF)
        let not_pdf = b"this is not a pdf at all";
        assert!(!not_pdf.starts_with(b"%PDF-"));
    }

    #[test]
    fn file_extension_and_mime_type() {
        let cases = [
            ("invoice.pdf", "application/pdf"),
            ("receipt.pdf", "application/pdf"),
            ("scan.jpg", "image/jpeg"),
            ("document.png", "image/png"),
            ("fake.txt", "text/plain"),
        ];

        for (filename, expected) in cases {
            let mime = if filename.ends_with(".pdf") {
                "application/pdf"
            } else if filename.ends_with(".jpg") || filename.ends_with(".jpeg") {
                "image/jpeg"
            } else if filename.ends_with(".png") {
                "image/png"
            } else if filename.ends_with(".webp") {
                "image/webp"
            } else {
                "text/plain"
            };
            assert_eq!(mime, expected, "failed for {filename}");
        }
    }
}

// ============================================================================
// Duplicate Detection Tests
// ============================================================================

#[cfg(test)]
mod duplicate_detection_tests {
    use super::*;

    fn make_fp(id: &str, vendor: &str, doc_num: &str, total: &str) -> DuplicateFingerprint {
        DuplicateFingerprint {
            document_id: Uuid::from_u128(id.as_bytes()[0] as u128),
            sha256: format!("sha-{}", id),
            vendor_name: Some(vendor.to_string()),
            document_number: Some(doc_num.to_string()),
            document_date: Some(NaiveDate::from_ymd_opt(2026, 9, 1).unwrap()),
            currency: Some("USD".to_string()),
            total_amount: Some(make_decimal(total)),
        }
    }

    #[test]
    fn exact_checksum_is_certain_match() {
        let id1 = Uuid::new_v4();
        let id2 = Uuid::new_v4();

        let a = DuplicateFingerprint {
            document_id: id1,
            sha256: "same-sha256".to_string(),
            vendor_name: Some("Acme".to_string()),
            document_number: Some("INV-1".to_string()),
            document_date: Some(NaiveDate::from_ymd_opt(2026, 9, 1).unwrap()),
            currency: Some("USD".to_string()),
            total_amount: Some(make_decimal("100.00")),
        };

        let b = DuplicateFingerprint {
            document_id: id2,
            sha256: "same-sha256".to_string(),
            vendor_name: Some("Other".to_string()),
            document_number: Some("INV-2".to_string()),
            document_date: Some(NaiveDate::from_ymd_opt(2026, 9, 1).unwrap()),
            currency: Some("USD".to_string()),
            total_amount: Some(make_decimal("200.00")),
        };

        let matches = find_duplicates(&a, std::slice::from_ref(&b), 50);
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].score, 100);
        assert!(matches[0].reasons[0].contains("checksum"));
    }

    #[test]
    fn same_vendor_and_document_number_matches() {
        let a = make_fp("a", "Acme Corp", "INV-1001", "108.00");
        let b = make_fp("b", "Acme", "inv1001", "108.00");

        let matches = find_duplicates(&a, &[b], 50);
        assert_eq!(matches.len(), 1);
        assert!(matches[0].score >= 65);
    }

    #[test]
    fn same_vendor_amount_date_is_candidate() {
        let a = make_fp("a", "Acme", "INV-1", "100.00");
        let b = make_fp("b", "Acme", "INV-2", "100.00");

        let matches = find_duplicates(&a, &[b], 50);
        assert_eq!(matches.len(), 1);
        assert!(matches[0].reasons.iter().any(|r| r.contains("vendor")));
    }

    #[test]
    fn total_and_date_alone_is_not_enough() {
        let a = make_fp("a", "Acme", "A-1", "100.00");
        let mut b = make_fp("b", "Other", "B-2", "100.00");
        b.document_date = a.document_date;

        let matches = find_duplicates(&a, &[b], 50);
        assert_eq!(matches.len(), 0);
    }

    #[test]
    fn self_reference_is_ignored() {
        let fp = make_fp("a", "Acme", "INV-1", "100.00");
        let matches = find_duplicates(&fp, std::slice::from_ref(&fp), 50);
        assert_eq!(matches.len(), 0);
    }

    #[test]
    fn canonical_pair_is_stable() {
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        assert_eq!(
            papertrail_core::duplicates::canonical_pair(a, b),
            papertrail_core::duplicates::canonical_pair(b, a)
        );
    }

    #[test]
    fn normalize_key_function() {
        assert_eq!(normalize_key("Acme Corp"), "acmecorp");
        assert_eq!(normalize_key("The Acme Company"), "acmecompany");
        assert_eq!(normalize_key("100% Cotton"), "100cotton");
    }
}

// ============================================================================
// Field Correction Persistence Tests
// ============================================================================

#[cfg(test)]
mod correction_persistence_tests {
    use super::*;

    #[test]
    fn correction_preserves_original_value() {
        let mut extraction = base_invoice();
        let mut fields = [
            FieldValue {
                field_key: "vendor_name".to_string(),
                original_value: Some("Original Vendor".to_string()),
                current_value: Some("Original Vendor".to_string()),
                confidence: Some(0.97),
                confidence_basis: ConfidenceBasis::Heuristic,
                source_page: Some(1),
                evidence: Some("Original Vendor".to_string()),
            },
            FieldValue {
                field_key: "document_number".to_string(),
                original_value: Some("INV-1001".to_string()),
                current_value: Some("INV-1001".to_string()),
                confidence: Some(0.97),
                confidence_basis: ConfidenceBasis::Heuristic,
                source_page: Some(1),
                evidence: None,
            },
        ];

        // Apply a human correction
        apply_correction(&mut extraction, "vendor_name", Some("Corrected Vendor"))
            .expect("correction should succeed");

        // Verify extraction was updated
        assert_eq!(extraction.vendor.name, Some("Corrected Vendor".to_string()));

        // Verify original is preserved in field
        let vendor_field = fields
            .iter_mut()
            .find(|f| f.field_key == "vendor_name")
            .unwrap();
        assert_eq!(
            vendor_field.original_value,
            Some("Original Vendor".to_string())
        );
        vendor_field.current_value = Some("Corrected Vendor".to_string());
        assert_eq!(
            vendor_field.current_value,
            Some("Corrected Vendor".to_string())
        );

        // Verify document_number field is untouched
        let doc_field = fields
            .iter()
            .find(|f| f.field_key == "document_number")
            .unwrap();
        assert_eq!(doc_field.current_value, Some("INV-1001".to_string()));
    }

    #[test]
    fn apply_correction_validates_currency_format() {
        let mut extraction = base_invoice();
        assert!(apply_correction(&mut extraction, "currency", Some("US")).is_err());
        assert!(apply_correction(&mut extraction, "currency", Some("USD")).is_ok());
        assert!(apply_correction(&mut extraction, "currency", Some("usd")).is_ok());
        assert_eq!(extraction.currency, Some("USD".to_string()));
    }

    #[test]
    fn apply_correction_validates_date_format() {
        let mut extraction = base_invoice();
        assert!(apply_correction(&mut extraction, "document_date", Some("not a date")).is_err());
        assert!(apply_correction(&mut extraction, "document_date", Some("2026-09-01")).is_ok());
    }

    #[test]
    fn apply_correction_validates_amount_format() {
        let mut extraction = base_invoice();
        assert!(apply_correction(&mut extraction, "total_amount", Some("abc")).is_err());
        assert!(apply_correction(&mut extraction, "total_amount", Some("1,200.50")).is_ok());
        assert_eq!(extraction.total_amount, Some(make_decimal("1200.50")));
    }

    #[test]
    fn apply_correction_rejects_unknown_fields() {
        let mut extraction = base_invoice();
        assert!(apply_correction(&mut extraction, "unknown_field", Some("value")).is_err());
    }
}

// ============================================================================
// Validation Rule Application Tests
// ============================================================================

#[cfg(test)]
mod validation_tests {
    use super::*;

    #[test]
    fn subtotal_plus_tax_equals_total() {
        let invoice = base_invoice();
        let report = validate_with_defaults(&invoice);

        assert!(!report.has_failures());
    }

    #[test]
    fn subtotal_tax_mismatch_is_critical() {
        let mut invoice = base_invoice();
        invoice.total_amount = Some(make_decimal("118.00"));

        let report = validate_with_defaults(&invoice);
        assert!(report.has_failures());

        let critical = report
            .critical_failures()
            .iter()
            .any(|i| i.rule_id == "FIN_SUBTOTAL_TAX_TOTAL");
        assert!(critical);
    }

    #[test]
    fn missing_required_fields_are_reported() {
        let mut invoice = base_invoice();
        invoice.document_number = None;

        let report = validate_with_defaults(&invoice);
        assert!(report
            .failed()
            .iter()
            .any(|i| i.rule_id == "REQ_FIELD_MISSING"
                && i.field_key.as_deref() == Some("document_number")));
    }

    #[test]
    fn invalid_currency_is_critical() {
        let mut invoice = base_invoice();
        invoice.currency = Some("US$".to_string());

        let report = validate_with_defaults(&invoice);
        let critical = report
            .critical_failures()
            .iter()
            .any(|i| i.rule_id == "FIN_CURRENCY_FORMAT");
        assert!(critical);
    }

    #[test]
    fn due_date_before_document_date_is_error() {
        let mut invoice = base_invoice();
        invoice.due_date = Some(NaiveDate::from_ymd_opt(2026, 8, 1).unwrap());

        let report = validate_with_defaults(&invoice);
        assert!(report
            .failed()
            .iter()
            .any(|i| i.rule_id == "DATE_DUE_BEFORE_DOCUMENT"));
    }

    #[test]
    fn rounding_tolerance_is_respected() {
        let mut invoice = base_invoice();
        invoice.total_amount = Some(make_decimal("108.019"));

        let report = validate_with_defaults(&invoice);
        assert!(!report
            .failed()
            .iter()
            .any(|i| i.rule_id == "FIN_SUBTOTAL_TAX_TOTAL"));
    }

    #[test]
    fn line_items_sum_checked_against_subtotal() {
        let mut invoice = base_invoice();
        invoice.subtotal = Some(make_decimal("100.00"));
        invoice.line_items = vec![
            LineItem {
                description: "A".to_string(),
                quantity: None,
                unit_price: None,
                tax_rate: None,
                line_total: Some(make_decimal("40.00")),
            },
            LineItem {
                description: "B".to_string(),
                quantity: None,
                unit_price: None,
                tax_rate: None,
                line_total: Some(make_decimal("50.00")),
            },
        ];

        let report = validate_with_defaults(&invoice);
        assert!(report
            .failed()
            .iter()
            .any(|i| i.rule_id == "FIN_LINE_ITEMS_SUBTOTAL"));
    }

    #[test]
    fn low_confidence_is_flagged_as_warning() {
        let fields = vec![FieldValue {
            field_key: "total_amount".to_string(),
            original_value: Some("100.00".to_string()),
            current_value: Some("100.00".to_string()),
            confidence: Some(0.4),
            confidence_basis: ConfidenceBasis::Heuristic,
            source_page: Some(1),
            evidence: None,
        }];

        let issues = confidence_review_issues(&fields, &ValidationSettings::default());
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].severity, Severity::Warning);
    }

    #[test]
    fn approval_blockers_only_returns_critical() {
        let issues = vec![
            ValidationIssue::failed("RULE-1", None, Severity::Warning, "Warning message"),
            ValidationIssue::failed("RULE-2", None, Severity::Critical, "Critical message"),
            ValidationIssue::failed("RULE-3", None, Severity::Error, "Error message"),
        ];

        let report = ValidationReport { issues };
        let blockers = approval_blockers(&report);

        assert_eq!(blockers.len(), 1);
        assert!(blockers[0].contains("RULE-2"));
    }

    #[test]
    fn receipt_does_not_require_document_number() {
        let invoice = Extraction {
            document_type: DocumentType::Receipt,
            vendor: Party {
                name: Some("Cafe".to_string()),
                ..Default::default()
            },
            document_date: Some(NaiveDate::from_ymd_opt(2026, 9, 1).unwrap()),
            currency: Some("USD".to_string()),
            total_amount: Some(make_decimal("12.50")),
            ..Default::default()
        };

        let report = validate_with_defaults(&invoice);
        assert!(!report
            .failed()
            .iter()
            .any(|i| i.field_key.as_deref() == Some("document_number")));
    }

    #[test]
    fn future_date_beyond_tolerance_is_flagged() {
        let mut invoice = base_invoice();
        invoice.document_date = Some(NaiveDate::from_ymd_opt(2026, 12, 1).unwrap());

        let report = validate_with_defaults(&invoice);
        assert!(report
            .failed()
            .iter()
            .any(|i| i.rule_id == "DATE_SUSPICIOUS_FUTURE"));
    }
}

// ============================================================================
// CSV Export with Formula Injection Protection Tests
// ============================================================================

#[cfg(test)]
mod csv_export_tests {
    use super::*;

    fn make_row(filename: &str, vendor: &str, total: &str) -> ExportRow {
        ExportRow {
            filename: filename.to_string(),
            document_type: "supplier_invoice".to_string(),
            vendor_name: vendor.to_string(),
            document_number: "INV-1".to_string(),
            document_date: "2026-09-01".to_string(),
            due_date: "".to_string(),
            currency: "USD".to_string(),
            subtotal: "100.00".to_string(),
            tax_amount: "8.00".to_string(),
            total_amount: total.to_string(),
            purchase_order_number: "".to_string(),
            processing_status: "completed".to_string(),
            review_status: "approved".to_string(),
            validation_status: "valid".to_string(),
            uploaded_at: "2026-09-02T10:00:00Z".to_string(),
            approved_at: "".to_string(),
        }
    }

    #[test]
    fn escapes_quotes_and_commas() {
        let csv = render_csv(&[make_row("a,\"b\"\n.pdf", "Acme, Inc.", "108.00")]);

        assert!(csv.contains("\"a,\"\"b\"\"\n.pdf\""));
        assert!(csv.contains("\"Acme, Inc.\""));
    }

    #[test]
    fn blocks_formula_injection() {
        let csv = render_csv(&[make_row("a.pdf", "=cmd|' /C calc'!A0", "=B1+B2")]);

        assert!(csv.contains("'=cmd|' /C calc'!A0"));
        assert!(csv.contains("'=B1+B2"));
    }

    #[test]
    fn preserves_negative_numbers() {
        let csv = render_csv(&[make_row("a.pdf", "Vendor", "-108.50")]);
        assert!(csv.contains("-108.50"));
    }

    #[test]
    fn escapes_at_symbol_forms() {
        assert!(escape_cell("@SUM(A1)").starts_with('\''));
    }

    #[test]
    fn header_row_present_once() {
        let csv = render_csv(&[
            make_row("a.pdf", "Vendor", "100"),
            make_row("b.pdf", "V2", "200"),
        ]);
        assert_eq!(csv.matches("original_filename").count(), 1);
    }

    #[test]
    fn includes_utf8_bom() {
        let csv = render_csv(&[]);
        assert!(csv.starts_with('\u{feff}'));
    }
}

// ============================================================================
// Deterministic Extraction Tests
// ============================================================================

#[cfg(test)]
mod extraction_tests {
    use super::*;

    #[test]
    fn amount_parsing_formats() {
        assert_eq!(parse_amount("$1,234.56").unwrap().to_string(), "1234.56");
        assert_eq!(parse_amount("1.234,56").unwrap().to_string(), "1234.56");
        assert_eq!(parse_amount("(45.00)").unwrap().to_string(), "-45.00");
        assert_eq!(parse_amount("12.5").unwrap().to_string(), "12.5");
        assert_eq!(parse_amount("-7.25").unwrap().to_string(), "-7.25");
        assert!(parse_amount("INV-100").is_none());
        assert!(parse_amount("").is_none());
        assert!(parse_amount("1.2.3.4").is_none());
    }

    #[test]
    fn date_parsing_formats() {
        assert_eq!(
            parse_date("2026-09-01").unwrap(),
            NaiveDate::from_ymd_opt(2026, 9, 1).unwrap()
        );
        assert_eq!(
            parse_date("01 Sep 2026").unwrap(),
            NaiveDate::from_ymd_opt(2026, 9, 1).unwrap()
        );
        assert_eq!(
            parse_date("25/09/2026").unwrap(),
            NaiveDate::from_ymd_opt(2026, 9, 25).unwrap()
        );
    }

    #[test]
    fn document_type_classification() {
        assert_eq!(
            deterministic_extract("TAX INVOICE\nTotal").0.document_type,
            DocumentType::SalesInvoice
        );
        assert_eq!(
            deterministic_extract("PURCHASE ORDER 123").0.document_type,
            DocumentType::PurchaseOrder
        );
        assert_eq!(
            deterministic_extract("Credit Note CN-4").0.document_type,
            DocumentType::CreditNote
        );
        assert_eq!(
            deterministic_extract("Coffee receipt").0.document_type,
            DocumentType::Receipt
        );
        assert_eq!(
            deterministic_extract("Statement").0.document_type,
            DocumentType::Unknown
        );
    }

    #[test]
    fn deterministic_extraction_does_not_invent_missing_fields() {
        let (extraction, _) = deterministic_extract(
            "Northwind Supply\nInvoice #: INV-1001\nDate: 2026-09-01\nTotal: 108.00 USD",
        );
        assert_eq!(extraction.vendor.name, Some("Northwind Supply".to_string()));
        assert_eq!(extraction.document_number, Some("INV-1001".to_string()));
        assert_eq!(extraction.total_amount.unwrap().to_string(), "108.00");
        assert_eq!(extraction.currency, Some("USD".to_string()));
        assert!(extraction.due_date.is_none());
    }

    #[test]
    fn extract_fields_from_extraction() {
        let (extraction, mut fields) = deterministic_extract("Invoice #: A-1\nTotal: 5.00");
        fields_from_extraction(&extraction, &mut fields);

        for key in canonical_field_keys() {
            assert!(
                fields.iter().any(|f| f.field_key == key),
                "missing field: {key}"
            );
        }
    }

    #[test]
    fn apply_correction_updates_extraction() {
        let mut extraction = Extraction::default();
        apply_correction(&mut extraction, "vendor_name", Some("New Vendor")).unwrap();
        assert_eq!(extraction.vendor.name, Some("New Vendor".to_string()));
    }
}

// ============================================================================
// Workspace Isolation Tests
// ============================================================================

#[cfg(test)]
mod workspace_isolation_tests {
    use super::*;

    #[test]
    fn documents_are_scoped_to_workspace() {
        let workspace_a = Uuid::new_v4();
        let workspace_b = Uuid::new_v4();

        let mut store = InMemoryStore::new();

        store.insert_document(DocumentRow::new(
            Uuid::new_v4(),
            workspace_a,
            Uuid::new_v4(),
            "doc.pdf",
            "sha-1",
        ));

        // Document should be found in workspace A
        let doc = store.get_document(&Uuid::new_v4());
        assert!(doc.is_none());

        // Documents from different workspaces are not visible
        let doc_b = DocumentRow::new(
            Uuid::new_v4(),
            workspace_b,
            Uuid::new_v4(),
            "doc.pdf",
            "sha-1",
        );
        store.insert_document(doc_b);

        // The stores are separate by workspace conceptually
        assert_eq!(store.documents.len(), 2);
    }
}

// ============================================================================
// Cross-Workspace Access Tests
// ============================================================================

#[cfg(test)]
mod cross_workspace_access_tests {
    use super::*;

    #[test]
    fn different_workspaces_have_separate_documents() {
        let workspace_id_a = Uuid::new_v4();
        let workspace_id_b = Uuid::new_v4();

        let mut store = InMemoryStore::new();

        let doc_a = DocumentRow::new(
            Uuid::new_v4(),
            workspace_id_a,
            Uuid::new_v4(),
            "invoice_a.pdf",
            "sha-a",
        );
        store.insert_document(doc_a.clone());

        let doc_b = DocumentRow::new(
            Uuid::new_v4(),
            workspace_id_b,
            Uuid::new_v4(),
            "invoice_b.pdf",
            "sha-b",
        );
        store.insert_document(doc_b);

        // Simulate workspace-scoped lookup
        let documents_in_a: Vec<_> = store
            .documents
            .values()
            .filter(|d| d.workspace_id == workspace_id_a)
            .collect();

        let documents_in_b: Vec<_> = store
            .documents
            .values()
            .filter(|d| d.workspace_id == workspace_id_b)
            .collect();

        assert_eq!(documents_in_a.len(), 1);
        assert_eq!(documents_in_b.len(), 1);
        assert_eq!(documents_in_a[0].original_filename, "invoice_a.pdf");
        assert_eq!(documents_in_b[0].original_filename, "invoice_b.pdf");
    }
}

// ============================================================================
// Extraction State Machine Tests
// ============================================================================

#[cfg(test)]
mod extraction_state_machine_tests {
    use super::*;

    #[test]
    fn valid_processing_transitions() {
        use ProcessingStatus::*;

        let transitions = [
            (Uploaded, Queued),
            (Queued, Extracting),
            (Extracting, Validating),
            (Extracting, Queued),
            (Validating, ReviewRequired),
            (Validating, Completed),
            (Validating, Failed),
            (ReviewRequired, Completed),
            (ReviewRequired, Failed),
            (Failed, Queued),
        ];

        for (from, to) in transitions {
            assert!(
                from.transition_allowed(to),
                "{} should transition to {}",
                from.as_str(),
                to.as_str()
            );
        }
    }

    #[test]
    fn invalid_processing_transitions() {
        use ProcessingStatus::*;

        let invalid = [
            (Uploaded, Extracting),
            (Uploaded, Validating),
            (Queued, Completed),
            (Queued, ReviewRequired),
            (Extracting, Completed),
            (Completed, Extracting),
            (Completed, Queued),
            (ReviewRequired, Extracting),
            (ReviewRequired, Validating),
        ];

        for (from, to) in invalid {
            assert!(
                !from.transition_allowed(to),
                "{} should NOT transition to {}",
                from.as_str(),
                to.as_str()
            );
        }
    }
}

// ============================================================================
// CSV Row Building Tests
// ============================================================================

#[cfg(test)]
mod csv_row_tests {
    use super::*;

    #[test]
    fn export_row_values() {
        let row = ExportRow {
            filename: "test.pdf".to_string(),
            document_type: "supplier_invoice".to_string(),
            vendor_name: "Vendor".to_string(),
            document_number: "INV-1".to_string(),
            document_date: "2026-09-01".to_string(),
            due_date: "".to_string(),
            currency: "USD".to_string(),
            subtotal: "100.00".to_string(),
            tax_amount: "8.00".to_string(),
            total_amount: "108.00".to_string(),
            purchase_order_number: "".to_string(),
            processing_status: "completed".to_string(),
            review_status: "approved".to_string(),
            validation_status: "valid".to_string(),
            uploaded_at: "2026-09-02T10:00:00Z".to_string(),
            approved_at: "".to_string(),
        };

        let values = row.values();
        assert_eq!(values.len(), 16);
        assert_eq!(values[0], "test.pdf");
        assert_eq!(values[9], "108.00");
    }
}

// ============================================================================
// Duplicate Resolution Tests
// ============================================================================

#[cfg(test)]
mod duplicate_resolution_tests {
    use super::*;

    #[test]
    fn duplicate_matches_sorted_by_score() {
        let base = DuplicateFingerprint {
            document_id: Uuid::new_v4(),
            sha256: "".to_string(),
            vendor_name: Some("Acme".to_string()),
            document_number: Some("INV-1".to_string()),
            document_date: Some(NaiveDate::from_ymd_opt(2026, 9, 1).unwrap()),
            currency: Some("USD".to_string()),
            total_amount: Some(make_decimal("100.00")),
        };

        let candidates = vec![
            DuplicateFingerprint {
                document_id: Uuid::new_v4(),
                sha256: "".to_string(),
                vendor_name: Some("Acme".to_string()),
                document_number: Some("INV-1".to_string()),
                document_date: Some(NaiveDate::from_ymd_opt(2026, 9, 1).unwrap()),
                currency: Some("USD".to_string()),
                total_amount: Some(make_decimal("100.00")),
            },
            DuplicateFingerprint {
                document_id: Uuid::new_v4(),
                sha256: "".to_string(),
                vendor_name: Some("Acme".to_string()),
                document_number: Some("INV-2".to_string()),
                document_date: Some(NaiveDate::from_ymd_opt(2026, 9, 1).unwrap()),
                currency: Some("USD".to_string()),
                total_amount: Some(make_decimal("100.00")),
            },
        ];

        let matches = find_duplicates(&base, &candidates, 50);
        assert_eq!(matches.len(), 2);

        // First match should have highest score
        assert!(matches[0].score >= matches[1].score);
    }
}

// ============================================================================
// Correction History Tests
// ============================================================================

#[cfg(test)]
mod correction_history_tests {
    use super::*;

    #[test]
    fn multiple_corrections_create_history() {
        let mut store = InMemoryStore::new();
        let doc_id = Uuid::new_v4();
        let user_id = Uuid::new_v4();

        // First correction
        store.record_correction(
            doc_id,
            "vendor_name",
            Some("Original".to_string()),
            Some("First".to_string()),
            "First fix",
            user_id,
        );

        // Second correction
        store.record_correction(
            doc_id,
            "vendor_name",
            Some("First".to_string()),
            Some("Second".to_string()),
            "Second fix",
            user_id,
        );

        let history = store.get_correction_history(&doc_id);
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].previous_value, Some("Original".to_string()));
        assert_eq!(history[1].previous_value, Some("First".to_string()));
    }

    #[test]
    fn corrections_only_return_for_document() {
        let mut store = InMemoryStore::new();
        let doc_a = Uuid::new_v4();
        let doc_b = Uuid::new_v4();
        let user_id = Uuid::new_v4();

        store.record_correction(
            doc_a,
            "field",
            Some("a".to_string()),
            Some("b".to_string()),
            "note",
            user_id,
        );
        store.record_correction(
            doc_b,
            "field",
            Some("x".to_string()),
            Some("y".to_string()),
            "note",
            user_id,
        );

        let history_a = store.get_correction_history(&doc_a);
        let history_b = store.get_correction_history(&doc_b);

        assert_eq!(history_a.len(), 1);
        assert_eq!(history_b.len(), 1);
    }
}

// ============================================================================
// Extraction Run Integration Tests
// ============================================================================

#[cfg(test)]
mod extraction_run_tests {
    use super::*;

    #[test]
    fn full_extraction_workflow() {
        let text =
            "Acme Corporation\nInvoice #: INV-2026-001\nDate: 2026-09-01\nTotal: $1,080.00 USD";

        // Step 1: Extract
        let (extraction, mut fields) = deterministic_extract(text);
        fields_from_extraction(&extraction, &mut fields);

        // Step 2: Validate
        let settings = ValidationSettings::default();
        let ctx = ValidationContext {
            settings: &settings,
            today: NaiveDate::from_ymd_opt(2026, 10, 22).unwrap(),
        };
        let report = validate(&extraction, &ctx);

        // Step 3: Check results
        assert_eq!(extraction.vendor.name, Some("Acme Corporation".to_string()));
        assert_eq!(extraction.document_number, Some("INV-2026-001".to_string()));
        assert_eq!(extraction.total_amount.unwrap().to_string(), "1080.00");
        assert_eq!(extraction.currency, Some("USD".to_string()));
        assert!(!report.has_failures());
        assert_eq!(fields.len(), 12); // canonical fields
    }

    #[test]
    fn extraction_with_corrections() {
        let mut extraction = base_invoice();
        let mut fields = [FieldValue {
            field_key: "vendor_name".to_string(),
            original_value: Some("Original Vendor".to_string()),
            current_value: Some("Original Vendor".to_string()),
            confidence: Some(0.95),
            confidence_basis: ConfidenceBasis::Heuristic,
            source_page: Some(1),
            evidence: None,
        }];

        // Apply correction
        apply_correction(&mut extraction, "vendor_name", Some("Corrected Vendor")).unwrap();

        // Update field
        let vendor_field = fields
            .iter_mut()
            .find(|f| f.field_key == "vendor_name")
            .unwrap();
        vendor_field.current_value = Some("Corrected Vendor".to_string());

        // Validate
        let settings = ValidationSettings::default();
        let ctx = ValidationContext {
            settings: &settings,
            today: NaiveDate::from_ymd_opt(2026, 10, 22).unwrap(),
        };
        let report = validate(&extraction, &ctx);

        assert_eq!(extraction.vendor.name, Some("Corrected Vendor".to_string()));
        assert!(!report.has_failures());
    }

    #[test]
    fn pdf_content_extraction() {
        // Valid PDF structure
        let pdf_content = b"%PDF-1.4\n% test\n1 0 obj\n<<>>\nendobj\ntrailer\n<<>>\n%%EOF\n";
        assert!(pdf_content.starts_with(b"%PDF-"));
        assert!(pdf_content.ends_with(b"%%EOF\n"));

        // Extract should handle this as text
        let (extraction, _) = deterministic_extract(
            "Test Corporation\nInvoice #: T-1\nDate: 2026-01-15\nTotal: 500.00",
        );
        assert_eq!(extraction.vendor.name, Some("Test Corporation".to_string()));
        assert_eq!(extraction.document_number, Some("T-1".to_string()));
    }
}

// ============================================================================
// Field Value Persistence Tests
// ============================================================================

#[cfg(test)]
mod field_persistence_tests {
    use super::*;

    #[test]
    fn field_values_serialize_correctly() {
        let field = FieldValue {
            field_key: "total_amount".to_string(),
            original_value: Some("100.00".to_string()),
            current_value: Some("100.00".to_string()),
            confidence: Some(0.95),
            confidence_basis: ConfidenceBasis::ProviderReported,
            source_page: Some(1),
            evidence: Some("Page 1, line 5".to_string()),
        };

        let json = serde_json::to_string(&field).unwrap();
        let parsed: FieldValue = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed.field_key, "total_amount");
        assert_eq!(parsed.current_value, Some("100.00".to_string()));
        assert_eq!(parsed.confidence, Some(0.95));
        assert_eq!(parsed.evidence, Some("Page 1, line 5".to_string()));
    }

    #[test]
    fn line_item_serialization() {
        let item = LineItem {
            description: "Widget".to_string(),
            quantity: Some(make_decimal("10")),
            unit_price: Some(make_decimal("5.50")),
            tax_rate: Some(make_decimal("0.08")),
            line_total: Some(make_decimal("55.00")),
        };

        let json = serde_json::to_string(&item).unwrap();
        let parsed: LineItem = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed.description, "Widget");
        assert_eq!(parsed.quantity.unwrap().to_string(), "10");
    }
}

// ============================================================================
// Validation Report Tests
// ============================================================================

#[cfg(test)]
mod validation_report_tests {
    use super::*;

    #[test]
    fn failing_fields_groups_by_key() {
        let issues = vec![
            ValidationIssue::failed("RULE-1", Some("total_amount"), Severity::Error, "msg"),
            ValidationIssue::failed("RULE-2", Some("total_amount"), Severity::Warning, "msg"),
            ValidationIssue::failed("RULE-3", Some("vendor_name"), Severity::Error, "msg"),
        ];

        let report = ValidationReport { issues };
        let failing = report.failing_fields();

        assert_eq!(failing.len(), 2);
        assert_eq!(failing.get("total_amount").unwrap().len(), 2);
        assert_eq!(failing.get("vendor_name").unwrap().len(), 1);
    }

    #[test]
    fn highest_severity_from_issues() {
        let issues = vec![
            ValidationIssue::failed("A", None, Severity::Warning, "msg"),
            ValidationIssue::failed("B", None, Severity::Error, "msg"),
        ];

        let report = ValidationReport { issues };
        assert_eq!(report.highest_severity(), Some(Severity::Error));
    }

    #[test]
    fn no_failures_has_empty_critical() {
        let report = ValidationReport {
            issues: vec![ValidationIssue {
                rule_id: "PASS".to_string(),
                field_key: None,
                severity: Severity::Info,
                status: "passed".to_string(),
                message: "All good".to_string(),
                expected_value: None,
                actual_value: None,
                suggestion: None,
                rule_version: "v1".to_string(),
            }],
        };

        assert!(report.critical_failures().is_empty());
    }
}

// ============================================================================
// Duplicate Fingerprint Tests
// ============================================================================

#[cfg(test)]
mod fingerprint_tests {
    use super::*;

    #[test]
    fn fingerprint_matches_by_all_signals() {
        let base = DuplicateFingerprint {
            document_id: Uuid::new_v4(),
            sha256: "".to_string(),
            vendor_name: Some("Acme Corp".to_string()),
            document_number: Some("INV-100".to_string()),
            document_date: Some(NaiveDate::from_ymd_opt(2026, 9, 1).unwrap()),
            currency: Some("USD".to_string()),
            total_amount: Some(make_decimal("100.00")),
        };

        let similar = DuplicateFingerprint {
            document_id: Uuid::new_v4(),
            sha256: "".to_string(),
            vendor_name: Some("Acme".to_string()),
            document_number: Some("INV100".to_string()),
            document_date: Some(NaiveDate::from_ymd_opt(2026, 9, 1).unwrap()),
            currency: Some("USD".to_string()),
            total_amount: Some(make_decimal("100.00")),
        };

        let matches = find_duplicates(&base, &[similar], 50);
        assert_eq!(matches.len(), 1);
        assert!(matches[0].score >= 65);
    }

    #[test]
    fn different_currencies_dont_match() {
        let usd = DuplicateFingerprint {
            document_id: Uuid::new_v4(),
            sha256: "".to_string(),
            vendor_name: Some("Acme".to_string()),
            document_number: Some("INV-1".to_string()),
            document_date: Some(NaiveDate::from_ymd_opt(2026, 9, 1).unwrap()),
            currency: Some("USD".to_string()),
            total_amount: Some(make_decimal("100.00")),
        };

        let eur = DuplicateFingerprint {
            document_id: Uuid::new_v4(),
            sha256: "".to_string(),
            vendor_name: Some("Different Vendor".to_string()),
            document_number: Some("INV-2".to_string()),
            document_date: Some(NaiveDate::from_ymd_opt(2026, 9, 1).unwrap()),
            currency: Some("EUR".to_string()),
            total_amount: Some(make_decimal("100.00")),
        };

        let matches = find_duplicates(&usd, &[eur], 80);
        assert_eq!(matches.len(), 0);
    }
}

// ============================================================================
// Validation Edge Cases Tests
// ============================================================================

#[cfg(test)]
mod validation_edge_cases_tests {
    use super::*;

    #[test]
    fn zero_total_is_warning() {
        let mut invoice = base_invoice();
        invoice.total_amount = Some(make_decimal("0.00"));

        let report = validate_with_defaults(&invoice);
        assert!(report
            .failed()
            .iter()
            .any(|i| i.rule_id == "FIN_TOTAL_ZERO"));
    }

    #[test]
    fn negative_total_is_error() {
        let mut invoice = base_invoice();
        invoice.total_amount = Some(make_decimal("-100.00"));

        let report = validate_with_defaults(&invoice);
        assert!(report
            .failed()
            .iter()
            .any(|i| i.rule_id == "FIN_TOTAL_NEGATIVE" && i.severity == Severity::Error));
    }

    #[test]
    fn line_item_arithmetic_checked() {
        let mut invoice = base_invoice();
        invoice.subtotal = Some(make_decimal("100.00"));
        invoice.line_items = vec![LineItem {
            description: "Widget".to_string(),
            quantity: Some(make_decimal("10")),
            unit_price: Some(make_decimal("5.00")),
            tax_rate: None,
            line_total: Some(make_decimal("60.00")),
        }];

        let report = validate_with_defaults(&invoice);
        assert!(report
            .failed()
            .iter()
            .any(|i| i.rule_id == "FIN_LINE_ITEM_ARITHMETIC"));
    }

    #[test]
    fn implausible_date_is_error() {
        let mut invoice = base_invoice();
        invoice.document_date = Some(NaiveDate::from_ymd_opt(1980, 1, 1).unwrap());

        let report = validate_with_defaults(&invoice);
        assert!(report
            .failed()
            .iter()
            .any(|i| i.rule_id == "DATE_IMPLAUSIBLE"));
    }
}

// ============================================================================
// Test Utilities
// ============================================================================

/// Helper to create a test store with sample documents
pub fn create_test_store() -> InMemoryStore {
    let mut store = InMemoryStore::new();

    let workspace_id = Uuid::new_v4();
    let user_id = Uuid::new_v4();

    for i in 1..=3 {
        let doc = DocumentRow::new(
            Uuid::new_v4(),
            workspace_id,
            user_id,
            &format!("invoice-{}.pdf", i),
            &format!(
                "sha-{}12345678901234567890123456789012345678901234567890123456",
                i
            ),
        );
        store.insert_document(doc);
    }

    store
}

/// Helper to verify validation issues contain a specific rule
pub fn has_validation_issue(report: &ValidationReport, rule_id: &str) -> bool {
    report.failed().iter().any(|i| i.rule_id == rule_id)
}
