use std::collections::BTreeMap;

use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::models::{
    DocumentType, Extraction, FieldValue, Severity, ValidationIssue, ValidationSettings,
};

pub const RULE_VERSION: &str = "2026-10-v1";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ValidationReport {
    pub issues: Vec<ValidationIssue>,
}

impl ValidationReport {
    pub fn failed(&self) -> Vec<&ValidationIssue> {
        self.issues
            .iter()
            .filter(|i| i.status == "failed")
            .collect()
    }

    pub fn critical_failures(&self) -> Vec<&ValidationIssue> {
        self.issues
            .iter()
            .filter(|i| i.status == "failed" && i.severity == Severity::Critical)
            .collect()
    }

    pub fn highest_severity(&self) -> Option<Severity> {
        self.failed().iter().map(|i| i.severity).max()
    }

    pub fn has_failures(&self) -> bool {
        self.issues.iter().any(|i| i.status == "failed")
    }

    /// Field keys that should be highlighted in the review UI.
    pub fn failing_fields(&self) -> BTreeMap<String, Vec<&ValidationIssue>> {
        let mut map: BTreeMap<String, Vec<&ValidationIssue>> = BTreeMap::new();
        for issue in self.failed() {
            if let Some(key) = &issue.field_key {
                map.entry(key.clone()).or_default().push(issue);
            }
        }
        map
    }
}

pub struct ValidationContext<'a> {
    pub settings: &'a ValidationSettings,
    pub today: NaiveDate,
}

