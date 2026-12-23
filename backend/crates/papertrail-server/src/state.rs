use std::sync::Arc;

use anyhow::Result;
use sqlx::PgPool;

use crate::config::Config;
use crate::providers::Providers;
use crate::rate_limit::RateLimiter;
use crate::storage::Storage;

pub struct AppState {
    pub pool: PgPool,
    pub config: Arc<Config>,
    pub storage: Arc<dyn Storage>,
    pub providers: Arc<Providers>,
    pub limiter: Arc<RateLimiter>,
    pub http: reqwest::Client,
    pub started_at: chrono::DateTime<chrono::Utc>,
}

pub async fn build_state(config: Config) -> Result<Arc<AppState>> {
    let pool = crate::db::connect(&config).await?;
    let http = crate::providers::new_http_client()?;
    let storage: Arc<dyn Storage> = if config.storage_backend == "vercel-blob" {
        Arc::new(crate::storage::VercelBlobStorage::new(config.vercel_blob_token.clone().expect("validated Blob token"), http.clone()))
    } else {
        Arc::new(crate::storage::LocalStorage::new(config.storage_root.clone()).await?)
    };
    let providers = Arc::new(Providers::build(&config, http.clone()));
    Ok(Arc::new(AppState {
        pool,
        config: Arc::new(config),
        storage,
        providers,
        limiter: Arc::new(RateLimiter::default()),
        http,
        started_at: chrono::Utc::now(),
    }))
}

pub async fn queue_snapshot(pool: &PgPool) -> Option<crate::metrics::QueueSnapshot> {
    let row: (i64, i64, f64) = sqlx::query_as(
        "SELECT
            count(*) FILTER (WHERE status = 'queued')::bigint,
            count(*) FILTER (WHERE status = 'running')::bigint,
            COALESCE(EXTRACT(EPOCH FROM (now() - min(available_at) FILTER (WHERE status = 'queued'))), 0)::float8
         FROM processing_jobs",
    )
    .fetch_one(pool)
    .await
    .ok()?;
    Some(crate::metrics::QueueSnapshot {
        queued: row.0,
        running: row.1,
        oldest_queued_seconds: row.2.max(0.0),
    })
}
