use std::env;
use std::path::PathBuf;

use anyhow::{bail, Context, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppEnv {
    Development,
    Test,
    Production,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderMode {
    /// Use a configured AI provider if credentials exist, otherwise the
    /// deterministic rule-based provider.
    Auto,
    /// Always use the deterministic rule-based provider.
    Deterministic,
    /// Require the OpenAI-compatible provider.
    OpenAi,
}

#[derive(Clone)]
pub struct Config {
    pub env: AppEnv,
    pub bind: String,
    pub database_url: String,
    pub db_max_connections: u32,
    pub public_origin: String,
    pub extra_origins: Vec<String>,
    pub storage_root: PathBuf,
    pub storage_backend: String,
    pub vercel_blob_token: Option<String>,
    pub signing_secret: Vec<u8>,
    pub session_ttl_hours: i64,
    pub cookie_secure: bool,
    pub max_upload_bytes: usize,
    pub max_files_per_upload: usize,
    pub provider_mode: ProviderMode,
    pub openai_api_key: Option<String>,
    pub openai_base_url: String,
    pub openai_model: String,
    pub ocr_timeout_seconds: u64,
    pub ai_timeout_seconds: u64,
    pub worker_concurrency: usize,
    pub worker_id: String,
    pub demo_enabled: bool,
    pub dev_expose_reset_token: bool,
    pub metrics_token: Option<String>,
    pub log_json: bool,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("env", &self.env)
            .field("bind", &self.bind)
            .field("public_origin", &self.public_origin)
            .field("storage_root", &self.storage_root)
            .field("provider_mode", &self.provider_mode)
            .field("openai_model", &self.openai_model)
            .field("worker_concurrency", &self.worker_concurrency)
            .field("demo_enabled", &self.demo_enabled)
            // Secrets and database credentials are intentionally omitted.
            .finish_non_exhaustive()
    }
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let env = match env::var("PAPERTRAIL_ENV")
            .unwrap_or_else(|_| "development".into())
            .as_str()
        {
            "production" | "prod" => AppEnv::Production,
            "test" => AppEnv::Test,
            _ => AppEnv::Development,
        };
        let database_url =
            env::var("DATABASE_URL").context("DATABASE_URL must be set (see .env.example)")?;
        let public_origin = env::var("PAPERTRAIL_PUBLIC_ORIGIN")
            .unwrap_or_else(|_| "http://localhost:3000".into())
            .trim_end_matches('/')
            .to_string();
        if !public_origin.starts_with("http://") && !public_origin.starts_with("https://") {
            bail!("PAPERTRAIL_PUBLIC_ORIGIN must be an absolute http(s) URL");
        }
        let extra_origins = env::var("PAPERTRAIL_EXTRA_ORIGINS")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.trim_end_matches('/').to_string())
            .collect();

        let signing_secret = match env::var("PAPERTRAIL_SIGNING_SECRET") {
            Ok(secret) if secret.len() >= 32 => secret.into_bytes(),
            Ok(_) => bail!("PAPERTRAIL_SIGNING_SECRET must be at least 32 characters"),
            Err(_) if env == AppEnv::Production => {
                bail!("PAPERTRAIL_SIGNING_SECRET is required in production")
            }
            Err(_) => {
                tracing::warn!(
                    "PAPERTRAIL_SIGNING_SECRET not set; using an ephemeral development secret"
                );
                dev_secret()
            }
        };

        let provider_mode = match env::var("PAPERTRAIL_PROVIDER")
            .unwrap_or_else(|_| "auto".into())
            .as_str()
        {
            "deterministic" | "demo" => ProviderMode::Deterministic,
            "openai" => ProviderMode::OpenAi,
            "auto" => ProviderMode::Auto,
            other => {
                bail!("PAPERTRAIL_PROVIDER must be auto, deterministic, or openai (got {other})")
            }
        };
        let openai_api_key = env::var("OPENAI_API_KEY")
            .ok()
            .filter(|v| !v.trim().is_empty());
        if provider_mode == ProviderMode::OpenAi && openai_api_key.is_none() {
            bail!("PAPERTRAIL_PROVIDER=openai requires OPENAI_API_KEY");
        }

        let max_upload_mb: usize = env::var("PAPERTRAIL_MAX_UPLOAD_MB")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(15);
        if !(1..=50).contains(&max_upload_mb) {
            bail!("PAPERTRAIL_MAX_UPLOAD_MB must be between 1 and 50");
        }

        let cookie_secure = env::var("PAPERTRAIL_COOKIE_SECURE")
            .map(|v| v == "true" || v == "1")
            .unwrap_or(env == AppEnv::Production);
        if env == AppEnv::Production && !cookie_secure {
            bail!("Secure cookies are required in production");
        }

        let storage_root = PathBuf::from(
            env::var("PAPERTRAIL_STORAGE_ROOT").unwrap_or_else(|_| "./data/documents".into()),
        );
        let storage_backend = env::var("PAPERTRAIL_STORAGE_BACKEND").unwrap_or_else(|_| "local".into());
        if storage_backend != "local" && storage_backend != "vercel-blob" {
            bail!("PAPERTRAIL_STORAGE_BACKEND must be local or vercel-blob");
        }
        let vercel_blob_token = env::var("BLOB_READ_WRITE_TOKEN").ok().filter(|v| !v.trim().is_empty());
        if storage_backend == "vercel-blob" && vercel_blob_token.is_none() {
            bail!("BLOB_READ_WRITE_TOKEN is required when PAPERTRAIL_STORAGE_BACKEND=vercel-blob");
        }

        Ok(Self {
            env: env.clone(),
            bind: env::var("PAPERTRAIL_BIND").unwrap_or_else(|_| "127.0.0.1:8080".into()),
            database_url,
            db_max_connections: env::var("PAPERTRAIL_DB_MAX_CONNECTIONS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(10)
                .clamp(1, 50),
            public_origin,
            extra_origins,
            storage_root,
            storage_backend,
            vercel_blob_token,
            signing_secret,
            session_ttl_hours: env::var("PAPERTRAIL_SESSION_TTL_HOURS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(720)
                .clamp(1, 8760),
            cookie_secure,
            max_upload_bytes: max_upload_mb * 1024 * 1024,
            max_files_per_upload: env::var("PAPERTRAIL_MAX_FILES_PER_UPLOAD")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(10)
                .clamp(1, 20),
            provider_mode,
            openai_api_key,
            openai_base_url: env::var("OPENAI_BASE_URL")
                .unwrap_or_else(|_| "https://api.openai.com/v1".into()),
            openai_model: env::var("OPENAI_MODEL").unwrap_or_else(|_| "gpt-4o-mini".into()),
            ocr_timeout_seconds: env::var("PAPERTRAIL_OCR_TIMEOUT_SECONDS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(90),
            ai_timeout_seconds: env::var("PAPERTRAIL_AI_TIMEOUT_SECONDS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(60),
            worker_concurrency: env::var("PAPERTRAIL_WORKER_CONCURRENCY")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(2)
                .clamp(1, 16),
            worker_id: env::var("PAPERTRAIL_WORKER_ID")
                .unwrap_or_else(|_| format!("worker-{}", uuid::Uuid::new_v4().simple())),
            demo_enabled: env::var("PAPERTRAIL_DEMO_ENABLED")
                .map(|v| v != "false" && v != "0")
                .unwrap_or(true),
            dev_expose_reset_token: env != AppEnv::Production
                && env::var("PAPERTRAIL_DEV_EXPOSE_RESET_TOKEN")
                    .map(|v| v == "true" || v == "1")
                    .unwrap_or(true),
            metrics_token: env::var("PAPERTRAIL_METRICS_TOKEN")
                .ok()
                .filter(|v| !v.is_empty()),
            log_json: env::var("PAPERTRAIL_LOG_FORMAT")
                .map(|v| v == "json")
                .unwrap_or(env == AppEnv::Production),
        })
    }

    pub fn is_production(&self) -> bool {
        self.env == AppEnv::Production
    }

    pub fn origin_allowed(&self, origin: &str) -> bool {
        let normalized = origin.trim_end_matches('/');
        normalized == self.public_origin || self.extra_origins.iter().any(|o| o == normalized)
    }

    /// The deterministic provider is used when no AI credentials are available.
    pub fn effective_ai_enabled(&self) -> bool {
        match self.provider_mode {
            ProviderMode::OpenAi => true,
            ProviderMode::Deterministic => false,
            ProviderMode::Auto => self.openai_api_key.is_some(),
        }
    }
}

fn dev_secret() -> Vec<u8> {
    b"papertrail-development-only-signing-secret-change-me".to_vec()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn csrf_origin_matching() {
        let mut config = test_config();
        config.extra_origins = vec!["https://staging.example.com".into()];
        assert!(config.origin_allowed("http://localhost:3000/"));
        assert!(config.origin_allowed("https://staging.example.com"));
        assert!(!config.origin_allowed("https://evil.example.com"));
    }

    pub fn test_config() -> Config {
        Config {
            env: AppEnv::Test,
            bind: "127.0.0.1:0".into(),
            database_url: "postgres://localhost/papertrail_test".into(),
            db_max_connections: 5,
            public_origin: "http://localhost:3000".into(),
            extra_origins: vec![],
            storage_root: std::env::temp_dir().join("papertrail-test"),
            storage_backend: "local".into(),
            vercel_blob_token: None,
            signing_secret: b"test-secret-with-at-least-32-characters".to_vec(),
            session_ttl_hours: 1,
            cookie_secure: false,
            max_upload_bytes: 1024 * 1024,
            max_files_per_upload: 10,
            provider_mode: ProviderMode::Deterministic,
            openai_api_key: None,
            openai_base_url: "https://api.openai.com/v1".into(),
            openai_model: "test".into(),
            ocr_timeout_seconds: 10,
            ai_timeout_seconds: 10,
            worker_concurrency: 1,
            worker_id: "test-worker".into(),
            demo_enabled: true,
            dev_expose_reset_token: true,
            metrics_token: None,
            log_json: false,
        }
    }
}
