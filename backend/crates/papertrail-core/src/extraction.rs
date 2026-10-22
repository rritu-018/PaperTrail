use std::sync::OnceLock;

use chrono::NaiveDate;
use regex::Regex;
use rust_decimal::Decimal;

use crate::models::{ConfidenceBasis, DocumentType, Extraction, FieldValue, LineItem, Party};

pub fn classify(text: &str) -> DocumentType {
    let lower = text.to_lowercase();
    if lower.contains("credit note") || lower.contains("credit memo") {
        DocumentType::CreditNote
    } else if lower.contains("purchase order") {
        DocumentType::PurchaseOrder
    } else if lower.contains("receipt") {
        DocumentType::Receipt
    } else if lower.contains("sales invoice") || lower.contains("tax invoice") {
        DocumentType::SalesInvoice
    } else if lower.contains("invoice") {
        DocumentType::SupplierInvoice
    } else {
        DocumentType::Unknown
    }
}

fn currency_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"\b(USD|EUR|GBP|CAD|AUD|NZD|CHF|JPY|INR|SGD|HKD|SEK|NOK|DKK|PLN|ZAR|AED|BRL|MXN)\b",
        )
        .expect("currency regex")
    })
}

fn line_item_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^\s*(?:item|line)?\s*[:\-]?\s*(.+?)\s*\|\s*([0-9][0-9.,]*)\s*\|\s*([0-9][0-9.,]*)\s*\|\s*([0-9][0-9.,]*)\s*$")
            .expect("line item regex")
    })
}

/// Parse a money string without ever using floating point. Returns `None`
/// rather than guessing when the value is not a single well-formed number.
pub fn parse_amount(input: &str) -> Option<Decimal> {
    const CURRENCY_CODES: [&str; 21] = [
        "USD", "EUR", "GBP", "INR", "CAD", "AUD", "JPY", "CHF", "CNY", "SEK", "NOK", "DKK", "NZD",
        "SGD", "HKD", "ZAR", "BRL", "MXN", "PLN", "CZK", "TRY",
    ];

    let mut s = input.trim().to_string();
    if s.is_empty() {
        return None;
    }
    let mut negative = false;
    if s.starts_with('(') && s.ends_with(')') {
        negative = true;
        s = s[1..s.len() - 1].to_string();
    }
    if s.to_lowercase().ends_with(" cr") {
        negative = true;
        s.truncate(s.len() - 3);
    }

    // Strip a trailing or leading ISO currency code when it is a separate token.
    for code in CURRENCY_CODES {
        if s.len() > code.len() {
            let head = s[..code.len()].to_uppercase();
            let tail = s[s.len() - code.len()..].to_uppercase();
            if head == code && s[code.len()..].starts_with(|c: char| c.is_whitespace()) {
                s = s[code.len()..].trim_start().to_string();
                break;
            }
            if tail == code && s[..s.len() - code.len()].ends_with(|c: char| c.is_whitespace()) {
                s = s[..s.len() - code.len()].trim_end().to_string();
                break;
            }
        }
    }

    let cleaned: String = s
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '$' | '€' | '£' | '₹' | '¥'))
        .collect();
    let mut cleaned = cleaned;
    // Reject prose: only digits and separators (plus a leading sign) may remain.
    if !cleaned
        .chars()
        .all(|c| c.is_ascii_digit() || c == '.' || c == ',' || c == '-' || c == '+')
    {
        return None;
    }
    if cleaned.starts_with('-') {
        negative = true;
        cleaned.remove(0);
    } else if cleaned.starts_with('+') {
        cleaned.remove(0);
    }
    if cleaned.is_empty() || !cleaned.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }

    let dots = cleaned.matches('.').count();
    let commas = cleaned.matches(',').count();
    if dots > 0 && commas > 0 {
        // The rightmost separator is the decimal separator; the other is grouping.
        let last_dot = cleaned.rfind('.').unwrap_or(0);
        let last_comma = cleaned.rfind(',').unwrap_or(0);
        if last_comma > last_dot {
            cleaned = cleaned.replace('.', "").replace(',', ".");
        } else {
            cleaned = cleaned.replace(',', "");
        }
    } else if commas > 0 {
        if commas == 1 {
            let after = cleaned.rsplit(',').next().unwrap_or("");
            if after.len() <= 2 {
                cleaned = cleaned.replace(',', ".");
            } else if after.len() == 3 {
                cleaned = cleaned.replace(',', "");
            } else {
                return None;
            }
        } else {
            // 1,23,456 -> group separators only when the final group is three digits.
            if cleaned.rsplit(',').next().map(str::len) == Some(3) {
                cleaned = cleaned.replace(',', "");
            } else {
                return None;
            }
        }
    } else if dots > 1 {
        // 1.234.567 has no decimal part; anything else is ambiguous.
        if cleaned.rsplit('.').next().map(str::len) == Some(3) {
            cleaned = cleaned.replace('.', "");
        } else {
            return None;
        }
    }

    if cleaned.matches('.').count() == 0
        && cleaned.len() > 1
        && cleaned.starts_with('0')
        && cleaned != "0"
    {
        // Preserve leading-zero identifiers only when they are not amounts.
        return None;
    }
    if cleaned.chars().filter(|c| c.is_ascii_digit()).count() > 15 {
        return None;
    }
    let value = Decimal::from_str_exact(&cleaned).ok()?;
    Some(if negative { -value } else { value })
}

