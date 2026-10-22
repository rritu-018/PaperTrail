use serde_json::Value;
use sqlx::{Executor, Postgres};
use uuid::Uuid;

/// Appends an audit event. Metadata must only contain safe, non-sensitive
/// fields (never document contents, tokens, or credentials).
#[allow(clippy::too_many_arguments)]
pub async fn record<'e, E>(
    executor: E,
    workspace_id: Uuid,
    actor_id: Option<Uuid>,
    entity_type: &str,
    entity_id: Option<Uuid>,
    action: &str,
    metadata: Value,
) -> Result<(), sqlx::Error>
where
    E: Executor<'e, Database = Postgres>,
{
    // Bound metadata size so an audit call cannot be used to store a document.
    let serialized = metadata.to_string();
    let safe_metadata = if serialized.len() > 4096 {
        serde_json::json!({"truncated": true})
    } else {
        metadata
    };
    sqlx::query(
        "INSERT INTO audit_events (id, workspace_id, actor_id, entity_type, entity_id, action, metadata)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(Uuid::new_v4())
    .bind(workspace_id)
    .bind(actor_id)
    .bind(entity_type)
    .bind(entity_id)
    .bind(action)
    .bind(safe_metadata)
    .execute(executor)
    .await?;
    Ok(())
}
