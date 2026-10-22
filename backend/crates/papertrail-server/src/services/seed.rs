use std::collections::HashMap;

use anyhow::{Context, Result};
use chrono::{Duration, Utc};
use papertrail_core::models::{
    ConfidenceBasis, DocumentType, Extraction, FieldValue, LineItem, Party, Severity,
    ValidationSettings,
};
use papertrail_core::validation::{confidence_review_issues, validate, ValidationContext};
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::services::audit;
use crate::services::documents::{self, DocumentFilters};
use crate::state::AppState;
use crate::storage::object_key;

/// Demo fixtures are fictional and deterministic. They are labelled as such in
/// the UI and in every extraction run; they are never presented as real AI output.
pub async fn seed_demo(state: &AppState, user_id: Uuid, workspace_id: Uuid) -> Result<Vec<Uuid>> {
    let settings = documents::settings(&state.pool, workspace_id)
        .await
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let validation_settings = settings.validation_settings();
    let today = Utc::now().date_naive();

    let mut fixtures = vec![
        fixture_invoice(today),
        fixture_receipt(today),
        fixture_mismatch(today),
        fixture_duplicate(today),
        fixture_purchase_order(today),
        fixture_failed(today),
        fixture_credit_note(today),
    ];

    let mut ids = Vec::new();
    for fixture in &mut fixtures {
        let id =
            insert_fixture(state, &validation_settings, user_id, workspace_id, fixture).await?;
        ids.push(id);
    }

    // Deterministic duplicate pair between fixture 0 and fixture 3.
    let (left, right) = papertrail_core::duplicates::canonical_pair(ids[0], ids[3]);
    let score = papertrail_core::duplicates::find_duplicates(
        &papertrail_core::models::DuplicateFingerprint {
            document_id: ids[0],
            sha256: fixtures[3].sha256.clone(),
            vendor_name: fixtures[3].extraction.vendor.name.clone(),
            document_number: fixtures[3].extraction.document_number.clone(),
            document_date: fixtures[3].extraction.document_date,
            currency: fixtures[3].extraction.currency.clone(),
            total_amount: fixtures[3].extraction.total_amount,
        },
        &[papertrail_core::models::DuplicateFingerprint {
            document_id: ids[0],
            sha256: fixtures[0].sha256.clone(),
            vendor_name: fixtures[0].extraction.vendor.name.clone(),
            document_number: fixtures[0].extraction.document_number.clone(),
            document_date: fixtures[0].extraction.document_date,
            currency: fixtures[0].extraction.currency.clone(),
            total_amount: fixtures[0].extraction.total_amount,
        }],
        50,
    )
    .into_iter()
    .next();

    let (score, reasons) = score
        .map(|m| (m.score, m.reasons))
        .unwrap_or_else(|| (75, vec!["Same vendor and document number".to_string()]));

    sqlx::query(
        "INSERT INTO duplicate_candidates
         (id, workspace_id, document_id, candidate_document_id, match_score, match_reasons)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(Uuid::new_v4())
    .bind(workspace_id)
    .bind(left)
    .bind(right)
    .bind(score)
    .bind(json!(reasons))
    .execute(&state.pool)
    .await?;

    sqlx::query(
        "UPDATE documents SET processing_status = 'review_required'
         WHERE id = $1 AND processing_status = 'completed'",
    )
    .bind(ids[3])
    .execute(&state.pool)
    .await?;

    audit::record(
        &state.pool,
        workspace_id,
        Some(user_id),
        "duplicate",
        Some(left),
        "duplicate.detected",
        json!({"score": score, "reason_count": reasons.len()}),
    )
    .await?;

    seed_export(state, user_id, workspace_id).await?;
    Ok(ids)
}

struct Fixture {
    filename: &'static str,
    extraction: Extraction,
    processing_status: &'static str,
    review_status: &'static str,
    rejection_reason: Option<&'static str>,
    approved: bool,
    processing_error: Option<&'static str>,
    confidence: HashMap<&'static str, f64>,
    days_ago: i64,
    pdf_lines: Vec<String>,
    sha256: String,
    failed: bool,
}

fn fixture_invoice(today: chrono::NaiveDate) -> Fixture {
    let date = today - Duration::days(26);
    let extraction = Extraction {
        document_type: DocumentType::SupplierInvoice,
        vendor: Party {
            name: Some("Northwind Supply Co.".into()),
            ..Default::default()
        },
        buyer: Party {
            name: Some("Harbor & Pine Studio".into()),
            ..Default::default()
        },
        document_number: Some("INV-2026-0142".into()),
        document_date: Some(date),
        due_date: Some(date + Duration::days(30)),
        currency: Some("USD".into()),
        subtotal: Some(dec("2450.00")),
        tax_amount: Some(dec("196.00")),
        total_amount: Some(dec("2646.00")),
        purchase_order_number: Some("PO-8821".into()),
        payment_terms: Some("Net 30".into()),
        line_items: vec![
            line("Recycled copy paper, case", "40", "32.50", "1300.00"),
            line("Archival storage boxes", "25", "46.00", "1150.00"),
        ],
        notes: None,
    };
    Fixture {
        filename: "northwind-invoice-0142.pdf",
        pdf_lines: pdf_invoice_lines(&extraction),
        extraction,
        processing_status: "completed",
        review_status: "approved",
        rejection_reason: None,
        approved: true,
        processing_error: None,
        confidence: high_confidence(),
        days_ago: 26,
        sha256: "3f98c1a8d3f2e1d0a7b6c5d4e3f2a1b0c9d8e7f6a5b4c3d2e1f0a9b8c7d6e5f4".into(),
        failed: false,
    }
}

fn fixture_receipt(today: chrono::NaiveDate) -> Fixture {
    let date = today - Duration::days(3);
    let extraction = Extraction {
        document_type: DocumentType::Receipt,
        vendor: Party {
            name: Some("Cascade Office Goods".into()),
            ..Default::default()
        },
        document_number: Some("RCPT-8891".into()),
        document_date: Some(date),
        currency: Some("USD".into()),
        total_amount: Some(dec("87.42")),
        line_items: vec![
            line("Desk organizer", "2", "21.50", "43.00"),
            line("Shipping", "1", "9.42", "9.42"),
        ],
        notes: None,
        ..Default::default()
    };
    let mut confidence = high_confidence();
    confidence.insert("vendor_name", 0.42);
    confidence.insert("total_amount", 0.58);
    Fixture {
        filename: "cascade-receipt-8891.pdf",
        pdf_lines: pdf_receipt_lines(&extraction),
        extraction,
        processing_status: "review_required",
        review_status: "not_reviewed",
        rejection_reason: None,
        approved: false,
        processing_error: None,
        confidence,
        days_ago: 3,
        sha256: "aa11bb22cc33dd44ee55ff6600112233445566778899aabbccddeeff00112233".into(),
        failed: false,
    }
}

fn fixture_mismatch(today: chrono::NaiveDate) -> Fixture {
    let date = today - Duration::days(12);
    let extraction = Extraction {
        document_type: DocumentType::SupplierInvoice,
        vendor: Party {
            name: Some("Meridian Freight Ltd.".into()),
            ..Default::default()
        },
        buyer: Party {
            name: Some("Harbor & Pine Studio".into()),
            ..Default::default()
        },
        document_number: Some("INV-77120".into()),
        document_date: Some(date),
        due_date: Some(date + Duration::days(14)),
        currency: Some("USD".into()),
        subtotal: Some(dec("1200.00")),
        tax_amount: Some(dec("96.00")),
        total_amount: Some(dec("1350.00")),
        payment_terms: Some("Net 14".into()),
        line_items: vec![line("LTL freight, 3 pallets", "1", "1200.00", "1200.00")],
        notes: None,
        ..Default::default()
    };
    let mut confidence = high_confidence();
    confidence.insert("total_amount", 0.72);
    Fixture {
        filename: "meridian-invoice-77120.pdf",
        pdf_lines: pdf_invoice_lines(&extraction),
        extraction,
        processing_status: "review_required",
        review_status: "in_review",
        rejection_reason: None,
        approved: false,
        processing_error: None,
        confidence,
        days_ago: 12,
        sha256: "77aa66bb55cc44dd33ee22ff110099887766554433221100ffeeddccbbaa998877".into(),
        failed: false,
    }
}

fn fixture_duplicate(today: chrono::NaiveDate) -> Fixture {
    let mut fixture = fixture_invoice(today);
    fixture.filename = "northwind-invoice-0142-copy.pdf";
    fixture.days_ago = 8;
    fixture.processing_status = "review_required";
    fixture.review_status = "not_reviewed";
    fixture.approved = false;
    fixture.sha256 = "deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef".into();
    fixture
}

fn fixture_purchase_order(today: chrono::NaiveDate) -> Fixture {
    let date = today - Duration::days(20);
    let extraction = Extraction {
        document_type: DocumentType::PurchaseOrder,
        vendor: Party {
            name: Some("Apex Printworks".into()),
            ..Default::default()
        },
        buyer: Party {
            name: Some("Harbor & Pine Studio".into()),
            ..Default::default()
        },
        document_number: Some("PO-4451".into()),
        document_date: Some(date),
        due_date: Some(date + Duration::days(21)),
        currency: Some("USD".into()),
        subtotal: Some(dec("780.00")),
        tax_amount: Some(dec("62.40")),
        total_amount: Some(dec("842.40")),
        purchase_order_number: Some("PO-4451".into()),
        payment_terms: Some("Net 21".into()),
        line_items: vec![line("Brochure print run, 2,000", "1", "780.00", "780.00")],
        notes: None,
    };
    Fixture {
        filename: "apex-purchase-order-4451.pdf",
        pdf_lines: pdf_invoice_lines(&extraction),
        extraction,
        processing_status: "completed",
        review_status: "approved",
        rejection_reason: None,
        approved: true,
        processing_error: None,
        confidence: high_confidence(),
        days_ago: 20,
        sha256: "ab12cd34ef56ab78cd90ef12ab34cd56ef78ab90cd12ef34ab56cd78ef90ab12".into(),
        failed: false,
    }
}

fn fixture_failed(_today: chrono::NaiveDate) -> Fixture {
    Fixture {
        filename: "vela-receipt-scan.pdf",
        pdf_lines: vec!["Vela Coffee".into(), "Receipt".into(), "(scan too degraded for OCR)".into()],
        extraction: Extraction::default(),
        processing_status: "failed",
        review_status: "not_reviewed",
        rejection_reason: None,
        approved: false,
        processing_error: Some(
            "OCR produced no text. The scan may be blank, rotated, or below the supported resolution.",
        ),
        confidence: HashMap::new(),
        days_ago: 1,
        sha256: "ffeeddccbbaa99887766554433221100ffeeddccbbaa99887766554433221100".into(),
        failed: true,
    }
}

fn fixture_credit_note(today: chrono::NaiveDate) -> Fixture {
    let date = today - Duration::days(6);
    let extraction = Extraction {
        document_type: DocumentType::CreditNote,
        vendor: Party {
            name: Some("Brightline Software".into()),
            ..Default::default()
        },
        buyer: Party {
            name: Some("Harbor & Pine Studio".into()),
            ..Default::default()
        },
        document_number: Some("CN-118".into()),
        document_date: Some(date),
        currency: Some("USD".into()),
        subtotal: Some(dec("180.00")),
        tax_amount: Some(dec("14.40")),
        total_amount: Some(dec("194.40")),
        line_items: vec![line("Seat reduction credit", "1", "180.00", "180.00")],
        notes: None,
        ..Default::default()
    };
    Fixture {
        filename: "brightline-credit-note-118.pdf",
        pdf_lines: pdf_invoice_lines(&extraction),
        extraction,
        processing_status: "completed",
        review_status: "rejected",
        rejection_reason: Some("Demo fixture: already credited on the original invoice."),
        approved: false,
        processing_error: None,
        confidence: high_confidence(),
        days_ago: 6,
        sha256: "c0ffee00c0ffee00c0ffee00c0ffee00c0ffee00c0ffee00c0ffee00c0ffee00".into(),
        failed: false,
    }
}

async fn insert_fixture(
    state: &AppState,
    validation_settings: &ValidationSettings,
    user_id: Uuid,
    workspace_id: Uuid,
    fixture: &Fixture,
) -> Result<Uuid> {
    let id = Uuid::new_v4();
    let created_at = Utc::now() - Duration::days(fixture.days_ago);
    let pdf = make_pdf(&fixture.pdf_lines);
    // Ensure the stored bytes really match the recorded checksum for demo docs.
    let sha = crate::storage::sha256_hex(&pdf);
    let key = object_key(id, "application/pdf");
    state.storage.put(&key, "application/pdf", &pdf).await?;

    let extraction = &fixture.extraction;
    let mut fields: Vec<FieldValue> = Vec::new();
    if !fixture.failed {
        papertrail_core::extraction::fields_from_extraction(extraction, &mut fields);
        for field in &mut fields {
            if let Some(score) = fixture.confidence.get(field.field_key.as_str()) {
                field.confidence = Some(*score);
                field.confidence_basis = ConfidenceBasis::Heuristic;
            } else if field.current_value.is_some() {
                field.confidence = Some(0.6);
                field.confidence_basis = ConfidenceBasis::Heuristic;
            }
        }
    }

    let mut report = if fixture.failed {
        papertrail_core::validation::ValidationReport::default()
    } else {
        validate(
            extraction,
            &ValidationContext {
                settings: validation_settings,
                today: Utc::now().date_naive(),
            },
        )
    };
    if !fixture.failed {
        report
            .issues
            .extend(confidence_review_issues(&fields, validation_settings));
    }
    let validation_status = if fixture.failed {
        "not_validated"
    } else if report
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

    let extracted_json = if fixture.failed {
        None
    } else {
        Some(serde_json::to_value(extraction)?)
    };

    sqlx::query(
        "INSERT INTO documents
         (id, workspace_id, uploaded_by, original_filename, storage_path, mime_type, file_size_bytes,
          sha256, document_type, vendor_name, document_number, document_date, due_date, currency,
          subtotal, tax_amount, total_amount, purchase_order_number, payment_terms,
          processing_status, review_status, validation_status, extracted_data, provider,
          provider_model, processing_error, approved_by, approved_at, rejection_reason,
          created_at, updated_at, processed_at)
         VALUES ($1,$2,$3,$4,$5,'application/pdf',$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,
                 $19,$20,$21,$22,$23,$24,$25,$26,$27,$28,$29,$30,$31)",
    )
    .bind(id)
    .bind(workspace_id)
    .bind(user_id)
    .bind(fixture.filename)
    .bind(&key)
    .bind(pdf.len() as i64)
    .bind(&sha)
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
    .bind(fixture.processing_status)
    .bind(fixture.review_status)
    .bind(validation_status)
    .bind(&extracted_json)
    .bind(if fixture.failed { None } else { Some("deterministic-demo-fixture") })
    .bind(if fixture.failed { None } else { Some("rules-v1") })
    .bind(fixture.processing_error)
    .bind(if fixture.approved { Some(user_id) } else { None })
    .bind(if fixture.approved { Some(created_at + Duration::days(2)) } else { None })
    .bind(fixture.rejection_reason)
    .bind(created_at)
    .bind(created_at)
    .bind(if fixture.failed { None } else { Some(created_at + Duration::minutes(2)) })
    .execute(&state.pool)
    .await?;

    if !fixture.failed {
        for (idx, item) in extraction.line_items.iter().enumerate() {
            sqlx::query(
                "INSERT INTO document_line_items
                 (id, document_id, position, description, quantity, unit_price, tax_rate, line_total)
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
            )
            .bind(Uuid::new_v4())
            .bind(id)
            .bind(idx as i32)
            .bind(&item.description)
            .bind(item.quantity)
            .bind(item.unit_price)
            .bind(item.tax_rate)
            .bind(item.line_total)
            .execute(&state.pool)
            .await?;
        }

        let failing = report.failing_fields();
        for field in &fields {
            let issues = failing.get(&field.field_key);
            let status = match issues.map(|v| v.as_slice()) {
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
            };
            let messages = issues
                .map(|list| {
                    json!(list
                        .iter()
                        .map(|i| json!({"rule_id": i.rule_id, "severity": i.severity.as_str(), "message": i.message}))
                        .collect::<Vec<_>>())
                })
                .unwrap_or_else(|| json!([]));
            sqlx::query(
                "INSERT INTO document_fields
                 (id, document_id, field_key, original_value, current_value, confidence,
                  confidence_basis, source_page, evidence, validation_status, validation_messages)
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
            )
            .bind(Uuid::new_v4())
            .bind(id)
            .bind(&field.field_key)
            .bind(&field.original_value)
            .bind(&field.current_value)
            .bind(field.confidence)
            .bind(field.confidence_basis.as_str())
            .bind(field.source_page.or(Some(1)))
            .bind(&field.evidence)
            .bind(status)
            .bind(messages)
            .execute(&state.pool)
            .await?;
        }

        for issue in report.issues.iter().filter(|i| i.status == "failed") {
            sqlx::query(
                "INSERT INTO validation_results
                 (id, document_id, rule_id, field_key, severity, status, message,
                  expected_value, actual_value, suggestion, rule_version, created_at)
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)",
            )
            .bind(Uuid::new_v4())
            .bind(id)
            .bind(&issue.rule_id)
            .bind(&issue.field_key)
            .bind(issue.severity.as_str())
            .bind(&issue.status)
            .bind(&issue.message)
            .bind(&issue.expected_value)
            .bind(&issue.actual_value)
            .bind(&issue.suggestion)
            .bind(&issue.rule_version)
            .bind(created_at + Duration::minutes(2))
            .execute(&state.pool)
            .await?;
        }
    }

    sqlx::query(
        "INSERT INTO extraction_runs
         (id, document_id, provider, model_name, status, attempt_number, started_at, completed_at,
          processing_duration_ms, safe_error_message, created_at)
         VALUES ($1,$2,$3,$4,$5,1,$6,$7,$8,$9,$6)",
    )
    .bind(Uuid::new_v4())
    .bind(id)
    .bind("deterministic-demo-fixture")
    .bind("rules-v1")
    .bind(if fixture.failed {
        "failed"
    } else {
        "succeeded"
    })
    .bind(created_at + Duration::minutes(1))
    .bind(if fixture.failed {
        None
    } else {
        Some(created_at + Duration::minutes(2))
    })
    .bind(if fixture.failed { None } else { Some(4200i64) })
    .bind(fixture.processing_error)
    .execute(&state.pool)
    .await?;

    sqlx::query(
        "INSERT INTO processing_jobs
         (id, workspace_id, document_id, job_type, status, attempt_count, max_attempts,
          created_at, completed_at, last_error)
         VALUES ($1,$2,$3,'process_document',$4,1,3,$5,$6,$7)",
    )
    .bind(Uuid::new_v4())
    .bind(workspace_id)
    .bind(id)
    .bind(if fixture.failed {
        "failed"
    } else {
        "succeeded"
    })
    .bind(created_at + Duration::minutes(1))
    .bind(if fixture.failed {
        None
    } else {
        Some(created_at + Duration::minutes(2))
    })
    .bind(fixture.processing_error)
    .execute(&state.pool)
    .await?;

    audit::record(
        &state.pool,
        workspace_id,
        Some(user_id),
        "document",
        Some(id),
        "document.uploaded",
        json!({"filename": fixture.filename, "demo_fixture": true}),
    )
    .await?;
    let completion_action = if fixture.failed {
        "processing.failed"
    } else {
        "processing.completed"
    };
    sqlx::query(
        "INSERT INTO audit_events
         (id, workspace_id, actor_id, entity_type, entity_id, action, metadata, created_at)
         VALUES ($1,$2,$3,'document',$4,$5,$6,$7)",
    )
    .bind(Uuid::new_v4())
    .bind(workspace_id)
    .bind(user_id)
    .bind(id)
    .bind(completion_action)
    .bind(json!({
        "provider": "deterministic-demo-fixture",
        "issue_count": report.failed().len(),
        "demo_fixture": true,
    }))
    .bind(created_at + Duration::minutes(2))
    .execute(&state.pool)
    .await?;

    if fixture.approved {
        sqlx::query(
            "INSERT INTO audit_events
             (id, workspace_id, actor_id, entity_type, entity_id, action, metadata, created_at)
             VALUES ($1,$2,$3,'document',$4,'review.approved',$5,$6)",
        )
        .bind(Uuid::new_v4())
        .bind(workspace_id)
        .bind(user_id)
        .bind(id)
        .bind(json!({"demo_fixture": true}))
        .bind(created_at + Duration::days(2))
        .execute(&state.pool)
        .await?;
    }
    if let Some(reason) = fixture.rejection_reason {
        sqlx::query(
            "INSERT INTO audit_events
             (id, workspace_id, actor_id, entity_type, entity_id, action, metadata, created_at)
             VALUES ($1,$2,$3,'document',$4,'review.rejected',$5,$6)",
        )
        .bind(Uuid::new_v4())
        .bind(workspace_id)
        .bind(user_id)
        .bind(id)
        .bind(json!({"reason": reason, "demo_fixture": true}))
        .bind(created_at + Duration::days(1))
        .execute(&state.pool)
        .await?;
    }

    Ok(id)
}