pub fn validate(extraction: &Extraction, ctx: &ValidationContext<'_>) -> ValidationReport {
    let mut report = ValidationReport::default();
    let required = required_fields(extraction.document_type);

    for &key in required {
        let (present, what) = match key {
            "vendor_name" => (
                extraction.vendor.name.as_deref().is_some_and(non_blank),
                "Vendor name",
            ),
            "document_number" => (
                extraction.document_number.as_deref().is_some_and(non_blank),
                "Document number",
            ),
            "document_date" => (extraction.document_date.is_some(), "Document date"),
            "currency" => (
                extraction
                    .currency
                    .as_deref()
                    .is_some_and(|c| !c.trim().is_empty()),
                "Currency",
            ),
            "total_amount" => (extraction.total_amount.is_some(), "Total amount"),
            "due_date" => (extraction.due_date.is_some(), "Due date"),
            _ => (true, "Field"),
        };
        if !present {
            let severity = match (extraction.document_type, key) {
                (DocumentType::Receipt, "document_number") => Severity::Warning,
                (DocumentType::Unknown | DocumentType::Other, _) => Severity::Warning,
                _ => Severity::Error,
            };
            report.issues.push(ValidationIssue::failed(
                "REQ_FIELD_MISSING",
                Some(key),
                severity,
                format!(
                    "{what} is required for a {}",
                    extraction.document_type.label().to_lowercase()
                ),
            ));
        }
    }

    // Currency format.
    if let Some(currency) = &extraction.currency {
        let trimmed = currency.trim();
        if !trimmed.is_empty() {
            let valid = trimmed.len() == 3 && trimmed.chars().all(|c| c.is_ascii_alphabetic());
            if !valid {
                report.issues.push(
                    ValidationIssue::failed(
                        "FIN_CURRENCY_FORMAT",
                        Some("currency"),
                        Severity::Critical,
                        "Currency must be a three-letter ISO 4217 code.",
                    )
                    .with_values("ISO 4217 code (e.g. USD)", trimmed.to_string()),
                );
            }
        }
    }

    if let Some(total) = extraction.total_amount {
        if total < Decimal::ZERO {
            report.issues.push(
                ValidationIssue::failed(
                    "FIN_TOTAL_NEGATIVE",
                    Some("total_amount"),
                    Severity::Error,
                    "Total amount is negative. Credit notes should use the credit_note document type.",
                )
                .with_values(">= 0", money(total)),
            );
        } else if total == Decimal::ZERO {
            report.issues.push(
                ValidationIssue::failed(
                    "FIN_TOTAL_ZERO",
                    Some("total_amount"),
                    Severity::Warning,
                    "Total amount is zero. Confirm this is intentional.",
                )
                .with_values("> 0", "0.00"),
            );
        }
        if total.scale() > 2 {
            report.issues.push(
                ValidationIssue::failed(
                    "FIN_PRECISION",
                    Some("total_amount"),
                    Severity::Warning,
                    "Total has more than two decimal places. It may be a unit price or an extraction error.",
                )
                .with_values("2 decimal places", total.to_string()),
            );
        }
    }

    // Subtotal + tax = total.
    if let (Some(subtotal), Some(total)) = (extraction.subtotal, extraction.total_amount) {
        let tax = extraction.tax_amount.unwrap_or(Decimal::ZERO);
        let expected = subtotal + tax;
        let diff = (expected - total).abs();
        if diff > ctx.settings.rounding_tolerance {
            let severity = if extraction.tax_amount.is_some() {
                Severity::Critical
            } else {
                Severity::Warning
            };
            let message = if extraction.tax_amount.is_some() {
                "Subtotal plus tax does not equal the total."
            } else {
                "Subtotal plus tax (tax not extracted) does not equal the total. Tax may be missing."
            };
            report.issues.push(
                ValidationIssue::failed(
                    "FIN_SUBTOTAL_TAX_TOTAL",
                    Some("total_amount"),
                    severity,
                    message,
                )
                .with_values(money(expected), money(total)),
            );
        }
    }

    // Line items against subtotal.
    if !extraction.line_items.is_empty() {
        let complete = extraction.line_items.iter().all(|l| l.line_total.is_some());
        if complete {
            let sum: Decimal = extraction
                .line_items
                .iter()
                .filter_map(|l| l.line_total)
                .sum();
            if let Some(subtotal) = extraction.subtotal {
                let diff = (sum - subtotal).abs();
                if diff > ctx.settings.rounding_tolerance {
                    report.issues.push(
                        ValidationIssue::failed(
                            "FIN_LINE_ITEMS_SUBTOTAL",
                            Some("subtotal"),
                            Severity::Error,
                            "Line-item totals do not add up to the extracted subtotal.",
                        )
                        .with_values(money(subtotal), money(sum)),
                    );
                }
            }
            for (idx, item) in extraction.line_items.iter().enumerate() {
                if let (Some(qty), Some(unit), Some(line_total)) =
                    (item.quantity, item.unit_price, item.line_total)
                {
                    let expected = qty * unit;
                    if (expected - line_total).abs() > ctx.settings.rounding_tolerance {
                        report.issues.push(
                            ValidationIssue::failed(
                                "FIN_LINE_ITEM_ARITHMETIC",
                                Some("line_items"),
                                Severity::Warning,
                                format!(
                                    "Line {} total does not equal quantity × unit price.",
                                    idx + 1
                                ),
                            )
                            .with_values(money(expected), money(line_total)),
                        );
                    }
                }
            }
        }
    }

    // Dates.
    if let Some(doc_date) = extraction.document_date {
        let suspicious = ctx.today + chrono::Duration::days(ctx.settings.suspicious_future_days);
        if doc_date > suspicious {
            report.issues.push(
                ValidationIssue::failed(
                    "DATE_SUSPICIOUS_FUTURE",
                    Some("document_date"),
                    Severity::Warning,
                    "Document date is in the future beyond the configured tolerance.",
                )
                .with_values(format!("on or before {suspicious}"), doc_date.to_string()),
            );
        }
        // Reject dates that are implausible for a business document.
        if doc_date.year() < 1990 || doc_date.year() > ctx.today.year() + 5 {
            report.issues.push(
                ValidationIssue::failed(
                    "DATE_IMPLAUSIBLE",
                    Some("document_date"),
                    Severity::Error,
                    "Document date is outside the plausible range for a business document.",
                )
                .with_values("1990–present+5y", doc_date.to_string()),
            );
        }
    }
    if let (Some(doc_date), Some(due_date)) = (extraction.document_date, extraction.due_date) {
        if due_date < doc_date {
            report.issues.push(
                ValidationIssue::failed(
                    "DATE_DUE_BEFORE_DOCUMENT",
                    Some("due_date"),
                    Severity::Error,
                    "Due date is earlier than the document date.",
                )
                .with_values(format!("on or after {doc_date}"), due_date.to_string()),
            );
        }
    }

    if !ctx.settings.is_type_enabled(extraction.document_type) {
        report.issues.push(ValidationIssue::failed(
            "TYPE_DISABLED",
            Some("document_type"),
            Severity::Warning,
            format!(
                "{} documents are disabled in workspace settings.",
                extraction.document_type.label()
            ),
        ));
    }

    report
}

