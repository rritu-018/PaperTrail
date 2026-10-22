use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use anyhow::Context;
use chrono::{NaiveDate, Utc};
use papertrail_core::models::{
    DocumentType, DuplicateFingerprint, ProcessingStatus, Severity, ValidationIssue,
};
use papertrail_core::validation::{
    approval_blockers, confidence_review_issues, validate, ValidationContext,
};
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::{FromRow, PgPool};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::metrics;
use crate::services::documents::{self, DocumentFilters};
use crate::services::jobs::{self, JobRow};
use crate::services::{audit, DocumentRow, SettingsRow};
use crate::state::AppState;
use crate::storage::sha256_hex;

/// Field upsert shared with the regression test. Human-modified rows keep
/// both their original extracted value and their current human value.
pub const FIELD_UPSERT_SQL: &str = "INSERT INTO document_fields
     (id, document_id, field_key, original_value, current_value, confidence,
      confidence_basis, source_page, evidence, validation_status, validation_messages)
     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
     ON CONFLICT (document_id, field_key) DO UPDATE SET
        -- A human-edited field keeps both its original extracted value
        -- and the human's current value across re-extraction runs.
        original_value = CASE WHEN document_fields.human_modified
                              THEN document_fields.original_value
                              ELSE EXCLUDED.original_value END,
        current_value = CASE WHEN document_fields.human_modified
                             THEN document_fields.current_value
                             ELSE EXCLUDED.current_value END,
        confidence = EXCLUDED.confidence,
        confidence_basis = EXCLUDED.confidence_basis,
        source_page = EXCLUDED.source_page,
        evidence = EXCLUDED.evidence,
        validation_status = EXCLUDED.validation_status,
        validation_messages = EXCLUDED.validation_messages,
        updated_at = now()";

pub struct ProcessFailure {
    pub message: String,
    pub retryable: bool,
}

impl ProcessFailure {
    fn retryable(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            retryable: true,
        }
    }
    fn permanent(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            retryable: false,
        }
    }
}

impl From<anyhow::Error> for ProcessFailure {
    fn from(value: anyhow::Error) -> Self {
        Self::retryable(value.to_string())
    }
}

pub async fn run_worker(state: Arc<AppState>, shutdown: CancellationToken) {
    tracing::info!(
        worker_id = %state.config.worker_id,
        concurrency = state.config.worker_concurrency,
        provider = state.providers.provider_label(),
        "worker started"
    );

    let recovery_state = state.clone();
    let recovery_shutdown = shutdown.clone();
    let recovery = tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(60));
        loop {
            tokio::select! {
                _ = recovery_shutdown.cancelled() => break,
                _ = interval.tick() => {
                    match jobs::recover_stale(&recovery_state.pool).await {
                        Ok((recovered, failed)) if recovered + failed > 0 => {
                            metrics::JOBS_RECOVERED.fetch_add(recovered + failed, std::sync::atomic::Ordering::Relaxed);
                            tracing::warn!(recovered, failed, "stale jobs recovered");
                        }
                        Ok(_) => {}
                        Err(err) => tracing::error!(error = ?err, "stale job recovery failed"),
                    }
                }
            }
        }
    });

    let mut handles = Vec::new();
    for slot in 0..state.config.worker_concurrency {
        let state = state.clone();
        let shutdown = shutdown.clone();
        handles.push(tokio::spawn(async move {
            worker_loop(state, shutdown, slot).await;
        }));
    }
    for handle in handles {
        let _ = handle.await;
    }
    let _ = recovery.await;
    tracing::info!("worker stopped");
}