async fn seed_export(state: &AppState, user_id: Uuid, workspace_id: Uuid) -> Result<()> {
    let export_id = Uuid::new_v4();
    let filters = DocumentFilters {
        approved_only: true,
        page: 1,
        page_size: 100,
        ..Default::default()
    };
    let rows = documents::export_rows(&state.pool, workspace_id, &filters)
        .await
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let csv = papertrail_core::csv::render_csv(&rows);
    let key = format!("export-{}.csv", export_id.simple());
    state.storage.put(&key, "text/csv", csv.as_bytes()).await?;
    let created = Utc::now() - Duration::hours(2);
    sqlx::query(
        "INSERT INTO exports
         (id, workspace_id, requested_by, format, filter_metadata, status, row_count, storage_path,
          created_at, completed_at)
         VALUES ($1,$2,$3,'csv',$4,'completed',$5,$6,$7,$8)",
    )
    .bind(export_id)
    .bind(workspace_id)
    .bind(user_id)
    .bind(json!({"approved_only": true, "demo_fixture": true}))
    .bind(rows.len() as i32)
    .bind(&key)
    .bind(created)
    .bind(created + Duration::seconds(2))
    .execute(&state.pool)
    .await?;
    sqlx::query(
        "INSERT INTO processing_jobs
         (id, workspace_id, export_id, job_type, status, attempt_count, max_attempts, created_at, completed_at)
         VALUES ($1,$2,$3,'generate_export','succeeded',1,3,$4,$5)",
    )
    .bind(Uuid::new_v4())
    .bind(workspace_id)
    .bind(export_id)
    .bind(created)
    .bind(created + Duration::seconds(2))
    .execute(&state.pool)
    .await?;
    sqlx::query(
        "INSERT INTO audit_events
         (id, workspace_id, actor_id, entity_type, entity_id, action, metadata, created_at)
         VALUES ($1,$2,$3,'export',$4,'export.completed',$5,$6)",
    )
    .bind(Uuid::new_v4())
    .bind(workspace_id)
    .bind(user_id)
    .bind(export_id)
    .bind(json!({"row_count": rows.len(), "demo_fixture": true}))
    .bind(created + Duration::seconds(2))
    .execute(&state.pool)
    .await?;
    Ok(())
}

