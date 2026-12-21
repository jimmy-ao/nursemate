//! Practices: the groups of nurses who share patients. There are no admins:
//! any member can invite a colleague, and each nurse can leave.

use argon2::password_hash::rand_core::{OsRng, RngCore};
use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    AppState,
    audit::{self, Action, Target},
    auth::{CurrentNurse, sha256},
    error::{ApiError, ErrorBody},
    extract::{ApiJson, PathId, PathIds},
    validate,
};

/// Nurses who share patients.
#[derive(Serialize, FromRow, ToSchema)]
pub struct Group {
    pub id: Uuid,
    pub name: String,
    pub member_ids: Vec<Uuid>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewGroup {
    /// For example the practice's name or town.
    pub name: String,
}

/// A one-time code for a colleague to join the practice. It is shown once:
/// only its hash is kept.
#[derive(Serialize, ToSchema)]
pub struct Invite {
    #[schema(example = "K7MQP-2XWHD")]
    pub code: String,
    #[serde(with = "time::serde::rfc3339")]
    pub expires_at: OffsetDateTime,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct GroupChanges {
    pub name: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Acceptance {
    pub code: String,
}

const INVITE_HOURS: i32 = 48;
const MAX_ACTIVE_INVITES: i64 = 10;
const MAX_FAILURES: i64 = 5;
/// No 0, O, 1, I or L, which are easy to misread.
const ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";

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

/// Start a practice. The signed-in nurse is its first member.
#[utoipa::path(post, path = "/v1/groups", tag = "groups", security(("session" = [])),
    request_body = NewGroup,
    responses(
        (status = 201, body = Group),
        (status = 401, body = ErrorBody),
        (status = 422, body = ErrorBody),
    ))]
pub async fn create(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    ApiJson(group): ApiJson<NewGroup>,
) -> Result<(StatusCode, Json<Group>), ApiError> {
    validate::required(&group.name, 200, "Give the practice a name.")?;
    let mut transaction = state.pool.begin().await?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO practice_groups (name, created_by, updated_by)
         VALUES (trim($2), $1, $1) RETURNING id",
    )
    .bind(nurse.id)
    .bind(&group.name)
    .fetch_one(&mut *transaction)
    .await?;
    sqlx::query("INSERT INTO group_members (group_id, nurse_id) VALUES ($1, $2)")
        .bind(id)
        .bind(nurse.id)
        .execute(&mut *transaction)
        .await?;
    audit::record(&mut transaction, &nurse, Action::Create, Target::Group(id)).await?;
    let created = find(&mut transaction, id).await?;
    transaction.commit().await?;
    Ok((StatusCode::CREATED, Json(created)))
}

/// Rename a practice. Any member can.
#[utoipa::path(patch, path = "/v1/groups/{id}", tag = "groups",
    security(("session" = [])), params(("id" = Uuid, Path)),
    request_body = GroupChanges,
    responses(
        (status = 200, body = Group),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 422, body = ErrorBody),
    ))]
pub async fn update(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(group_id): PathId,
    ApiJson(changes): ApiJson<GroupChanges>,
) -> Result<Json<Group>, ApiError> {
    validate::required(&changes.name, 200, "Give the practice a name.")?;
    let mut transaction = state.pool.begin().await?;
    lock_membership(&mut transaction, &nurse, group_id).await?;
    sqlx::query(
        "UPDATE practice_groups SET name = trim($3), updated_at = now(), updated_by = $1
         WHERE id = $2",
    )
    .bind(nurse.id)
    .bind(group_id)
    .bind(&changes.name)
    .execute(&mut *transaction)
    .await?;
    audit::record(
        &mut transaction,
        &nurse,
        Action::Update,
        Target::Group(group_id),
    )
    .await?;
    let group = find(&mut transaction, group_id).await?;
    transaction.commit().await?;
    Ok(Json(group))
}

/// A code a colleague can use once, within 48 hours, to join the practice.
#[utoipa::path(post, path = "/v1/groups/{id}/invites", tag = "groups",
    security(("session" = [])), params(("id" = Uuid, Path)),
    responses(
        (status = 201, body = Invite),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody, description = "Code `too_many_invites`."),
    ))]
pub async fn invite(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(group_id): PathId,
) -> Result<(StatusCode, Json<Invite>), ApiError> {
    let mut transaction = state.pool.begin().await?;
    lock_membership(&mut transaction, &nurse, group_id).await?;
    let active: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM practice_invites
         WHERE group_id = $1 AND used_at IS NULL AND expires_at > now()",
    )
    .bind(group_id)
    .fetch_one(&mut *transaction)
    .await?;
    if active >= MAX_ACTIVE_INVITES {
        return Err(ApiError::Refused {
            code: "too_many_invites",
            message: "This practice has too many unused codes. Wait for some to expire.",
        });
    }
    let code = new_code();
    let (id, expires_at): (Uuid, OffsetDateTime) = sqlx::query_as(
        "INSERT INTO practice_invites (group_id, code_sha256, created_by, expires_at)
         VALUES ($2, $3, $1, now() + make_interval(hours => $4))
         RETURNING id, expires_at",
    )
    .bind(nurse.id)
    .bind(group_id)
    .bind(sha256(&normalize(&code)))
    .bind(INVITE_HOURS)
    .fetch_one(&mut *transaction)
    .await?;
    audit::record(&mut transaction, &nurse, Action::Create, Target::Invite(id)).await?;
    transaction.commit().await?;
    Ok((StatusCode::CREATED, Json(Invite { code, expires_at })))
}