async fn worker_loop(state: Arc<AppState>, shutdown: CancellationToken, slot: usize) {
    let mut idle_logged = false;
    loop {
        if shutdown.is_cancelled() {
            break;
        }
        match jobs::claim_job(&state.pool, &format!("{}-{slot}", state.config.worker_id)).await {
            Ok(Some(job)) => {
                idle_logged = false;
                metrics::JOBS_CLAIMED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let job_id = job.id;
                let job_type = job.job_type.clone();
                tracing::info!(job_id = %job_id, job_type = %job_type, attempt = job.attempt_count, "job claimed");
                let result = if job.job_type == "process_document" {
                    process_document(&state, &job).await
                } else {
                    generate_export(&state, &job).await
                };
                match result {
                    Ok(()) => {
                        metrics::JOBS_SUCCEEDED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    }
                    Err(failure) => {
                        tracing::warn!(job_id = %job_id, retryable = failure.retryable, error = %failure.message, "job failed");
                        let retry =
                            jobs::fail_job(&state.pool, &job, &failure.message, failure.retryable)
                                .await
                                .unwrap_or(false);
                        metrics::JOBS_FAILED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let action = if retry {
                            "processing.retry_scheduled"
                        } else {
                            "processing.failed"
                        };
                        let _ = audit::record(
                            &state.pool,
                            job.workspace_id,
                            None,
                            "document",
                            job.document_id,
                            action,
                            json!({
                                "attempt": job.attempt_count,
                                "safe_error": failure.message.chars().take(300).collect::<String>(),
                                "job_type": job.job_type,
                            }),
                        )
                        .await;
                    }
                }
            }
            Ok(None) => {
                if !idle_logged {
                    tracing::debug!("no queued jobs; worker idle");
                    idle_logged = true;
                }
                tokio::select! {
                    _ = shutdown.cancelled() => break,
                    _ = tokio::time::sleep(std::time::Duration::from_millis(750)) => {}
                }
            }
            Err(err) => {
                tracing::error!(error = ?err, "job claim failed");
                tokio::select! {
                    _ = shutdown.cancelled() => break,
                    _ = tokio::time::sleep(std::time::Duration::from_secs(2)) => {}
                }
            }
        }
    }
}

#[derive(FromRow)]
struct FingerprintRow {
    id: Uuid,
    sha256: String,
    vendor_name: Option<String>,
    document_number: Option<String>,
    document_date: Option<NaiveDate>,
    currency: Option<String>,
    total_amount: Option<Decimal>,
}

#[derive(FromRow)]
struct HumanCorrection {
    field_key: String,
    current_value: Option<String>,
}

async fn process_document(state: &AppState, job: &JobRow) -> Result<(), ProcessFailure> {
    let document_id = job
        .document_id
        .ok_or_else(|| ProcessFailure::permanent("job has no document"))?;
    let workspace_id = job.workspace_id;
    let started = Instant::now();

    let doc = documents::fetch_document(&state.pool, workspace_id, document_id)
        .await
        .map_err(|e| ProcessFailure::retryable(format!("could not load document: {e:?}")))?
        .ok_or_else(|| ProcessFailure::permanent("document no longer exists"))?;

    // Idempotency: an already-approved document is never re-extracted.
    if doc.review_status == "approved" {
        let mut conn = state
            .pool
            .acquire()
            .await
            .map_err(|e| ProcessFailure::retryable(e.to_string()))?;
        jobs::complete_job(&mut conn, job.id)
            .await
            .map_err(|e| ProcessFailure::retryable(e.to_string()))?;
        tracing::info!(document_id = %document_id, "document already approved; skipped reprocessing");
        return Ok(());
    }

    let settings = documents::settings(&state.pool, workspace_id)
        .await
        .map_err(|e| ProcessFailure::retryable(format!("could not load settings: {e:?}")))?;

    // Move to extracting before touching storage/providers.
    sqlx::query(
        "UPDATE documents SET processing_status = 'extracting', processing_error = NULL, updated_at = now()
         WHERE id = $1 AND workspace_id = $2 AND processing_status <> 'approved'",
    )
    .bind(document_id)
    .bind(workspace_id)
    .execute(&state.pool)
    .await
    .map_err(|e| ProcessFailure::retryable(e.to_string()))?;
    let _ = audit::record(
        &state.pool,
        workspace_id,
        doc.uploaded_by,
        "document",
        Some(document_id),
        "processing.started",
        json!({"attempt": job.attempt_count}),
    )
    .await;

    let run_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO extraction_runs
         (id, document_id, provider, model_name, status, attempt_number, started_at)
         VALUES ($1, $2, $3, $4, 'running', $5, now())",
    )
    .bind(run_id)
    .bind(document_id)
    .bind(state.providers.provider_label())
    .bind(if state.providers.ai_configured() {
        Some(state.config.openai_model.as_str())
    } else {
        None
    })
    .bind(job.attempt_count)
    .execute(&state.pool)
    .await
    .map_err(|e| ProcessFailure::retryable(e.to_string()))?;

    let result = process_inner(state, &doc, &settings, job, started).await;

    match result {
        Ok((provider, model, duration_ms, ocr_duration_ms, fallback_reason)) => {
            sqlx::query(
                "UPDATE extraction_runs
                 SET provider = $1, model_name = $2, status = 'succeeded',
                     completed_at = now(), processing_duration_ms = $3
                 WHERE id = $4",
            )
            .bind(&provider)
            .bind(&model)
            .bind(duration_ms as i64)
            .bind(run_id)
            .execute(&state.pool)
            .await
            .map_err(|e| ProcessFailure::retryable(e.to_string()))?;

            metrics::OCR_MS_TOTAL.fetch_add(ocr_duration_ms, std::sync::atomic::Ordering::Relaxed);
            metrics::OCR_RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            metrics::PROCESSING_MS_TOTAL
                .fetch_add(duration_ms, std::sync::atomic::Ordering::Relaxed);
            metrics::PROCESSING_RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if let Some(reason) = fallback_reason {
                let _ = audit::record(
                    &state.pool,
                    workspace_id,
                    None,
                    "document",
                    Some(document_id),
                    "processing.ai_fallback",
                    json!({"reason": reason.chars().take(300).collect::<String>()}),
                )
                .await;
            }
            Ok(())
        }
        Err(err) => {
            let elapsed = started.elapsed().as_millis() as i64;
            let _ = sqlx::query(
                "UPDATE extraction_runs
                 SET status = 'failed', completed_at = now(), processing_duration_ms = $1,
                     safe_error_message = $2
                 WHERE id = $3",
            )
            .bind(elapsed)
            .bind(err.message.chars().take(500).collect::<String>())
            .bind(run_id)
            .execute(&state.pool)
            .await;
            Err(err)
        }
    }
}