pub fn parse_date(input: &str) -> Option<NaiveDate> {
    let s = input.trim();
    let s = s.trim_end_matches([',', '.', ';']);
    const FORMATS: [&str; 9] = [
        "%Y-%m-%d",
        "%Y/%m/%d",
        "%d %B %Y",
        "%d %b %Y",
        "%B %d, %Y",
        "%b %d, %Y",
        "%d-%b-%Y",
        "%d %b, %Y",
        "%Y%m%d",
    ];
    for fmt in FORMATS {
        if let Ok(d) = NaiveDate::parse_from_str(s, fmt) {
            return Some(d);
        }
    }
    // Slash dates are ambiguous. Accept them only when one component makes the
    // interpretation unambiguous.
    let parts: Vec<&str> = s.split('/').collect();
    if parts.len() == 3 {
        if let (Ok(a), Ok(b), Ok(c)) = (
            parts[0].parse::<u32>(),
            parts[1].parse::<u32>(),
            parts[2].parse::<i32>(),
        ) {
            if parts[2].len() == 4 {
                if a > 12 && b <= 12 {
                    return NaiveDate::from_ymd_opt(c, b, a);
                }
                if b > 12 && a <= 12 {
                    return NaiveDate::from_ymd_opt(c, a, b);
                }
            }
        }
    }
    None
}

