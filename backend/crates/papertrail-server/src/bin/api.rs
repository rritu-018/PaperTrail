use papertrail_server::{config::Config, db, init_tracing, serve, state};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let json_logs = std::env::var("PAPERTRAIL_LOG_FORMAT")
        .map(|v| v == "json")
        .unwrap_or(false);
    init_tracing(json_logs);
    let config = Config::from_env()?;
    tracing::info!(environment = ?config.env, "starting PaperTrail API");
    let pool = db::connect(&config).await?;
    db::migrate(&pool).await?;
    let state = state::build_state(config).await?;
    serve(state).await
}