type ProcessOk = (String, Option<String>, u64, u64, Option<String>);

async fn process_inner(
    state: &AppState,
    doc: &DocumentRow,
    settings: &SettingsRow,
    job: &JobRow,
    started: Instant,
) -> Result<ProcessOk, ProcessFailure> {
    let bytes = state
        .storage
        .get(&doc.storage_path)
        .await
        .map_err(|e| ProcessFailure::retryable(format!("stored document unavailable: {e}")))?;

    let ocr = state
        .providers
        .ocr
        .extract(&doc.mime_type, &bytes)
        .await
        .map_err(|e| ProcessFailure {
            message: e.message,
            retryable: e.retryable,
        })?;

    let output = state
        .providers
        .extract(&ocr.text, &ocr.pages)
        .await
        .map_err(|e| ProcessFailure {
            message: e.message,
            retryable: e.retryable,
        })?;

    let mut extraction = output.extraction;
    let mut fields = output.fields;

    // Never silently overwrite a human correction with a later extraction.
    let corrections = sqlx::query_as::<_, HumanCorrection>(
        "SELECT field_key, current_value FROM document_fields
         WHERE document_id = $1 AND human_modified = TRUE",
    )
    .bind(doc.id)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| ProcessFailure::retryable(e.to_string()))?;
    for correction in &corrections {
        if let Err(err) = papertrail_core::extraction::apply_correction(
            &mut extraction,
            &correction.field_key,
            correction.current_value.as_deref(),
        ) {
            tracing::warn!(field = %correction.field_key, error = %err, "could not reapply correction");
        }
    }
    let normalize_warnings = papertrail_core::extraction::normalize_extraction(&mut extraction);
    papertrail_core::extraction::fields_from_extraction(&extraction, &mut fields);

    let validation_settings = settings.validation_settings();
    let mut report = validate(
        &extraction,
        &ValidationContext {
            settings: &validation_settings,
            today: Utc::now().date_naive(),
        },
    );
    let conf_issues = confidence_review_issues(&fields, &validation_settings);
    report.issues.extend(conf_issues);

    // Duplicate matching, scoped strictly to the workspace.
    let fingerprints = if settings.duplicate_detection_enabled {
        let rows = sqlx::query_as::<_, FingerprintRow>(
            "SELECT id, sha256, vendor_name, document_number, document_date, currency, total_amount
             FROM documents
             WHERE workspace_id = $1 AND id <> $2
               AND processing_status IN ('completed', 'review_required')
             LIMIT 500",
        )
        .bind(doc.workspace_id)
        .bind(doc.id)
        .fetch_all(&state.pool)
        .await
        .map_err(|e| ProcessFailure::retryable(e.to_string()))?;
        rows.into_iter()
            .map(|r| DuplicateFingerprint {
                document_id: r.id,
                sha256: r.sha256,
                vendor_name: r.vendor_name,
                document_number: r.document_number,
                document_date: r.document_date,
                currency: r.currency,
                total_amount: r.total_amount,
            })
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };

    let incoming = DuplicateFingerprint {
        document_id: doc.id,
        sha256: doc.sha256.clone(),
        vendor_name: extraction.vendor.name.clone(),
        document_number: extraction.document_number.clone(),
        document_date: extraction.document_date,
        currency: extraction.currency.clone(),
        total_amount: extraction.total_amount,
    };
    let matches = papertrail_core::duplicates::find_duplicates(
        &incoming,
        &fingerprints,
        settings.duplicate_min_score,
    );

    let processing_status = if report.has_failures() || !matches.is_empty() {
        ProcessingStatus::ReviewRequired
    } else {
        ProcessingStatus::Completed
    };
    let validation_status = validation_status(&report);
    let provider = output.provider.clone();
    let model = output.model.clone();
    let duration_ms = started.elapsed().as_millis() as u64;
    let issue_count = report.failed().len();
    let critical_count = report.critical_failures().len();
    let fallback_reason = output.fallback_reason.clone();

    persist_extraction(
        state,
        doc,
        settings,
        job,
        &extraction,
        &fields,
        &report,
        &matches,
        processing_status,
        validation_status,
        normalize_warnings,
        duration_ms,
        &provider,
        model.as_deref(),
    )
    .await?;

    let _ = audit::record(
        &state.pool,
        doc.workspace_id,
        doc.uploaded_by,
        "document",
        Some(doc.id),
        "processing.completed",
        json!({
            "provider": provider,
            "model": model,
            "issue_count": issue_count,
            "critical_count": critical_count,
            "duplicate_count": matches.len(),
            "duration_ms": duration_ms,
            "attempt": job.attempt_count,
        }),
    )
    .await;

    Ok((
        provider,
        model,
        duration_ms,
        ocr.duration_ms,
        fallback_reason,
    ))
}