/// Deterministic rule-based extraction used when no AI provider is configured,
/// and as the resilient fallback when a provider fails. It only emits values
/// that match explicit labels. It never fills a field from a guess, and every
/// confidence score is labelled `heuristic` (not a probability).
pub fn deterministic_extract(text: &str) -> (Extraction, Vec<FieldValue>) {
    let mut extraction = Extraction {
        document_type: classify(text),
        ..Default::default()
    };
    let mut fields = Vec::new();
    let lines: Vec<&str> = text.lines().collect();

    let mut push =
        |key: &str, original: Option<String>, confidence: Option<f64>, evidence: Option<String>| {
            if let Some(v) = original.as_ref().filter(|v| !v.trim().is_empty()) {
                fields.push(FieldValue {
                    field_key: key.to_string(),
                    original_value: Some(v.clone()),
                    current_value: Some(v.clone()),
                    confidence,
                    confidence_basis: if confidence.is_some() {
                        ConfidenceBasis::Heuristic
                    } else {
                        ConfidenceBasis::Unavailable
                    },
                    source_page: Some(1),
                    evidence,
                });
            }
        };

    let vendor = find_vendor(&lines);
    if let Some((name, evidence)) = vendor {
        extraction.vendor.name = Some(name.clone());
        push("vendor_name", Some(name), Some(0.55), Some(evidence));
    }

    if let Some((name, _)) = find_labeled_value(&lines, &["bill to", "buyer", "customer"]) {
        extraction.buyer.name = Some(name.clone());
        push("buyer_name", Some(name), Some(0.55), None);
    }

    let doc_number = find_labeled_value(
        &lines,
        &[
            "invoice number",
            "invoice #",
            "invoice no.",
            "invoice no",
            "receipt number",
            "receipt #",
            "credit note number",
            "credit note #",
            "document number",
            "document #",
            "purchase order number",
            "purchase order #",
            "po number",
            "po #",
            "invoice",
        ],
    )
    .map(|(v, _)| v)
    .filter(|v| v.len() <= 64)
    .or_else(|| {
        // Fallback: an identifier that starts with common document prefixes.
        let re = Regex::new(r"\b((?:INV|PO|RCT|CN)[-/]?[A-Z0-9][A-Z0-9-/]{2,30})\b").ok()?;
        re.captures(text).map(|c| c[1].to_string())
    });
    if let Some(number) = doc_number {
        extraction.document_number = Some(number.clone());
        push("document_number", Some(number), Some(0.8), None);
    }

    if let Some(date) = find_labeled_date(
        &lines,
        &[
            "invoice date",
            "receipt date",
            "document date",
            "issued",
            "date",
        ],
    ) {
        extraction.document_date = Some(date);
        push("document_date", Some(date.to_string()), Some(0.8), None);
    }
    if let Some(date) = find_labeled_date(&lines, &["due date", "payment due"]) {
        extraction.due_date = Some(date);
        push("due_date", Some(date.to_string()), Some(0.8), None);
    }

    let currency = currency_re()
        .captures(text)
        .map(|c| c[1].to_uppercase())
        .or_else(|| {
            if text.contains('€') {
                Some("EUR".into())
            } else if text.contains('£') {
                Some("GBP".into())
            } else if text.contains('₹') {
                Some("INR".into())
            } else {
                None
            }
        });
    if let Some(currency) = currency {
        extraction.currency = Some(currency.clone());
        push("currency", Some(currency), Some(0.9), None);
    }

    let subtotal = find_labeled_amount(&lines, &["subtotal", "sub-total", "net amount"]);
    if let Some(v) = subtotal {
        extraction.subtotal = Some(v);
        push("subtotal", Some(format!("{v:.2}")), Some(0.85), None);
    }
    let tax = find_labeled_amount(&lines, &["sales tax", "tax amount", "vat", "gst", "tax"]);
    if let Some(v) = tax {
        extraction.tax_amount = Some(v);
        push("tax_amount", Some(format!("{v:.2}")), Some(0.85), None);
    }
    let total = find_labeled_amount(
        &lines,
        &[
            "grand total",
            "amount due",
            "total due",
            "invoice total",
            "balance due",
            "total",
        ],
    );
    if let Some(v) = total {
        extraction.total_amount = Some(v);
        push("total_amount", Some(format!("{v:.2}")), Some(0.9), None);
    }

    if let Some((po, _)) = find_labeled_value(
        &lines,
        &["purchase order", "po number", "po #", "p.o. number"],
    ) {
        extraction.purchase_order_number = Some(po.clone());
        push("purchase_order_number", Some(po), Some(0.8), None);
    }
    if let Some((terms, _)) = find_labeled_value(&lines, &["payment terms", "terms"]) {
        if terms.len() <= 120 {
            extraction.payment_terms = Some(terms.clone());
            push("payment_terms", Some(terms), Some(0.6), None);
        }
    }

    for line in &lines {
        if let Some(caps) = line_item_re().captures(line) {
            let description = caps[1].trim().to_string();
            let quantity = parse_amount(&caps[2]);
            let unit_price = parse_amount(&caps[3]);
            let line_total = parse_amount(&caps[4]);
            if description.is_empty() || description.len() > 200 {
                continue;
            }
            extraction.line_items.push(LineItem {
                description,
                quantity,
                unit_price,
                tax_rate: None,
                line_total,
            });
        }
    }
    if !extraction.line_items.is_empty() {
        let json = serde_json::to_string(&extraction.line_items).unwrap_or_else(|_| "[]".into());
        push("line_items", Some(json), Some(0.7), None);
    }

    if !matches!(extraction.document_type, DocumentType::Unknown) {
        push(
            "document_type",
            Some(extraction.document_type.as_str().to_string()),
            Some(0.7),
            None,
        );
    }

    normalize_extraction(&mut extraction);
    (extraction, fields)
}

