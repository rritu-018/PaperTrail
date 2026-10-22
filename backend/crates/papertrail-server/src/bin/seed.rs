use papertrail_server::auth::hash_password;
use papertrail_server::config::{AppEnv, Config};
use papertrail_server::services::seed;
use papertrail_server::{db, init_tracing, state};
use sqlx::Row;
use uuid::Uuid;

/// Creates a local demo account with deterministic, clearly-labelled fixtures.
/// This is a development utility, not a production user-provisioning path.
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    init_tracing(false);
    let config = Config::from_env()?;
    let production = config.env == AppEnv::Production;
    let email = std::env::var("SEED_EMAIL").unwrap_or_else(|_| "demo@papertrail.local".into());
    let password = match std::env::var("SEED_PASSWORD") {
        Ok(value) => value,
        Err(_) if production => {
            anyhow::bail!("SEED_PASSWORD is required when seeding a production environment")
        }
        Err(_) => "PaperTrail-demo-2026".into(),
    };
    if production && password == "PaperTrail-demo-2026" {
        anyhow::bail!("refusing to use the development demo password in production");
    }
    let display_name = std::env::var("SEED_NAME").unwrap_or_else(|_| "Avery Chen".into());
    let workspace_name =
        std::env::var("SEED_WORKSPACE").unwrap_or_else(|_| "Harbor & Pine Studio".into());

    let pool = db::connect(&config).await?;
    db::migrate(&pool).await?;
    let app_state = state::build_state(config).await?;

    let existing: Option<Uuid> = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(email.trim().to_lowercase())
        .fetch_optional(&pool)
        .await?;
    if let Some(id) = existing {
        let workspace: Option<String> = sqlx::query(
            "SELECT w.name FROM workspaces w JOIN workspace_members m ON m.workspace_id = w.id
             WHERE m.user_id = $1 ORDER BY m.created_at ASC LIMIT 1",
        )
        .bind(id)
        .fetch_optional(&pool)
        .await?
        .map(|r| r.get("name"));
        println!(
            "Seed user already exists: {email} (workspace: {})",
            workspace.unwrap_or_default()
        );
        return Ok(());
    }

    let password_hash = hash_password(password.clone())
        .await
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let user_id = Uuid::new_v4();
    sqlx::query("INSERT INTO users (id, email, password_hash, display_name) VALUES ($1,$2,$3,$4)")
        .bind(user_id)
        .bind(email.trim().to_lowercase())
        .bind(password_hash)
        .bind(&display_name)
        .execute(&pool)
        .await?;
    let workspace_id = seed::create_demo_workspace(&app_state, user_id, &workspace_name).await?;
    println!("Seeded demo workspace {workspace_id}");
    println!("Sign in with: {email} / {password}");
    Ok(())
}
