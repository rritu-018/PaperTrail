use std::sync::Arc;

use anyhow::Result;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::HeaderMap;
use chrono::{DateTime, Utc};
use rand::RngCore;
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::config::Config;
use crate::error::ApiError;
use crate::state::AppState;

pub const SESSION_COOKIE: &str = "pt_session";
pub const WORKSPACE_COOKIE: &str = "pt_workspace";

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: Uuid,
    pub email: String,
    pub display_name: String,
}

#[derive(Debug, Clone)]
pub struct Membership {
    pub workspace_id: Uuid,
    pub workspace_name: String,
    pub role: papertrail_core::models::WorkspaceRole,
    pub is_demo: bool,
}

#[derive(Debug, Clone)]
pub struct AuthContext {
    pub user: AuthUser,
    pub memberships: Vec<Membership>,
    pub workspace: Option<Membership>,
    pub session_token: Option<String>,
}

impl AuthContext {
    pub fn require_workspace(&self) -> Result<&Membership, ApiError> {
        self.workspace.as_ref().ok_or_else(|| {
            ApiError::Forbidden("You are not a member of an active workspace.".into())
        })
    }
}

#[derive(Debug, Clone)]
pub struct SessionCookie {
    pub value: String,
    pub max_age_seconds: i64,
}

pub async fn hash_password(password: String) -> Result<String, ApiError> {
    tokio::task::spawn_blocking(move || {
        use argon2::password_hash::{rand_core::OsRng as ArgonOsRng, PasswordHasher, SaltString};
        use argon2::Argon2;
        let salt = SaltString::generate(&mut ArgonOsRng);
        Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map(|h| h.to_string())
            .map_err(|e| anyhow::anyhow!("password hashing failed: {e}"))
    })
    .await
    .map_err(ApiError::internal)?
    .map_err(ApiError::internal)
}

pub async fn verify_password(password: String, hash: String) -> Result<bool, ApiError> {
    tokio::task::spawn_blocking(move || {
        use argon2::password_hash::{PasswordHash, PasswordVerifier};
        use argon2::Argon2;
        let parsed = PasswordHash::new(&hash)
            .map_err(|e| anyhow::anyhow!("stored password hash is invalid: {e}"))?;
        Ok::<bool, anyhow::Error>(
            Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok(),
        )
    })
    .await
    .map_err(ApiError::internal)?
    .map_err(ApiError::internal)
}