fn find_vendor(lines: &[&str]) -> Option<(String, String)> {
    const EXCLUDE: [&str; 12] = [
        "invoice",
        "receipt",
        "purchase order",
        "credit note",
        "tax invoice",
        "date",
        "total",
        "bill to",
        "ship to",
        "page",
        "original",
        "copy",
    ];
    for line in lines.iter().take(15) {
        let trimmed = line.trim().trim_matches(['-', '*', '=']);
        if trimmed.len() < 2 || trimmed.len() > 80 {
            continue;
        }
        if trimmed.chars().filter(|c| c.is_alphabetic()).count() < 2 {
            continue;
        }
        let lower = trimmed.to_lowercase();
        if EXCLUDE.iter().any(|kw| lower.starts_with(kw)) {
            continue;
        }
        if lower.contains('@') || lower.contains("http") {
            continue;
        }
        return Some((
            trimmed.to_string(),
            format!("First heading line: {trimmed}"),
        ));
    }
    None
}

fn find_labeled_value(lines: &[&str], labels: &[&str]) -> Option<(String, usize)> {
    for label in labels {
        let re = Regex::new(&format!(
            r"(?i)^\s*{}\s*(?:[:#]|no\.?)?\s*(.+?)\s*$",
            regex::escape(label)
        ))
        .ok()?;
        for (idx, line) in lines.iter().enumerate() {
            if let Some(caps) = re.captures(line) {
                let value = caps[1].trim();
                if !value.is_empty() && !value.starts_with(':') {
                    return Some((value.to_string(), idx));
                }
            }
        }
    }
    None
}

fn find_labeled_amount(lines: &[&str], labels: &[&str]) -> Option<Decimal> {
    for label in labels {
        let re = Regex::new(&format!(
            r"(?i)^\s*{}\s*[:#]?\s*(.+?)\s*$",
            regex::escape(label)
        ))
        .ok()?;
        let mut found = None;
        for line in lines {
            if let Some(caps) = re.captures(line) {
                if let Some(value) = parse_amount(&caps[1]) {
                    // Keep the last matching occurrence (totals are often repeated).
                    found = Some(value);
                }
            }
        }
        if found.is_some() {
            return found;
        }
    }
    None
}

fn find_labeled_date(lines: &[&str], labels: &[&str]) -> Option<NaiveDate> {
    for label in labels {
        let re = Regex::new(&format!(
            r"(?i)^\s*{}\s*[:#]?\s*(.+?)\s*$",
            regex::escape(label)
        ))
        .ok()?;
        for line in lines {
            if let Some(caps) = re.captures(line) {
                if let Some(date) = parse_date(&caps[1]) {
                    return Some(date);
                }
            }
        }
    }
    None
}

/// Normalizes presentation without changing the underlying numeric value.
pub fn normalize_extraction(extraction: &mut Extraction) -> Vec<String> {
    let mut warnings = Vec::new();
    if let Some(currency) = extraction.currency.take() {
        let trimmed = currency.trim();
        if trimmed.len() == 3 && trimmed.chars().all(|c| c.is_ascii_alphabetic()) {
            extraction.currency = Some(trimmed.to_uppercase());
        } else {
            warnings.push(format!("Currency '{trimmed}' is not a three-letter code"));
            extraction.currency = Some(trimmed.to_string());
        }
    }
    extraction.vendor.name = clean(extraction.vendor.name.take());
    extraction.vendor.address = clean(extraction.vendor.address.take());
    extraction.vendor.tax_id = clean(extraction.vendor.tax_id.take());
    extraction.buyer.name = clean(extraction.buyer.name.take());
    extraction.document_number = clean(extraction.document_number.take());
    extraction.purchase_order_number = clean(extraction.purchase_order_number.take());
    extraction.payment_terms = clean(extraction.payment_terms.take());
    extraction.notes = clean(extraction.notes.take());
    for item in &mut extraction.line_items {
        item.description = item.description.trim().to_string();
    }
    if let Some(n) = &extraction.document_number {
        if n.len() > 64 {
            warnings.push("Document number is unusually long".into());
        }
    }
    warnings
}

