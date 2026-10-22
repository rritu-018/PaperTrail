use serde::{Deserialize, Serialize};

/// One row of a CSV export. Values are already human-readable, but escaping and
/// formula-injection protection happen here so every export is consistent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportRow {
    pub filename: String,
    pub document_type: String,
    pub vendor_name: String,
    pub document_number: String,
    pub document_date: String,
    pub due_date: String,
    pub currency: String,
    pub subtotal: String,
    pub tax_amount: String,
    pub total_amount: String,
    pub purchase_order_number: String,
    pub processing_status: String,
    pub review_status: String,
    pub validation_status: String,
    pub uploaded_at: String,
    pub approved_at: String,
}

pub const HEADERS: [&str; 16] = [
    "original_filename",
    "document_type",
    "vendor_name",
    "document_number",
    "document_date",
    "due_date",
    "currency",
    "subtotal",
    "tax_amount",
    "total_amount",
    "purchase_order_number",
    "processing_status",
    "review_status",
    "validation_status",
    "uploaded_at",
    "approved_at",
];

impl ExportRow {
    pub fn values(&self) -> [&str; 16] {
        [
            &self.filename,
            &self.document_type,
            &self.vendor_name,
            &self.document_number,
            &self.document_date,
            &self.due_date,
            &self.currency,
            &self.subtotal,
            &self.tax_amount,
            &self.total_amount,
            &self.purchase_order_number,
            &self.processing_status,
            &self.review_status,
            &self.validation_status,
            &self.uploaded_at,
            &self.approved_at,
        ]
    }
}

pub fn render_csv(rows: &[ExportRow]) -> String {
    // UTF-8 BOM helps spreadsheet applications detect the encoding.
    let mut out = String::from("\u{feff}");
    out.push_str(&csv_line(&HEADERS));
    for row in rows {
        out.push_str(&csv_line(&row.values()));
    }
    out
}

fn csv_line<S: AsRef<str>>(fields: &[S]) -> String {
    let mut line = String::new();
    for (idx, field) in fields.iter().enumerate() {
        if idx > 0 {
            line.push(',');
        }
        line.push_str(&escape_cell(field.as_ref()));
    }
    line.push_str("\r\n");
    line
}

/// Escapes RFC 4180 special characters and neutralizes spreadsheet formula
/// injection. Plain negative numbers are preserved because they are data.
pub fn escape_cell(value: &str) -> String {
    let mut safe = value.to_string();
    if is_formula_risk(&safe) {
        safe.insert(0, '\'');
    }
    if safe.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

fn is_formula_risk(value: &str) -> bool {
    match value.chars().next() {
        Some('=') | Some('+') | Some('@') | Some('\t') | Some('\r') => true,
        Some('-') => {
            let rest = &value[1..];
            !(rest.starts_with(|c: char| c.is_ascii_digit())
                && rest
                    .chars()
                    .all(|c| c.is_ascii_digit() || c == '.' || c == ','))
        }

        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row_with(filename: &str) -> ExportRow {
        ExportRow {
            filename: filename.into(),
            document_type: "supplier_invoice".into(),
            vendor_name: "Acme, Inc.".into(),
            document_number: "INV-1".into(),
            document_date: "2026-09-01".into(),
            due_date: String::new(),
            currency: "USD".into(),
            subtotal: "100.00".into(),
            tax_amount: "8.00".into(),
            total_amount: "108.00".into(),
            purchase_order_number: String::new(),
            processing_status: "completed".into(),
            review_status: "approved".into(),
            validation_status: "valid".into(),
            uploaded_at: "2026-09-02T10:00:00Z".into(),
            approved_at: String::new(),
        }
    }

    #[test]
    fn quotes_commas_and_newlines() {
        let csv = render_csv(&[row_with("a,\"b\"\n.pdf")]);
        assert!(csv.contains("\"a,\"\"b\"\"\n.pdf\""));
        assert!(csv.contains("\"Acme, Inc.\""));
    }

    #[test]
    fn blocks_formula_injection() {
        assert_eq!(escape_cell("=cmd|' /C calc'!A0"), "'=cmd|' /C calc'!A0");
        assert_eq!(escape_cell("+1+1"), "'+1+1");
        assert_eq!(escape_cell("@SUM(A1)"), "'@SUM(A1)");
        assert_eq!(escape_cell("-2+3"), "'-2+3");
    }

    #[test]
    fn preserves_negative_numbers() {
        assert_eq!(escape_cell("-108.50"), "-108.50");
        assert_eq!(escape_cell("-1,000.00"), "\"-1,000.00\"");
    }

    #[test]
    fn header_present_once() {
        let csv = render_csv(&[row_with("a.pdf"), row_with("b.pdf")]);
        assert_eq!(csv.matches("original_filename").count(), 1);
        assert_eq!(csv.matches("a.pdf").count(), 1);
    }
}