fn validation_status(report: &papertrail_core::validation::ValidationReport) -> &'static str {
    let failed = report.failed();
    if failed
        .iter()
        .any(|i| matches!(i.severity, Severity::Critical | Severity::Error))
    {
        "invalid"
    } else if !failed.is_empty() {
        "warnings"
    } else {
        "valid"
    }
}

/// Persists extraction, validation, corrections and duplicates atomically. The
/// job is only marked successful after every result is durable.
#[allow(clippy::too_many_arguments)]
async fn persist_extraction(
    state: &AppState,
    doc: &DocumentRow,
    settings: &SettingsRow,
    job: &JobRow,
    extraction: &papertrail_core::models::Extraction,
    fields: &[papertrail_core::models::FieldValue],
    report: &papertrail_core::validation::ValidationReport,
    matches: &[papertrail_core::models::DuplicateMatch],
    processing_status: ProcessingStatus,
    validation_status: &str,
    _normalize_warnings: Vec<String>,
    _duration_ms: u64,
    provider: &str,
    model: Option<&str>,
) -> Result<(), ProcessFailure> {
    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|e| ProcessFailure::retryable(e.to_string()))?;

    let current = sqlx::query_as::<_, DocumentRow>(
        "SELECT * FROM documents WHERE id = $1 AND workspace_id = $2 FOR UPDATE",
    )
    .bind(doc.id)
    .bind(doc.workspace_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| ProcessFailure::retryable(e.to_string()))?
    .ok_or_else(|| ProcessFailure::permanent("document disappeared during processing"))?;
    if current.review_status == "approved" {
        tx.rollback().await.ok();
        return Err(ProcessFailure::permanent(
            "document was approved during processing; results discarded",
        ));
    }

    // Validate the state transition explicitly.
    let from = ProcessingStatus::parse(&current.processing_status)
        .map_err(|e| ProcessFailure::permanent(e.to_string()))?;
    if !(from == ProcessingStatus::Extracting
        || from == ProcessingStatus::Queued
        || from == ProcessingStatus::Uploaded)
        || !from.transition_allowed(processing_status)
    {
        // Extracting -> Completed/ReviewRequired is allowed by the state machine.
        if !(from == ProcessingStatus::Extracting
            && matches!(
                processing_status,
                ProcessingStatus::Completed | ProcessingStatus::ReviewRequired
            ))
        {
            tx.rollback().await.ok();
            return Err(ProcessFailure::permanent(format!(
                "invalid processing transition from {} to {}",
                from.as_str(),
                processing_status.as_str()
            )));
        }
    }

    let extracted_json = serde_json::to_value(extraction)
        .map_err(|e| ProcessFailure::permanent(format!("could not serialize extraction: {e}")))?;
    let doc_type = extraction.document_type;

    sqlx::query(
        "UPDATE documents SET
            document_type = $1, vendor_name = $2, document_number = $3, document_date = $4,
            due_date = $5, currency = $6, subtotal = $7, tax_amount = $8, total_amount = $9,
            purchase_order_number = $10, payment_terms = $11, extracted_data = $12,
            provider = $13, provider_model = $14, processing_status = $15,
            validation_status = $16, processing_error = NULL, processed_at = now(), updated_at = now()
         WHERE id = $17 AND workspace_id = $18",
    )
    .bind(doc_type.as_str())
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
    .bind(&extracted_json)
    .bind(provider)
    .bind(model)
    .bind(processing_status.as_str())
    .bind(validation_status)
    .bind(doc.id)
    .bind(doc.workspace_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| ProcessFailure::retryable(e.to_string()))?;

    sqlx::query("DELETE FROM document_line_items WHERE document_id = $1")
        .bind(doc.id)
        .execute(&mut *tx)
        .await
        .map_err(|e| ProcessFailure::retryable(e.to_string()))?;
    for (idx, item) in extraction.line_items.iter().enumerate() {
        sqlx::query(
            "INSERT INTO document_line_items
             (id, document_id, position, description, quantity, unit_price, tax_rate, line_total)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(Uuid::new_v4())
        .bind(doc.id)
        .bind(idx as i32)
        .bind(&item.description)
        .bind(item.quantity)
        .bind(item.unit_price)
        .bind(item.tax_rate)
        .bind(item.line_total)
        .execute(&mut *tx)
        .await
        .map_err(|e| ProcessFailure::retryable(e.to_string()))?;
    }

    let failing = report.failing_fields();
    for field in fields {
        let issues = failing.get(&field.field_key);
        let status = field_status(issues.map(|v| v.as_slice()));
        let messages = issues
            .map(|issues| {
                serde_json::Value::Array(
                    issues
                        .iter()
                        .map(|i| {
                            json!({
                                "rule_id": i.rule_id,
                                "severity": i.severity.as_str(),
                                "message": i.message,
                            })
                        })
                        .collect(),
                )
            })
            .unwrap_or_else(|| json!([]));
        sqlx::query(FIELD_UPSERT_SQL)
            .bind(Uuid::new_v4())
            .bind(doc.id)
            .bind(&field.field_key)
            .bind(&field.original_value)
            .bind(&field.current_value)
            .bind(field.confidence)
            .bind(field.confidence_basis.as_str())
            .bind(field.source_page)
            .bind(&field.evidence)
            .bind(status)
            .bind(messages)
            .execute(&mut *tx)
            .await
            .map_err(|e| ProcessFailure::retryable(e.to_string()))?;
    }

    sqlx::query("DELETE FROM validation_results WHERE document_id = $1")
        .bind(doc.id)
        .execute(&mut *tx)
        .await
        .map_err(|e| ProcessFailure::retryable(e.to_string()))?;
    for issue in report.issues.iter().filter(|i| i.status == "failed") {
        sqlx::query(
            "INSERT INTO validation_results
             (id, document_id, rule_id, field_key, severity, status, message,
              expected_value, actual_value, suggestion, rule_version)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        )
        .bind(Uuid::new_v4())
        .bind(doc.id)
        .bind(&issue.rule_id)
        .bind(&issue.field_key)
        .bind(issue.severity.as_str())
        .bind(&issue.status)
        .bind(&issue.message)
        .bind(&issue.expected_value)
        .bind(&issue.actual_value)
        .bind(&issue.suggestion)
        .bind(&issue.rule_version)
        .execute(&mut *tx)
        .await
        .map_err(|e| ProcessFailure::retryable(e.to_string()))?;
    }

    // Replace pending candidates while preserving any resolution a human made.
    if settings.duplicate_detection_enabled {
        let new_pairs: HashSet<(Uuid, Uuid)> = matches
            .iter()
            .map(|m| papertrail_core::duplicates::canonical_pair(doc.id, m.candidate_document_id))
            .collect();
        let existing: Vec<(Uuid, Uuid)> = sqlx::query_as(
            "SELECT document_id, candidate_document_id FROM duplicate_candidates
             WHERE workspace_id = $1 AND status = 'pending'
               AND (document_id = $2 OR candidate_document_id = $2)",
        )
        .bind(doc.workspace_id)
        .bind(doc.id)
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| ProcessFailure::retryable(e.to_string()))?;
        for (left, right) in existing {
            if !new_pairs.contains(&(left, right)) {
                sqlx::query(
                    "DELETE FROM duplicate_candidates
                     WHERE workspace_id = $1 AND document_id = $2 AND candidate_document_id = $3
                       AND status = 'pending'",
                )
                .bind(doc.workspace_id)
                .bind(left)
                .bind(right)
                .execute(&mut *tx)
                .await
                .map_err(|e| ProcessFailure::retryable(e.to_string()))?;
            }
        }
        for m in matches {
            let (left, right) =
                papertrail_core::duplicates::canonical_pair(doc.id, m.candidate_document_id);
            sqlx::query(
                "INSERT INTO duplicate_candidates
                 (id, workspace_id, document_id, candidate_document_id, match_score, match_reasons)
                 VALUES ($1, $2, $3, $4, $5, $6)
                 ON CONFLICT (document_id, candidate_document_id) DO UPDATE SET
                    match_score = EXCLUDED.match_score,
                    match_reasons = EXCLUDED.match_reasons,
                    updated_at = now()
                 WHERE duplicate_candidates.status = 'pending'",
            )
            .bind(Uuid::new_v4())
            .bind(doc.workspace_id)
            .bind(left)
            .bind(right)
            .bind(m.score)
            .bind(json!(m.reasons))
            .execute(&mut *tx)
            .await
            .map_err(|e| ProcessFailure::retryable(e.to_string()))?;
        }
    }

    jobs::complete_job(&mut tx, job.id)
        .await
        .map_err(|e| ProcessFailure::retryable(e.to_string()))?;
    tx.commit()
        .await
        .map_err(|e| ProcessFailure::retryable(e.to_string()))?;
    Ok(())
}