fn clean(value: Option<String>) -> Option<String> {
    value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Document fields for fields absent from the extraction. Keeping an explicit
/// row for every canonical field makes review and provenance consistent.
pub fn canonical_field_keys() -> [&'static str; 12] {
    [
        "document_type",
        "vendor_name",
        "buyer_name",
        "document_number",
        "document_date",
        "due_date",
        "currency",
        "subtotal",
        "tax_amount",
        "total_amount",
        "purchase_order_number",
        "payment_terms",
    ]
}

pub fn fields_from_extraction(extraction: &Extraction, fields: &mut Vec<FieldValue>) {
    for key in canonical_field_keys() {
        if fields.iter().any(|f| f.field_key == key) {
            continue;
        }
        let value = field_to_string(extraction, key);
        fields.push(FieldValue {
            field_key: key.to_string(),
            original_value: value.clone(),
            current_value: value,
            confidence: None,
            confidence_basis: ConfidenceBasis::Unavailable,
            source_page: None,
            evidence: None,
        });
    }
}

pub fn field_to_string(extraction: &Extraction, key: &str) -> Option<String> {
    match key {
        "document_type" => Some(extraction.document_type.as_str().to_string()),
        "vendor_name" => extraction.vendor.name.clone(),
        "buyer_name" => extraction.buyer.name.clone(),
        "document_number" => extraction.document_number.clone(),
        "document_date" => extraction.document_date.map(|d| d.to_string()),
        "due_date" => extraction.due_date.map(|d| d.to_string()),
        "currency" => extraction.currency.clone(),
        "subtotal" => extraction.subtotal.map(|v| format!("{v:.2}")),
        "tax_amount" => extraction.tax_amount.map(|v| format!("{v:.2}")),
        "total_amount" => extraction.total_amount.map(|v| format!("{v:.2}")),
        "purchase_order_number" => extraction.purchase_order_number.clone(),
        "payment_terms" => extraction.payment_terms.clone(),
        "line_items" => serde_json::to_string(&extraction.line_items).ok(),
        _ => None,
    }
}

/// Applies a human correction to the canonical extraction while preserving the
/// original provider value in `document_fields`. Returns a validation error for
/// malformed numbers/dates rather than silently discarding the correction.
pub fn apply_correction(
    extraction: &mut Extraction,
    key: &str,
    raw: Option<&str>,
) -> Result<(), String> {
    let value = raw.map(str::trim).filter(|v| !v.is_empty());
    match key {
        "vendor_name" => extraction.vendor.name = value.map(str::to_string),
        "buyer_name" => extraction.buyer.name = value.map(str::to_string),
        "document_number" => extraction.document_number = value.map(str::to_string),
        "purchase_order_number" => extraction.purchase_order_number = value.map(str::to_string),
        "payment_terms" => extraction.payment_terms = value.map(str::to_string),
        "currency" => {
            extraction.currency = match value {
                Some(v) => {
                    if v.len() != 3 || !v.chars().all(|c| c.is_ascii_alphabetic()) {
                        return Err("Currency must be a three-letter ISO code".into());
                    }
                    Some(v.to_uppercase())
                }
                None => None,
            }
        }
        "document_date" => {
            extraction.document_date = match value {
                Some(v) => Some(parse_date(v).ok_or_else(|| "Invalid date".to_string())?),
                None => None,
            }
        }
        "due_date" => {
            extraction.due_date = match value {
                Some(v) => Some(parse_date(v).ok_or_else(|| "Invalid date".to_string())?),
                None => None,
            }
        }
        "subtotal" => {
            extraction.subtotal = match value {
                Some(v) => Some(parse_amount(v).ok_or_else(|| "Invalid amount".to_string())?),
                None => None,
            }
        }
        "tax_amount" => {
            extraction.tax_amount = match value {
                Some(v) => Some(parse_amount(v).ok_or_else(|| "Invalid amount".to_string())?),
                None => None,
            }
        }
        "total_amount" => {
            extraction.total_amount = match value {
                Some(v) => Some(parse_amount(v).ok_or_else(|| "Invalid amount".to_string())?),
                None => None,
            }
        }
        "document_type" => {
            extraction.document_type = match value {
                Some(v) => {
                    DocumentType::parse(v).map_err(|_| "Unknown document type".to_string())?
                }
                None => DocumentType::Unknown,
            }
        }
        other => return Err(format!("Field '{other}' cannot be edited directly")),
    }
    Ok(())
}

pub fn party_display(party: &Party) -> Option<String> {
    party.name.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amount_parsing_formats() {
        assert_eq!(parse_amount("$1,234.56").unwrap().to_string(), "1234.56");
        assert_eq!(parse_amount("1.234,56 €").unwrap().to_string(), "1234.56");
        assert_eq!(parse_amount("(45.00)").unwrap().to_string(), "-45.00");
        assert_eq!(parse_amount("12.5").unwrap().to_string(), "12.5");
        assert_eq!(parse_amount("-7.25").unwrap().to_string(), "-7.25");
        assert!(parse_amount("INV-100").is_none());
        assert!(parse_amount("").is_none());
        assert!(parse_amount("1.2.3.4").is_none());
    }

    #[test]
    fn date_parsing_rejects_ambiguity() {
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
        assert!(parse_date("09/01/2026").is_none());
    }

    #[test]
    fn classification() {
        assert_eq!(classify("TAX INVOICE\nTotal"), DocumentType::SalesInvoice);
        assert_eq!(classify("PURCHASE ORDER 123"), DocumentType::PurchaseOrder);
        assert_eq!(classify("Credit Note CN-4"), DocumentType::CreditNote);
        assert_eq!(classify("Coffee receipt"), DocumentType::Receipt);
        assert_eq!(classify("Statement"), DocumentType::Unknown);
    }

    #[test]
    fn deterministic_extraction_does_not_invent_missing_fields() {
        let (extraction, fields) = deterministic_extract(
            "Northwind Supply\nInvoice #: INV-1001\nDate: 2026-09-01\nTotal: 108.00 USD",
        );
        assert_eq!(extraction.vendor.name.as_deref(), Some("Northwind Supply"));
        assert_eq!(extraction.document_number.as_deref(), Some("INV-1001"));
        assert_eq!(extraction.total_amount.unwrap().to_string(), "108.00");
        assert_eq!(extraction.currency.as_deref(), Some("USD"));
        assert!(extraction.due_date.is_none());
        assert!(!fields.iter().any(|f| f.field_key == "due_date"));
    }

    #[test]
    fn correction_validates_dates_and_amounts() {
        let mut extraction = Extraction::default();
        assert!(apply_correction(&mut extraction, "due_date", Some("not a date")).is_err());
        assert!(apply_correction(&mut extraction, "total_amount", Some("abc")).is_err());
        apply_correction(&mut extraction, "total_amount", Some("1,200.50")).unwrap();
        assert_eq!(extraction.total_amount.unwrap().to_string(), "1200.50");
    }

    #[test]
    fn all_canonical_fields_are_materialized() {
        let (extraction, mut fields) = deterministic_extract("Invoice #: A-1\nTotal: 5.00");
        fields_from_extraction(&extraction, &mut fields);
        for key in canonical_field_keys() {
            assert!(fields.iter().any(|f| f.field_key == key), "missing {key}");
        }
    }
}