pub fn new_session_token() -> String {
    use base64::Engine;
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

pub fn sha256_hex(value: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(value.as_bytes());
    hex::encode(hasher.finalize())
}

pub async fn create_session(
    pool: &PgPool,
    user_id: Uuid,
    user_agent: Option<&str>,
    ttl_hours: i64,
) -> Result<SessionCookie, ApiError> {
    let token = new_session_token();
    let token_hash = sha256_hex(&token);
    let expires = Utc::now() + chrono::Duration::hours(ttl_hours);
    sqlx::query(
        "INSERT INTO sessions (id, user_id, token_hash, user_agent, expires_at)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(&token_hash)
    .bind(user_agent.map(|s| s.chars().take(300).collect::<String>()))
    .bind(expires)
    .execute(pool)
    .await?;
    Ok(SessionCookie {
        value: token,
        max_age_seconds: ttl_hours * 3600,
    })
}

pub async fn revoke_session(pool: &PgPool, token: &str) -> Result<(), ApiError> {
    sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
        .bind(sha256_hex(token))
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn revoke_all_sessions(pool: &PgPool, user_id: Uuid) -> Result<(), ApiError> {
    sqlx::query("DELETE FROM sessions WHERE user_id = $1")
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub fn session_cookie_header(config: &Config, cookie: &SessionCookie) -> String {
    format!(
        "{SESSION_COOKIE}={}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}{}",
        cookie.value,
        cookie.max_age_seconds,
        if config.cookie_secure { "; Secure" } else { "" }
    )
}

pub fn clear_session_cookie_header(config: &Config) -> String {
    format!(
        "{SESSION_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{}",
        if config.cookie_secure { "; Secure" } else { "" }
    )
}

pub fn workspace_cookie_header(config: &Config, workspace_id: Uuid) -> String {
    format!(
        "{WORKSPACE_COOKIE}={}; Path=/; HttpOnly; SameSite=Lax; Max-Age=31536000{}",
        workspace_id,
        if config.cookie_secure { "; Secure" } else { "" }
    )
}

pub fn clear_workspace_cookie_header(config: &Config) -> String {
    format!(
        "{WORKSPACE_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{}",
        if config.cookie_secure { "; Secure" } else { "" }
    )
}

pub fn parse_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    let header = headers.get(axum::http::header::COOKIE)?.to_str().ok()?;
    for part in header.split(';') {
        let (key, value) = part.trim().split_once('=')?;
        if key == name {
            return Some(value.to_string());
        }
    }
    None
}

async fn load_context(
    state: &AppState,
    headers: &HeaderMap,
    bearer: Option<String>,
) -> Result<AuthContext, ApiError> {
    let token = bearer.or_else(|| parse_cookie(headers, SESSION_COOKIE));
    let token = token.ok_or_else(|| ApiError::Unauthorized("Sign in to continue.".into()))?;
    let token_hash = sha256_hex(&token);

    let user_row = sqlx::query(
        "SELECT u.id, u.email, u.display_name
         FROM sessions s JOIN users u ON u.id = s.user_id
         WHERE s.token_hash = $1 AND s.expires_at > now()",
    )
    .bind(&token_hash)
    .fetch_optional(&state.pool)
    .await?;

    let Some(row) = user_row else {
        return Err(ApiError::Unauthorized(
            "Your session has expired. Sign in again.".into(),
        ));
    };
    let user = AuthUser {
        id: row.get("id"),
        email: row.get("email"),
        display_name: row.get("display_name"),
    };

    let rows = sqlx::query(
        "SELECT w.id, w.name, w.is_demo, m.role
         FROM workspace_members m JOIN workspaces w ON w.id = m.workspace_id
         WHERE m.user_id = $1
         ORDER BY m.created_at ASC",
    )
    .bind(user.id)
    .fetch_all(&state.pool)
    .await?;

    let memberships: Vec<Membership> = rows
        .into_iter()
        .filter_map(|r| {
            let role: String = r.get("role");
            let role = papertrail_core::models::WorkspaceRole::parse(&role).ok()?;
            Some(Membership {
                workspace_id: r.get("id"),
                workspace_name: r.get("name"),
                role,
                is_demo: r.get("is_demo"),
            })
        })
        .collect();

    if memberships.is_empty() {
        return Err(ApiError::Forbidden(
            "Your account has no workspace membership.".into(),
        ));
    }

    // A client-supplied workspace is only a *selection*, never authorization.
    // Membership is always verified against the database.
    //
    // An explicit `x-workspace-id` header is a deliberate client selection and
    // must resolve to a membership. The `pt_workspace` cookie is a convenience
    // cache: it can outlive a membership change, so an unknown or malformed
    // cookie falls back to the first membership instead of failing every page
    // with a 403.
    let header_selection = headers
        .get("x-workspace-id")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let workspace = if let Some(raw) = header_selection {
        let id = Uuid::parse_str(raw.trim())
            .map_err(|_| ApiError::BadRequest("Invalid workspace selection.".into()))?;
        Some(
            memberships
                .iter()
                .find(|m| m.workspace_id == id)
                .cloned()
                .ok_or_else(|| {
                    ApiError::Forbidden("You do not have access to that workspace.".into())
                })?,
        )
    } else {
        let cookie_selection = parse_cookie(headers, WORKSPACE_COOKIE);
        let selected = cookie_selection
            .as_deref()
            .and_then(|raw| Uuid::parse_str(raw.trim()).ok())
            .and_then(|id| memberships.iter().find(|m| m.workspace_id == id).cloned());
        if selected.is_none() && cookie_selection.is_some() {
            tracing::debug!("ignoring stale workspace cookie; falling back to first membership");
        }
        selected.or_else(|| memberships.first().cloned())
    };

    Ok(AuthContext {
        user,
        memberships,
        workspace,
        session_token: Some(token),
    })
}

impl FromRequestParts<Arc<AppState>> for AuthContext {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        let bearer = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .map(str::to_string);
        load_context(state, &parts.headers, bearer).await
    }
}

pub struct PasswordReset {
    pub token: String,
    pub expires_at: DateTime<Utc>,
}

pub async fn create_password_reset(
    pool: &PgPool,
    email: &str,
) -> Result<Option<PasswordReset>, ApiError> {
    let user_id: Option<Uuid> = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(email.to_lowercase())
        .fetch_optional(pool)
        .await?;
    // Always behave the same for unknown emails to avoid account enumeration.
    let Some(user_id) = user_id else {
        return Ok(None);
    };
    let token = new_session_token();
    let token_hash = sha256_hex(&token);
    let expires_at = Utc::now() + chrono::Duration::minutes(30);
    sqlx::query(
        "INSERT INTO password_reset_tokens (id, user_id, token_hash, expires_at)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(&token_hash)
    .bind(expires_at)
    .execute(pool)
    .await?;
    Ok(Some(PasswordReset { token, expires_at }))
}

pub async fn consume_password_reset(
    pool: &PgPool,
    token: &str,
    new_password: &str,
) -> Result<bool, ApiError> {
    let token_hash = sha256_hex(token);
    let row = sqlx::query(
        "SELECT id, user_id FROM password_reset_tokens
         WHERE token_hash = $1 AND used_at IS NULL AND expires_at > now()",
    )
    .bind(&token_hash)
    .fetch_optional(pool)
    .await?;
    let Some(row) = row else { return Ok(false) };
    let reset_id: Uuid = row.get("id");
    let user_id: Uuid = row.get("user_id");
    let hash = hash_password(new_password.to_string()).await?;

    let mut tx = pool.begin().await?;
    let updated = sqlx::query(
        "UPDATE password_reset_tokens SET used_at = now()
         WHERE id = $1 AND used_at IS NULL",
    )
    .bind(reset_id)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() != 1 {
        tx.rollback().await.ok();
        return Ok(false);
    }
    sqlx::query("UPDATE users SET password_hash = $1, updated_at = now() WHERE id = $2")
        .bind(hash)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(true)
}

pub fn validate_email(email: &str) -> bool {
    let email = email.trim();
    if email.len() > 254 || email.len() < 5 || email.matches('@').count() != 1 {
        return false;
    }
    let (local, domain) = email.split_once('@').unwrap();
    !local.is_empty()
        && !domain.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !email.chars().any(|c| c.is_whitespace() || c.is_control())
}

pub fn validate_password(password: &str) -> Vec<crate::error::FieldError> {
    let mut errors = Vec::new();
    if password.chars().count() < 10 {
        errors.push(crate::error::FieldError::new(
            "password",
            "Use at least 10 characters.",
        ));
    }
    if password.len() > 200 {
        errors.push(crate::error::FieldError::new(
            "password",
            "Password is too long.",
        ));
    }
    if !password.chars().any(|c| c.is_alphabetic()) || !password.chars().any(|c| c.is_ascii_digit())
    {
        errors.push(crate::error::FieldError::new(
            "password",
            "Include at least one letter and one number.",
        ));
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn email_validation() {
        assert!(validate_email("a@example.com"));
        assert!(!validate_email("a@example"));
        assert!(!validate_email("a b@example.com"));
        assert!(!validate_email("@example.com"));
        assert!(!validate_email("a@@example.com"));
    }

    #[test]
    fn password_policy() {
        assert!(validate_password("short")
            .iter()
            .any(|e| e.field == "password"));
        assert!(validate_password("allletterslong")
            .iter()
            .any(|e| e.message.contains("number")));
        assert!(validate_password("correct horse 42").is_empty());
    }

    #[test]
    fn cookie_parsing() {
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::COOKIE,
            HeaderValue::from_static("a=1; pt_session=abc; b=2"),
        );
        assert_eq!(parse_cookie(&headers, "pt_session").as_deref(), Some("abc"));
        assert!(parse_cookie(&headers, "missing").is_none());
    }

    #[tokio::test]
    async fn password_hash_roundtrip() {
        let hash = hash_password("a-long-password-42".into()).await.unwrap();
        assert!(!hash.contains("a-long-password-42"));
        assert!(verify_password("a-long-password-42".into(), hash.clone())
            .await
            .unwrap());
        assert!(!verify_password("wrong-password-42".into(), hash)
            .await
            .unwrap());
    }

    #[test]
    fn tokens_are_random_and_hashed() {
        let a = new_session_token();
        let b = new_session_token();
        assert_ne!(a, b);
        assert_eq!(sha256_hex(&a).len(), 64);
        assert_ne!(sha256_hex(&a), a);
    }
}