/// Heuristic confidence review flags. These are explicitly *not* probabilities;
/// they identify fields whose evidence is weak enough to warrant a human look.
pub fn confidence_review_issues(
    fields: &[FieldValue],
    settings: &ValidationSettings,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    for field in fields {
        let value_present = field.current_value.as_deref().is_some_and(non_blank);
        if !value_present {
            continue;
        }
        match field.confidence {
            Some(score) if score < settings.review_confidence_threshold => {
                issues.push(ValidationIssue::failed(
                    "CONF_LOW",
                    Some(&field.field_key),
                    Severity::Warning,
                    format!(
                        "Low confidence ({:.0}%). Verify this value against the source document.",
                        score * 100.0
                    ),
                ));
            }
            None if field.confidence_basis == crate::models::ConfidenceBasis::Unavailable => {
                issues.push(ValidationIssue::failed(
                    "CONF_UNAVAILABLE",
                    Some(&field.field_key),
                    Severity::Warning,
                    "No confidence information is available for this field.",
                ));
            }
            _ => {}
        }
    }
    issues
}

pub fn required_fields(doc_type: DocumentType) -> &'static [&'static str] {
    match doc_type {
        DocumentType::SupplierInvoice | DocumentType::SalesInvoice => &[
            "vendor_name",
            "document_number",
            "document_date",
            "currency",
            "total_amount",
        ],
        DocumentType::Receipt => &["vendor_name", "document_date", "currency", "total_amount"],
        DocumentType::PurchaseOrder => &[
            "vendor_name",
            "document_number",
            "document_date",
            "currency",
            "total_amount",
        ],
        DocumentType::CreditNote => &[
            "vendor_name",
            "document_number",
            "document_date",
            "currency",
            "total_amount",
        ],
        DocumentType::Other | DocumentType::Unknown => &[],
    }
}

pub fn approval_blockers(report: &ValidationReport) -> Vec<String> {
    report
        .critical_failures()
        .into_iter()
        .map(|issue| format!("{}: {}", issue.rule_id, issue.message))
        .collect()
}

pub fn money(value: Decimal) -> String {
    format!("{value:.2}")
}