fn high_confidence() -> HashMap<&'static str, f64> {
    HashMap::from([
        ("vendor_name", 0.96),
        ("document_number", 0.94),
        ("document_date", 0.91),
        ("due_date", 0.88),
        ("currency", 0.97),
        ("subtotal", 0.95),
        ("tax_amount", 0.93),
        ("total_amount", 0.95),
        ("purchase_order_number", 0.83),
        ("payment_terms", 0.8),
        ("line_items", 0.86),
    ])
}

fn line(description: &str, qty: &str, unit: &str, total: &str) -> LineItem {
    LineItem {
        description: description.into(),
        quantity: Some(dec(qty)),
        unit_price: Some(dec(unit)),
        tax_rate: None,
        line_total: Some(dec(total)),
    }
}

fn dec(value: &str) -> Decimal {
    use std::str::FromStr;
    Decimal::from_str(value).expect("static decimal fixture")
}

fn pdf_invoice_lines(e: &Extraction) -> Vec<String> {
    let mut lines = vec![
        e.vendor.name.clone().unwrap_or_else(|| "Vendor".into()),
        e.document_type.label().to_uppercase(),
        String::new(),
        format!(
            "Document number: {}",
            e.document_number.clone().unwrap_or_default()
        ),
        format!(
            "Document date: {}",
            e.document_date.map(|d| d.to_string()).unwrap_or_default()
        ),
        format!(
            "Due date: {}",
            e.due_date.map(|d| d.to_string()).unwrap_or_default()
        ),
        format!("Currency: {}", e.currency.clone().unwrap_or_default()),
    ];
    if let Some(po) = &e.purchase_order_number {
        lines.push(format!("Purchase order: {po}"));
    }
    lines.push(String::new());
    lines.push("Description | Qty | Unit price | Line total".into());
    for item in &e.line_items {
        lines.push(format!(
            "- {} | {} | {} | {}",
            item.description,
            item.quantity.map(|v| v.to_string()).unwrap_or_default(),
            item.unit_price
                .map(|v| format!("{v:.2}"))
                .unwrap_or_default(),
            item.line_total
                .map(|v| format!("{v:.2}"))
                .unwrap_or_default()
        ));
    }
    lines.push(String::new());
    if let Some(v) = e.subtotal {
        lines.push(format!("Subtotal: {v:.2}"));
    }
    if let Some(v) = e.tax_amount {
        lines.push(format!("Tax: {v:.2}"));
    }
    if let Some(v) = e.total_amount {
        lines.push(format!("Total: {v:.2}"));
    }
    if let Some(terms) = &e.payment_terms {
        lines.push(format!("Payment terms: {terms}"));
    }
    lines
}

