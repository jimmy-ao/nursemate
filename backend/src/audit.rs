//! Append-only record of who accessed or changed what. Never holds field values.

use sqlx::PgConnection;
use uuid::Uuid;

use crate::{auth::CurrentNurse, error::ApiError};

#[derive(Clone, Copy, Debug)]
pub enum Action {
    SignIn,
    SignOut,
    Update,
}

impl Action {
    fn as_str(self) -> &'static str {
        match self {
            Self::SignIn => "sign_in",
            Self::SignOut => "sign_out",
            Self::Update => "update",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Entity {
    Nurse,
}

impl Entity {
    fn as_str(self) -> &'static str {
        match self {
            Self::Nurse => "nurse",
        }
    }
}

/// Pass the transaction that makes the change, so neither is saved without the other.
pub async fn record(
    connection: &mut PgConnection,
    actor: &CurrentNurse,
    action: Action,
    entity: Entity,
    entity_id: Uuid,
) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO audit_log (actor_nurse_id, action, entity_type, entity_id, request_id)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(actor.id)
    .bind(action.as_str())
    .bind(entity.as_str())
    .bind(entity_id)
    .bind(actor.request_id)
    .execute(connection)
    .await?;
    Ok(())
}