fn field_status(issues: Option<&[&ValidationIssue]>) -> &'static str {
    match issues {
        Some(issues) if !issues.is_empty() => {
            let highest = issues
                .iter()
                .map(|i| i.severity)
                .max()
                .unwrap_or(Severity::Info);
            match highest {
                Severity::Critical => "critical",
                Severity::Error => "error",
                Severity::Warning => "warning",
                Severity::Info => "valid",
            }
        }
        _ => "valid",
    }
}

fn split_csv(value: &Option<String>) -> Vec<String> {
    value
        .as_deref()
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

async fn generate_export(state: &AppState, job: &JobRow) -> Result<(), ProcessFailure> {
    let export_id = job
        .export_id
        .ok_or_else(|| ProcessFailure::permanent("job has no export"))?;
    let started = Instant::now();
    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|e| ProcessFailure::retryable(e.to_string()))?;
    let row = sqlx::query_as::<_, crate::services::ExportJobRow>(
        "SELECT id, workspace_id, filter_metadata, status FROM exports
         WHERE id = $1 AND workspace_id = $2 FOR UPDATE",
    )
    .bind(export_id)
    .bind(job.workspace_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| ProcessFailure::retryable(e.to_string()))?
    .ok_or_else(|| ProcessFailure::permanent("export no longer exists"))?;
    if row.status == "completed" {
        jobs::complete_job(&mut tx, job.id)
            .await
            .map_err(|e| ProcessFailure::retryable(e.to_string()))?;
        tx.commit()
            .await
            .map_err(|e| ProcessFailure::retryable(e.to_string()))?;
        return Ok(());
    }
    sqlx::query("UPDATE exports SET status = 'processing' WHERE id = $1")
        .bind(export_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| ProcessFailure::retryable(e.to_string()))?;
    tx.commit()
        .await
        .map_err(|e| ProcessFailure::retryable(e.to_string()))?;

    let filters_value = row.filter_metadata;
    let export_filters: crate::services::ExportFilters =
        serde_json::from_value(filters_value).unwrap_or_default();
    let filters = DocumentFilters {
        search: export_filters.search,
        processing: split_csv(&export_filters.processing),
        review: split_csv(&export_filters.review),
        document_types: split_csv(&export_filters.document_type),
        validation: export_filters.validation,
        from: export_filters.from,
        to: export_filters.to,
        ids: export_filters.document_ids,
        approved_only: export_filters.approved_only,
        page: 1,
        page_size: 100,
        ..Default::default()
    };
    let rows = documents::export_rows(&state.pool, job.workspace_id, &filters)
        .await
        .map_err(|e| ProcessFailure::retryable(format!("could not build export: {e:?}")))?;
    let csv = papertrail_core::csv::render_csv(&rows);
    let key = format!("export-{}.csv", export_id.simple());
    state
        .storage
        .put(&key, "text/csv", csv.as_bytes())
        .await
        .map_err(|e| ProcessFailure::retryable(format!("could not store export: {e}")))?;

    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|e| ProcessFailure::retryable(e.to_string()))?;
    sqlx::query(
        "UPDATE exports SET status = 'completed', row_count = $1, storage_path = $2,
            error_message = NULL, completed_at = now() WHERE id = $3",
    )
    .bind(rows.len() as i32)
    .bind(&key)
    .bind(export_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| ProcessFailure::retryable(e.to_string()))?;
    jobs::complete_job(&mut tx, job.id)
        .await
        .map_err(|e| ProcessFailure::retryable(e.to_string()))?;
    tx.commit()
        .await
        .map_err(|e| ProcessFailure::retryable(e.to_string()))?;

    let elapsed = started.elapsed().as_millis() as u64;
    metrics::EXPORT_MS_TOTAL.fetch_add(elapsed, std::sync::atomic::Ordering::Relaxed);
    metrics::EXPORTS_GENERATED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let _ = audit::record(
        &state.pool,
        job.workspace_id,
        None,
        "export",
        Some(export_id),
        "export.completed",
        json!({"row_count": rows.len(), "duration_ms": elapsed}),
    )
    .await;
    Ok(())
}

