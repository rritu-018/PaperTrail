use papertrail_server::config::Config;
use papertrail_server::services::jobs;
use papertrail_server::services::worker::run_worker;
use papertrail_server::{db, init_tracing, shutdown_signal, state};
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let json_logs = std::env::var("PAPERTRAIL_LOG_FORMAT")
        .map(|v| v == "json")
        .unwrap_or(false);
    init_tracing(json_logs);
    let config = Config::from_env()?;
    tracing::info!(environment = ?config.env, workspace = "papertrail-worker", "starting PaperTrail worker");
    let pool = db::connect(&config).await?;
    db::migrate(&pool).await?;
    match jobs::recover_stale(&pool).await {
        Ok((recovered, failed)) if recovered + failed > 0 => {
            tracing::warn!(recovered, failed, "recovered stale jobs at startup");
        }
        Ok(_) => {}
        Err(err) => tracing::error!(error = ?err, "startup stale-job recovery failed"),
    }
    let state = state::build_state(config).await?;
    let shutdown = CancellationToken::new();
    let worker = tokio::spawn(run_worker(state, shutdown.clone()));
    shutdown_signal().await;
    shutdown.cancel();
    let _ = worker.await;
    Ok(())
}
