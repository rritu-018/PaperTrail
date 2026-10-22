use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgConnection, PgPool};
use uuid::Uuid;

use crate::error::ApiError;

/// Long enough for the slowest configured OCR/extraction run (90 s OCR plus a
/// 60 s AI call, with retries and queuing overhead) without a heartbeat. The
/// trade-off is that a job whose worker dies is only reclaimed after 30
/// minutes; `recover_stale` runs every 60 s once that deadline passes.
pub const LEASE_SECONDS: i64 = 1800;

#[derive(Debug, Clone, FromRow)]
pub struct JobRow {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub document_id: Option<Uuid>,
    pub export_id: Option<Uuid>,
    pub job_type: String,
    pub attempt_count: i32,
    pub max_attempts: i32,
    pub created_at: DateTime<Utc>,
}

pub async fn enqueue_process(
    conn: &mut PgConnection,
    workspace_id: Uuid,
    document_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "INSERT INTO processing_jobs (id, workspace_id, document_id, job_type, status, max_attempts)
         VALUES ($1, $2, $3, 'process_document', 'queued', 3)
         ON CONFLICT DO NOTHING",
    )
    .bind(Uuid::new_v4())
    .bind(workspace_id)
    .bind(document_id)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn enqueue_export(
    conn: &mut PgConnection,
    workspace_id: Uuid,
    export_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "INSERT INTO processing_jobs (id, workspace_id, export_id, job_type, status, max_attempts)
         VALUES ($1, $2, $3, 'generate_export', 'queued', 3)
         ON CONFLICT DO NOTHING",
    )
    .bind(Uuid::new_v4())
    .bind(workspace_id)
    .bind(export_id)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Atomically claims one queued job using SKIP LOCKED, increments its attempt
/// count, and takes a lease. At-least-once execution is assumed by every job
/// handler; side effects are written idempotently.
pub async fn claim_job(pool: &PgPool, worker_id: &str) -> Result<Option<JobRow>, sqlx::Error> {
    sqlx::query_as::<_, JobRow>(
        "WITH candidate AS (
            SELECT id FROM processing_jobs
            WHERE status = 'queued' AND available_at <= now()
            ORDER BY available_at ASC, created_at ASC
            LIMIT 1
            FOR UPDATE SKIP LOCKED
         )
         UPDATE processing_jobs j
         SET status = 'running',
             locked_at = now(),
             locked_by = $1,
             lease_expires_at = now() + ($2 || ' seconds')::interval,
             attempt_count = j.attempt_count + 1
         FROM candidate c
         WHERE j.id = c.id
         RETURNING j.id, j.workspace_id, j.document_id, j.export_id, j.job_type,
                   j.attempt_count, j.max_attempts, j.created_at",
    )
    .bind(worker_id)
    .bind(LEASE_SECONDS.to_string())
    .fetch_optional(pool)
    .await
}