/// Shared review guard used by API handlers.
pub fn approval_requires_override(report_issues: &[crate::services::ValidationRow]) -> Vec<String> {
    let critical: Vec<ValidationIssue> = report_issues
        .iter()
        .filter(|v| v.status == "failed" && v.severity == "critical")
        .map(|v| ValidationIssue {
            rule_id: v.rule_id.clone(),
            field_key: v.field_key.clone(),
            severity: Severity::Critical,
            status: v.status.clone(),
            message: v.message.clone(),
            expected_value: None,
            actual_value: None,
            suggestion: None,
            rule_version: v.rule_version.clone(),
        })
        .collect();
    let report = papertrail_core::validation::ValidationReport { issues: critical };
    approval_blockers(&report)
}

pub fn doc_type_enabled(settings: &SettingsRow, doc_type: &str) -> bool {
    DocumentType::parse(doc_type)
        .map(|t| settings.validation_settings().is_type_enabled(t))
        .unwrap_or(false)
}

pub async fn mark_document_failed_for_missing_storage(
    pool: &PgPool,
    document_id: Uuid,
    message: &str,
) -> anyhow::Result<()> {
    sqlx::query(
        "UPDATE documents SET processing_status = 'failed', processing_error = $1, updated_at = now()
         WHERE id = $2",
    )
    .bind(message)
    .bind(document_id)
    .execute(pool)
    .await
    .context("could not mark document failed")?;
    Ok(())
}

pub fn sha_for_log(bytes: &[u8]) -> String {
    sha256_hex(bytes).chars().take(12).collect()
}