fn pdf_receipt_lines(e: &Extraction) -> Vec<String> {
    let mut lines = vec![
        e.vendor.name.clone().unwrap_or_else(|| "Vendor".into()),
        "RECEIPT".into(),
        String::new(),
        format!(
            "Receipt number: {}",
            e.document_number.clone().unwrap_or_default()
        ),
        format!(
            "Date: {}",
            e.document_date.map(|d| d.to_string()).unwrap_or_default()
        ),
        format!("Currency: {}", e.currency.clone().unwrap_or_default()),
        String::new(),
    ];
    for item in &e.line_items {
        lines.push(format!(
            "- {} | {} | {} | {}",
            item.description,
            item.quantity.map(|v| v.to_string()).unwrap_or_default(),
            item.unit_price
                .map(|v| format!("{v:.2}"))
                .unwrap_or_default(),
            item.line_total
                .map(|v| format!("{v:.2}"))
                .unwrap_or_default()
        ));
    }
    lines.push(String::new());
    if let Some(v) = e.total_amount {
        lines.push(format!("Total: {v:.2}"));
    }
    lines
}

/// Minimal one-page PDF generator for deterministic demo fixtures.
fn make_pdf(lines: &[String]) -> Vec<u8> {
    let mut content = String::from("BT /F1 11 Tf 56 742 Td 16 TL\n");
    for line in lines {
        let escaped = line
            .replace('\\', "\\\\")
            .replace('(', "\\(")
            .replace(')', "\\)")
            .chars()
            .map(|c| if c.is_ascii() { c } else { '?' })
            .collect::<String>();
        content.push_str(&format!("({escaped}) Tj T*\n"));
    }
    content.push_str("ET\n");

    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>".to_vec(),
        format!(
            "<< /Length {} >>\nstream\n{}endstream",
            content.len(),
            content
        )
        .into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ];

    let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(object);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref_offset = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