/// Returns `true` when the job will be retried, `false` when it is terminal.
pub async fn fail_job(
    pool: &PgPool,
    job: &JobRow,
    error_message: &str,
    retryable: bool,
) -> Result<bool, ApiError> {
    let mut tx = pool.begin().await?;
    let retry = retryable && job.attempt_count < job.max_attempts;
    let safe_error: String = error_message.chars().take(500).collect();
    let backoff_seconds = (5i64 * 2i64.pow((job.attempt_count.max(1) - 1) as u32)).min(300);

    if retry {
        sqlx::query(
            "UPDATE processing_jobs
             SET status = 'queued', locked_at = NULL, locked_by = NULL, lease_expires_at = NULL,
                 available_at = now() + ($1 || ' seconds')::interval, last_error = $2
             WHERE id = $3 AND status = 'running'",
        )
        .bind(backoff_seconds.to_string())
        .bind(&safe_error)
        .bind(job.id)
        .execute(&mut *tx)
        .await?;
        if let Some(doc_id) = job.document_id {
            sqlx::query(
                "UPDATE documents SET processing_status = 'queued', processing_error = $1, updated_at = now()
                 WHERE id = $2 AND workspace_id = $3
                   AND processing_status IN ('queued', 'extracting', 'validating', 'uploaded')",
            )
            .bind(&safe_error)
            .bind(doc_id)
            .bind(job.workspace_id)
            .execute(&mut *tx)
            .await?;
        }
        if let Some(export_id) = job.export_id {
            sqlx::query(
                "UPDATE exports SET status = 'queued', error_message = $1
                 WHERE id = $2 AND workspace_id = $3 AND status IN ('queued', 'processing')",
            )
            .bind(&safe_error)
            .bind(export_id)
            .bind(job.workspace_id)
            .execute(&mut *tx)
            .await?;
        }
    } else {
        sqlx::query(
            "UPDATE processing_jobs
             SET status = 'failed', locked_at = NULL, locked_by = NULL, lease_expires_at = NULL,
                 last_error = $1, completed_at = now()
             WHERE id = $2",
        )
        .bind(&safe_error)
        .bind(job.id)
        .execute(&mut *tx)
        .await?;
        if let Some(doc_id) = job.document_id {
            sqlx::query(
                "UPDATE documents SET processing_status = 'failed', processing_error = $1, updated_at = now()
                 WHERE id = $2 AND workspace_id = $3",
            )
            .bind(&safe_error)
            .bind(doc_id)
            .bind(job.workspace_id)
            .execute(&mut *tx)
            .await?;
        }
        if let Some(export_id) = job.export_id {
            sqlx::query(
                "UPDATE exports SET status = 'failed', error_message = $1, completed_at = now()
                 WHERE id = $2 AND workspace_id = $3",
            )
            .bind(&safe_error)
            .bind(export_id)
            .bind(job.workspace_id)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    Ok(retry)
}

pub async fn complete_job(conn: &mut PgConnection, job_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE processing_jobs
         SET status = 'succeeded', locked_at = NULL, locked_by = NULL, lease_expires_at = NULL,
             completed_at = now(), last_error = NULL
         WHERE id = $1",
    )
    .bind(job_id)
    .execute(conn)
    .await?;
    Ok(())
}

/// Recovers jobs whose worker died or timed out. Uses the same visibility
/// timeout pattern as claim_job and never touches a live lease.
pub async fn recover_stale(pool: &PgPool) -> Result<(u64, u64), ApiError> {
    let mut tx = pool.begin().await?;
    let recovered = sqlx::query(
        "WITH stale AS (
            SELECT id FROM processing_jobs
            WHERE status = 'running' AND lease_expires_at < now()
              AND attempt_count < max_attempts
            FOR UPDATE SKIP LOCKED
        )
        UPDATE processing_jobs j
        SET status = 'queued', locked_at = NULL, locked_by = NULL, lease_expires_at = NULL,
            available_at = now()
        FROM stale s WHERE j.id = s.id
        RETURNING j.document_id, j.export_id",
    )
    .fetch_all(&mut *tx)
    .await?;
    for row in &recovered {
        use sqlx::Row;
        if let Some(doc_id) = row.get::<Option<Uuid>, _>("document_id") {
            sqlx::query(
                "UPDATE documents SET processing_status = 'queued', updated_at = now()
                 WHERE id = $1 AND processing_status IN ('queued', 'extracting', 'validating', 'uploaded')",
            )
            .bind(doc_id)
            .execute(&mut *tx)
            .await?;
        }
        if let Some(export_id) = row.get::<Option<Uuid>, _>("export_id") {
            sqlx::query("UPDATE exports SET status = 'queued' WHERE id = $1 AND status IN ('queued','processing')")
                .bind(export_id)
                .execute(&mut *tx)
                .await?;
        }
    }

    let failed = sqlx::query(
        "WITH stale AS (
            SELECT id FROM processing_jobs
            WHERE status = 'running' AND lease_expires_at < now()
              AND attempt_count >= max_attempts
            FOR UPDATE SKIP LOCKED
        )
        UPDATE processing_jobs j
        SET status = 'failed', locked_at = NULL, locked_by = NULL, lease_expires_at = NULL,
            last_error = COALESCE(j.last_error, 'Job lease expired after maximum attempts'),
            completed_at = now()
        FROM stale s WHERE j.id = s.id
        RETURNING j.document_id, j.export_id",
    )
    .fetch_all(&mut *tx)
    .await?;
    for row in &failed {
        use sqlx::Row;
        if let Some(doc_id) = row.get::<Option<Uuid>, _>("document_id") {
            sqlx::query(
                "UPDATE documents SET processing_status = 'failed',
                    processing_error = COALESCE(processing_error, 'Processing lease expired'), updated_at = now()
                 WHERE id = $1",
            )
            .bind(doc_id)
            .execute(&mut *tx)
            .await?;
        }
        if let Some(export_id) = row.get::<Option<Uuid>, _>("export_id") {
            sqlx::query(
                "UPDATE exports SET status = 'failed', error_message = 'Export lease expired', completed_at = now()
                 WHERE id = $1",
            )
            .bind(export_id)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    Ok((recovered.len() as u64, failed.len() as u64))
}