/// Join a practice with a colleague's code.
#[utoipa::path(post, path = "/v1/invites/accept", tag = "groups", security(("session" = [])),
    request_body = Acceptance,
    responses(
        (status = 200, body = Group),
        (status = 401, body = ErrorBody),
        (status = 409, body = ErrorBody, description = "Code `already_member`."),
        (status = 422, body = ErrorBody, description = "The code is wrong, used or expired."),
        (status = 429, body = ErrorBody),
    ))]
pub async fn accept(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    ApiJson(acceptance): ApiJson<Acceptance>,
) -> Result<Json<Group>, ApiError> {
    let failures: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM join_failures
         WHERE nurse_id = $1 AND failed_at > now() - interval '15 minutes'",
    )
    .bind(nurse.id)
    .fetch_one(&state.pool)
    .await?;
    if failures >= MAX_FAILURES {
        return Err(ApiError::TooManyAttempts);
    }
    let mut transaction = state.pool.begin().await?;
    let invite: Option<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT id, group_id FROM practice_invites
         WHERE code_sha256 = $1 AND used_at IS NULL AND expires_at > now()
         FOR UPDATE",
    )
    .bind(sha256(&normalize(&acceptance.code)))
    .fetch_optional(&mut *transaction)
    .await?;
    let Some((invite_id, group_id)) = invite else {
        transaction.rollback().await?;
        sqlx::query("INSERT INTO join_failures (nurse_id) VALUES ($1)")
            .bind(nurse.id)
            .execute(&state.pool)
            .await?;
        return Err(ApiError::Validation(
            "This code is not valid, was already used, or has expired.",
        ));
    };
    let joined = sqlx::query(
        "INSERT INTO group_members (group_id, nurse_id) VALUES ($1, $2)
         ON CONFLICT DO NOTHING",
    )
    .bind(group_id)
    .bind(nurse.id)
    .execute(&mut *transaction)
    .await?
    .rows_affected();
    if joined == 0 {
        // The code stays usable for the colleague it was meant for.
        return Err(ApiError::Refused {
            code: "already_member",
            message: "You are already a member of this practice.",
        });
    }
    sqlx::query("UPDATE practice_invites SET used_at = now(), used_by = $2 WHERE id = $1")
        .bind(invite_id)
        .bind(nurse.id)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("DELETE FROM join_failures WHERE nurse_id = $1")
        .bind(nurse.id)
        .execute(&mut *transaction)
        .await?;
    audit::record(
        &mut transaction,
        &nurse,
        Action::Join,
        Target::Group(group_id),
    )
    .await?;
    let group = find(&mut transaction, group_id).await?;
    transaction.commit().await?;
    Ok(Json(group))
}

/// Leave a practice. Refused while the nurse has planned cares for its
/// patients, or is its only nurse while it has patients.
#[utoipa::path(post, path = "/v1/groups/{id}/leave", tag = "groups",
    security(("session" = [])), params(("id" = Uuid, Path)),
    responses(
        (status = 204, description = "No longer a member."),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody,
            description = "Code `planned_cares_remain` or `only_nurse_of_practice`."),
    ))]
pub async fn leave(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(group_id): PathId,
) -> Result<StatusCode, ApiError> {
    let mut transaction = state.pool.begin().await?;
    lock_membership(&mut transaction, &nurse, group_id).await?;
    let (planned_cares, sole_nurse): (bool, bool) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM cares c JOIN patients p ON p.id = c.patient_id
                        WHERE c.nurse_id = $1 AND p.group_id = $2
                          AND c.status = 'planned' AND c.ends_at > now()),
                NOT EXISTS (SELECT 1 FROM group_members WHERE group_id = $2 AND nurse_id <> $1)
                AND EXISTS (SELECT 1 FROM patients WHERE group_id = $2 AND archived_at IS NULL)",
    )
    .bind(nurse.id)
    .bind(group_id)
    .fetch_one(&mut *transaction)
    .await?;
    if planned_cares {
        return Err(ApiError::Refused {
            code: "planned_cares_remain",
            message: "Give your planned cares to another nurse, or cancel them, first.",
        });
    }
    if sole_nurse {
        return Err(ApiError::Refused {
            code: "only_nurse_of_practice",
            message: "You are the only nurse of this practice. Add a nurse or archive its patients first.",
        });
    }
    sqlx::query("DELETE FROM group_members WHERE group_id = $1 AND nurse_id = $2")
        .bind(group_id)
        .bind(nurse.id)
        .execute(&mut *transaction)
        .await?;
    audit::record(
        &mut transaction,
        &nurse,
        Action::Leave,
        Target::Group(group_id),
    )
    .await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Take another nurse out of the practice, for example one who has stopped