pub async fn create_demo_workspace(
    state: &AppState,
    user_id: Uuid,
    workspace_name: &str,
) -> Result<Uuid> {
    let workspace_id = Uuid::new_v4();
    let mut tx = state.pool.begin().await?;
    sqlx::query("INSERT INTO workspaces (id, name, owner_id, is_demo) VALUES ($1, $2, $3, TRUE)")
        .bind(workspace_id)
        .bind(workspace_name)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO workspace_members (workspace_id, user_id, role) VALUES ($1, $2, 'owner')",
    )
    .bind(workspace_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO workspace_settings (workspace_id) VALUES ($1)")
        .bind(workspace_id)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut *tx,
        workspace_id,
        Some(user_id),
        "workspace",
        Some(workspace_id),
        "workspace.created",
        json!({"demo": true}),
    )
    .await?;
    tx.commit().await?;

    if let Err(err) = seed_demo(state, user_id, workspace_id).await {
        tracing::error!(error = ?err, "demo seed failed");
        return Err(err).context("could not seed demo workspace");
    }
    Ok(workspace_id)
}

pub async fn create_workspace(
    pool: &PgPool,
    user_id: Uuid,
    workspace_name: &str,
) -> Result<Uuid, sqlx::Error> {
    let workspace_id = Uuid::new_v4();
    let mut tx = pool.begin().await?;
    sqlx::query("INSERT INTO workspaces (id, name, owner_id) VALUES ($1, $2, $3)")
        .bind(workspace_id)
        .bind(workspace_name)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO workspace_members (workspace_id, user_id, role) VALUES ($1, $2, 'owner')",
    )
    .bind(workspace_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO workspace_settings (workspace_id) VALUES ($1)")
        .bind(workspace_id)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut *tx,
        workspace_id,
        Some(user_id),
        "workspace",
        Some(workspace_id),
        "workspace.created",
        json!({}),
    )
    .await?;
    tx.commit().await?;
    Ok(workspace_id)
}
