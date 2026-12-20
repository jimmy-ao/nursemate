use axum::{Json, extract::State};
use serde::Serialize;
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    AppState,
    auth::CurrentNurse,
    error::{ApiError, ErrorBody},
};

/// Nurses who share patients.
#[derive(Serialize, FromRow, ToSchema)]
pub struct Group {
    pub id: Uuid,
    pub name: String,
    pub member_ids: Vec<Uuid>,
}

/// The groups the signed-in nurse belongs to.
#[utoipa::path(get, path = "/v1/groups", tag = "groups", security(("session" = [])),
    responses((status = 200, body = Vec<Group>), (status = 401, body = ErrorBody)))]
pub async fn list(
    State(state): State<AppState>,
    nurse: CurrentNurse,
) -> Result<Json<Vec<Group>>, ApiError> {
    let groups = sqlx::query_as(
        "SELECT g.id, g.name, array_agg(m.nurse_id ORDER BY m.joined_at, m.nurse_id) AS member_ids
         FROM practice_groups g
         JOIN group_members m ON m.group_id = g.id
         WHERE g.id IN (SELECT group_id FROM group_members WHERE nurse_id = $1)
         GROUP BY g.id
         ORDER BY g.name, g.id",
    )
    .bind(nurse.id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(groups))
}