fn non_blank(value: &str) -> bool {
    !value.trim().is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::LineItem;
    use rust_decimal::Decimal;
    use std::str::FromStr;

    fn dec(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    fn base_invoice() -> Extraction {
        Extraction {
            document_type: DocumentType::SupplierInvoice,
            vendor: crate::models::Party {
                name: Some("Northwind Supply".into()),
                ..Default::default()
            },
            document_number: Some("INV-1001".into()),
            document_date: Some(NaiveDate::from_ymd_opt(2026, 9, 1).unwrap()),
            currency: Some("USD".into()),
            subtotal: Some(dec("100.00")),
            tax_amount: Some(dec("8.00")),
            total_amount: Some(dec("108.00")),
            ..Default::default()
        }
    }

    fn ctx(settings: &ValidationSettings) -> ValidationContext<'_> {
        ValidationContext {
            settings,
            today: NaiveDate::from_ymd_opt(2026, 10, 22).unwrap(),
        }
    }

    #[test]
    fn valid_invoice_has_no_failures() {
        let report = validate(&base_invoice(), &ctx(&ValidationSettings::default()));
        assert!(!report.has_failures(), "{:?}", report.issues);
    }

    #[test]
    fn missing_required_field_is_reported() {
        let mut invoice = base_invoice();
        invoice.document_number = None;
        let report = validate(&invoice, &ctx(&ValidationSettings::default()));
        assert!(report
            .failed()
            .iter()
            .any(|i| i.rule_id == "REQ_FIELD_MISSING"
                && i.field_key.as_deref() == Some("document_number")));
    }

    #[test]
    fn rounding_tolerance_is_respected() {
        let mut invoice = base_invoice();
        invoice.total_amount = Some(dec("108.019"));
        let settings = ValidationSettings::default();
        let report = validate(&invoice, &ctx(&settings));
        assert!(!report
            .failed()
            .iter()
            .any(|i| i.rule_id == "FIN_SUBTOTAL_TAX_TOTAL"));
    }

    #[test]
    fn subtotal_tax_mismatch_is_critical() {
        let mut invoice = base_invoice();
        invoice.total_amount = Some(dec("118.00"));
        let report = validate(&invoice, &ctx(&ValidationSettings::default()));
        assert!(report
            .critical_failures()
            .iter()
            .any(|i| i.rule_id == "FIN_SUBTOTAL_TAX_TOTAL"));
    }

    #[test]
    fn decimal_arithmetic_not_float() {
        let mut invoice = base_invoice();
        invoice.subtotal = Some(dec("0.10"));
        invoice.tax_amount = Some(dec("0.20"));
        invoice.total_amount = Some(dec("0.30"));
        let report = validate(&invoice, &ctx(&ValidationSettings::default()));
        assert!(!report
            .failed()
            .iter()
            .any(|i| i.rule_id == "FIN_SUBTOTAL_TAX_TOTAL"));
    }

    #[test]
    fn line_item_sum_checked() {
        let mut invoice = base_invoice();
        invoice.subtotal = Some(dec("100.00"));
        invoice.line_items = vec![
            LineItem {
                description: "A".into(),
                quantity: None,
                unit_price: None,
                tax_rate: None,
                line_total: Some(dec("40.00")),
            },
            LineItem {
                description: "B".into(),
                quantity: None,
                unit_price: None,
                tax_rate: None,
                line_total: Some(dec("50.00")),
            },
        ];
        let report = validate(&invoice, &ctx(&ValidationSettings::default()));
        assert!(report
            .failed()
            .iter()
            .any(|i| i.rule_id == "FIN_LINE_ITEMS_SUBTOTAL"));
    }

    #[test]
    fn due_date_before_document_is_error() {
        let mut invoice = base_invoice();
        invoice.due_date = Some(NaiveDate::from_ymd_opt(2026, 8, 1).unwrap());
        let report = validate(&invoice, &ctx(&ValidationSettings::default()));
        assert!(report
            .failed()
            .iter()
            .any(|i| i.rule_id == "DATE_DUE_BEFORE_DOCUMENT"));
    }

    #[test]
    fn invalid_currency_is_critical() {
        let mut invoice = base_invoice();
        invoice.currency = Some("US$".into());
        let report = validate(&invoice, &ctx(&ValidationSettings::default()));
        assert!(report
            .critical_failures()
            .iter()
            .any(|i| i.rule_id == "FIN_CURRENCY_FORMAT"));
    }

    #[test]
    fn receipt_does_not_require_number() {
        let invoice = Extraction {
            document_type: DocumentType::Receipt,
            vendor: crate::models::Party {
                name: Some("Cafe".into()),
                ..Default::default()
            },
            document_date: Some(NaiveDate::from_ymd_opt(2026, 9, 1).unwrap()),
            currency: Some("USD".into()),
            total_amount: Some(dec("12.50")),
            ..Default::default()
        };
        let report = validate(&invoice, &ctx(&ValidationSettings::default()));
        assert!(!report
            .failed()
            .iter()
            .any(|i| i.field_key.as_deref() == Some("document_number")));
    }

    #[test]
    fn low_confidence_flag_is_warning() {
        let fields = vec![FieldValue {
            field_key: "total_amount".into(),
            original_value: Some("100.00".into()),
            current_value: Some("100.00".into()),
            confidence: Some(0.4),
            confidence_basis: crate::models::ConfidenceBasis::Heuristic,
            source_page: Some(1),
            evidence: None,
        }];
        let issues = confidence_review_issues(&fields, &ValidationSettings::default());
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].severity, Severity::Warning);
    }
}