/// working with it. Any member can; refused while that nurse has planned
/// cares for its patients, so none is left without a nurse.
#[utoipa::path(delete, path = "/v1/groups/{id}/members/{nurse_id}", tag = "groups",
    security(("session" = [])), params(("id" = Uuid, Path), ("nurse_id" = Uuid, Path)),
    responses(
        (status = 204, description = "No longer a member."),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody, description = "Not a practice of yours, or not a member of it."),
        (status = 409, body = ErrorBody, description = "Code `nurse_has_planned_cares`."),
        (status = 422, body = ErrorBody, description = "To take yourself out, leave the practice."),
    ))]
pub async fn remove_member(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathIds(group_id, member_id): PathIds,
) -> Result<StatusCode, ApiError> {
    if member_id == nurse.id {
        return Err(ApiError::Validation(
            "To take yourself out, leave the practice.",
        ));
    }
    let mut transaction = state.pool.begin().await?;
    lock_membership(&mut transaction, &nurse, group_id).await?;
    let planned_cares: Option<bool> = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM cares c JOIN patients p ON p.id = c.patient_id
                        WHERE c.nurse_id = m.nurse_id AND p.group_id = m.group_id
                          AND c.status = 'planned' AND c.ends_at > now())
         FROM group_members m WHERE m.group_id = $1 AND m.nurse_id = $2",
    )
    .bind(group_id)
    .bind(member_id)
    .fetch_optional(&mut *transaction)
    .await?;
    match planned_cares {
        None => return Err(ApiError::NotFound),
        Some(true) => {
            return Err(ApiError::Refused {
                code: "nurse_has_planned_cares",
                message: "This nurse still has planned cares here. Give them to another nurse, or cancel them, first.",
            });
        }
        Some(false) => {}
    }
    sqlx::query("DELETE FROM group_members WHERE group_id = $1 AND nurse_id = $2")
        .bind(group_id)
        .bind(member_id)
        .execute(&mut *transaction)
        .await?;
    for target in [Target::Group(group_id), Target::Nurse(member_id)] {
        audit::record(&mut transaction, &nurse, Action::RemoveMember, target).await?;
    }
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Locks the practice for this change, or 404 if the nurse is not a member.
async fn lock_membership(
    connection: &mut PgConnection,
    nurse: &CurrentNurse,
    group_id: Uuid,
) -> Result<(), ApiError> {
    sqlx::query_scalar::<_, Uuid>(
        "SELECT g.id FROM practice_groups g
         JOIN group_members m ON m.group_id = g.id AND m.nurse_id = $1
         WHERE g.id = $2
         FOR UPDATE OF g",
    )
    .bind(nurse.id)
    .bind(group_id)
    .fetch_optional(&mut *connection)
    .await?
    .ok_or(ApiError::NotFound)
    .map(|_| ())
}

async fn find(connection: &mut PgConnection, id: Uuid) -> Result<Group, ApiError> {
    Ok(sqlx::query_as(
        "SELECT g.id, g.name, array_agg(m.nurse_id ORDER BY m.joined_at, m.nurse_id) AS member_ids
         FROM practice_groups g
         JOIN group_members m ON m.group_id = g.id
         WHERE g.id = $1
         GROUP BY g.id",
    )
    .bind(id)
    .fetch_one(&mut *connection)
    .await?)
}

/// Ten characters, shown as two groups of five: about 50 bits.
fn new_code() -> String {
    let mut code = String::with_capacity(11);
    for position in 0..10 {
        if position == 5 {
            code.push('-');
        }
        // Rejection sampling keeps every character equally likely.
        let index = loop {
            let byte = (OsRng.next_u32() & 0xFF) as usize;
            if byte < 248 {
                break byte % ALPHABET.len();
            }
        };
        code.push(char::from(ALPHABET[index]));
    }
    code
}

/// What the nurse typed, without spaces, dashes or case.
fn normalize(code: &str) -> String {
    code.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_uppercase())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_readable_and_typed_forgivingly() {
        let code = new_code();
        assert_eq!(code.len(), 11);
        assert_eq!(code.as_bytes()[5], b'-');
        assert!(
            code.bytes()
                .filter(|byte| *byte != b'-')
                .all(|byte| ALPHABET.contains(&byte))
        );
        assert_ne!(new_code(), code);
        assert_eq!(normalize(" k7mqp 2xwhd "), normalize("K7MQP-2XWHD"));
    }
}
