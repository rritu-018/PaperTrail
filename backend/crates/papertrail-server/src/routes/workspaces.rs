use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, patch};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use papertrail_core::models::WorkspaceRole;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::Row;
use uuid::Uuid;

use crate::auth::AuthContext;
use crate::error::{ApiError, ApiResult, FieldError};
use crate::routes::auth::{enforce, me_response};
use crate::routes::require_manage;
use crate::services::{audit, seed};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/workspaces", get(list_workspaces).post(create_workspace))
        .route("/workspaces/members", get(list_members))
        .route(
            "/workspaces/members/{user_id}",
            patch(update_member).delete(remove_member),
        )
}

async fn list_workspaces(ctx: AuthContext) -> ApiResult<Json<crate::routes::auth::MeResponse>> {
    Ok(Json(me_response(&ctx)))
}

#[derive(Deserialize)]
pub struct CreateWorkspaceRequest {
    pub name: String,
}

async fn create_workspace(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
    Json(body): Json<CreateWorkspaceRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    enforce(
        &state.limiter,
        &format!("workspace-create:{}", ctx.user.id),
        10,
        3600,
    )?;
    let name = body.name.trim();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(ApiError::Validation(vec![FieldError::new(
            "name",
            "Use a workspace name between 1 and 120 characters.",
        )]));
    }
    let workspace_id = seed::create_workspace(&state.pool, ctx.user.id, name).await?;
    let memberships = super::auth::load_memberships(&state, ctx.user.id).await?;
    Ok(Json(json!({
        "workspace_id": workspace_id,
        "memberships": memberships.iter().map(|m| crate::routes::auth::MembershipDto {
            workspace_id: m.workspace_id,
            workspace_name: m.workspace_name.clone(),
            role: m.role.as_str().to_string(),
            is_demo: m.is_demo,
        }).collect::<Vec<_>>(),
    })))
}

#[derive(Serialize)]
pub struct MemberDto {
    pub user_id: Uuid,
    pub email: String,
    pub display_name: String,
    pub role: String,
    pub joined_at: DateTime<Utc>,
    pub documents_uploaded: i64,
}

async fn list_members(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
) -> ApiResult<Json<Vec<MemberDto>>> {
    let workspace = crate::routes::require_workspace(&ctx)?;
    let rows = sqlx::query(
        "SELECT u.id, u.email, u.display_name, m.role, m.created_at,
                (SELECT count(*) FROM documents d WHERE d.workspace_id = m.workspace_id AND d.uploaded_by = u.id) AS uploads
         FROM workspace_members m JOIN users u ON u.id = m.user_id
         WHERE m.workspace_id = $1
         ORDER BY CASE m.role WHEN 'owner' THEN 0 WHEN 'admin' THEN 1 WHEN 'member' THEN 2 ELSE 3 END, u.display_name",
    )
    .bind(workspace.workspace_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|r| MemberDto {
                user_id: r.get("id"),
                email: r.get("email"),
                display_name: r.get("display_name"),
                role: r.get("role"),
                joined_at: r.get("created_at"),
                documents_uploaded: r.get("uploads"),
            })
            .collect(),
    ))
}

#[derive(Deserialize)]
pub struct UpdateMemberRequest {
    pub role: String,
}

async fn update_member(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
    Path(user_id): Path<Uuid>,
    Json(body): Json<UpdateMemberRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    require_manage(&ctx)?;
    let workspace = crate::routes::require_workspace(&ctx)?;
    if user_id == ctx.user.id {
        return Err(ApiError::BadRequest(
            "You cannot change your own role.".into(),
        ));
    }
    let new_role = WorkspaceRole::parse(&body.role)
        .map_err(|_| ApiError::BadRequest("Invalid role.".into()))?;
    if new_role == WorkspaceRole::Owner {
        return Err(ApiError::Forbidden(
            "Ownership transfer is not supported. Contact the workspace owner.".into(),
        ));
    }
    let row =
        sqlx::query("SELECT role FROM workspace_members WHERE workspace_id = $1 AND user_id = $2")
            .bind(workspace.workspace_id)
            .bind(user_id)
            .fetch_optional(&state.pool)
            .await?
            .ok_or_else(|| ApiError::NotFound("Member not found.".into()))?;
    let target_role: String = row.get("role");
    if target_role == "owner" {
        return Err(ApiError::Forbidden(
            "The workspace owner's role cannot be changed.".into(),
        ));
    }
    if workspace.role == WorkspaceRole::Admin && target_role == "admin" {
        return Err(ApiError::Forbidden(
            "Only the owner can change another admin.".into(),
        ));
    }
    sqlx::query("UPDATE workspace_members SET role = $1 WHERE workspace_id = $2 AND user_id = $3")
        .bind(new_role.as_str())
        .bind(workspace.workspace_id)
        .bind(user_id)
        .execute(&state.pool)
        .await?;
    audit::record(
        &state.pool,
        workspace.workspace_id,
        Some(ctx.user.id),
        "member",
        Some(user_id),
        "member.role_changed",
        json!({"from": target_role, "to": new_role.as_str()}),
    )
    .await?;
    Ok(Json(json!({"user_id": user_id, "role": new_role.as_str()})))
}

async fn remove_member(
    State(state): State<Arc<AppState>>,
    ctx: AuthContext,
    Path(user_id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    require_manage(&ctx)?;
    let workspace = crate::routes::require_workspace(&ctx)?;
    if user_id == ctx.user.id {
        return Err(ApiError::BadRequest(
            "You cannot remove yourself from the workspace.".into(),
        ));
    }
    let row =
        sqlx::query("SELECT role FROM workspace_members WHERE workspace_id = $1 AND user_id = $2")
            .bind(workspace.workspace_id)
            .bind(user_id)
            .fetch_optional(&state.pool)
            .await?
            .ok_or_else(|| ApiError::NotFound("Member not found.".into()))?;
    let target_role: String = row.get("role");
    if target_role == "owner" {
        return Err(ApiError::Forbidden(
            "The workspace owner cannot be removed.".into(),
        ));
    }
    if workspace.role == WorkspaceRole::Admin && target_role == "admin" {
        return Err(ApiError::Forbidden(
            "Only the owner can remove another admin.".into(),
        ));
    }
    let mut tx = state.pool.begin().await?;
    sqlx::query("DELETE FROM workspace_members WHERE workspace_id = $1 AND user_id = $2")
        .bind(workspace.workspace_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut *tx,
        workspace.workspace_id,
        Some(ctx.user.id),
        "member",
        Some(user_id),
        "member.removed",
        json!({"role": target_role}),
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
