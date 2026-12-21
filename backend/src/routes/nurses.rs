use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    AppState,
    audit::{self, Action, Target},
    auth::CurrentNurse,
    error::{ApiError, ErrorBody},
    extract::{ApiJson, PathId},
    validate,
};

#[derive(Serialize, FromRow, ToSchema)]
pub struct Nurse {
    pub id: Uuid,
    pub first_name: String,
    pub last_name: String,
    /// E.164 format.
    #[schema(example = "+33199000001")]
    pub phone_number: Option<String>,
    pub email: String,
    #[sqlx(flatten)]
    pub location: Location,
}

/// The nurse's practice or base address.
#[derive(Serialize, Deserialize, FromRow, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Location {
    pub street: Option<String>,
    pub postal_code: Option<String>,
    pub city: Option<String>,
    pub country: Option<String>,
}

/// Fields left out stay as they are. The email is the sign-in identity, so it
/// cannot be changed here.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateNurse {
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    /// `null` removes the number; leaving it out keeps it.
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<String>)]
    pub phone_number: Option<Option<String>>,
    /// Replaces the whole address.
    pub location: Option<Location>,
}

/// Tells a field sent as `null` apart from one left out.
fn present<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::deserialize(deserializer).map(Some)
}

impl UpdateNurse {
    fn validate(&self) -> Result<(), ApiError> {
        let name_ok = |name: &Option<String>| {
            name.as_ref()
                .is_none_or(|name| (1..=100).contains(&name.trim().chars().count()))
        };
        if !name_ok(&self.first_name) || !name_ok(&self.last_name) {
            return Err(ApiError::Validation(
                "First and last names must be 1 to 100 characters.",
            ));
        }
        validate::phone(self.phone_number.as_ref().and_then(Option::as_deref))?;
        let address_ok = self.location.as_ref().is_none_or(|location| {
            [
                &location.street,
                &location.postal_code,
                &location.city,
                &location.country,
            ]
            .into_iter()
            .flatten()
            .all(|line| line.chars().count() <= 200)
        });
        if !address_ok {
            return Err(ApiError::Validation(
                "Each address line must be 200 characters or fewer.",
            ));
        }
        Ok(())
    }
}

/// The signed-in nurse's profile.
#[utoipa::path(get, path = "/v1/me", tag = "nurses", security(("session" = [])),
    responses((status = 200, body = Nurse), (status = 401, body = ErrorBody)))]
pub async fn me(
    State(state): State<AppState>,
    nurse: CurrentNurse,
) -> Result<Json<Nurse>, ApiError> {
    find_visible(&state, &nurse, nurse.id).await.map(Json)
}

/// Change the signed-in nurse's profile.
#[utoipa::path(patch, path = "/v1/me", tag = "nurses", security(("session" = [])),
    request_body = UpdateNurse,
    responses(
        (status = 200, body = Nurse),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 422, body = ErrorBody),
    ))]
pub async fn update_me(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    ApiJson(update): ApiJson<UpdateNurse>,
) -> Result<Json<Nurse>, ApiError> {
    update.validate()?;
    let replaces_location = update.location.is_some();
    let location = update.location.unwrap_or(Location {
        street: None,
        postal_code: None,
        city: None,
        country: None,
    });
    let mut transaction = state.pool.begin().await?;
    let updated = sqlx::query_as(
        "UPDATE nurses SET
            first_name = COALESCE(trim($2), first_name),
            last_name = COALESCE(trim($3), last_name),
            phone_number = CASE WHEN $10 THEN $4 ELSE phone_number END,
            street = CASE WHEN $5 THEN $6 ELSE street END,
            postal_code = CASE WHEN $5 THEN $7 ELSE postal_code END,
            city = CASE WHEN $5 THEN $8 ELSE city END,
            country = CASE WHEN $5 THEN $9 ELSE country END,
            updated_at = now(),
            updated_by = $1
         WHERE id = $1
         RETURNING id, first_name, last_name, phone_number, email,
                   street, postal_code, city, country",
    )
    .bind(nurse.id)
    .bind(update.first_name)
    .bind(update.last_name)
    .bind(update.phone_number.clone().flatten())
    .bind(replaces_location)
    .bind(location.street)
    .bind(location.postal_code)
    .bind(location.city)
    .bind(location.country)
    .bind(update.phone_number.is_some())
    .fetch_one(&mut *transaction)
    .await?;
    audit::record(
        &mut transaction,
        &nurse,
        Action::Update,
        Target::Nurse(nurse.id),
    )
    .await?;
    transaction.commit().await?;
    Ok(Json(updated))
}

/// Delete the signed-in nurse's account.
///
/// Refused while the nurse still has planned cares, or is the only nurse of a
/// practice that has patients, so no patient is left without care. The care
/// record stays complete: entries the nurse wrote keep their id, shown as a
/// former nurse, but their name, contact details and sign-in are erased and
/// they leave every practice.
#[utoipa::path(delete, path = "/v1/me", tag = "nurses", security(("session" = [])),
    responses(
        (status = 204, description = "The account is deleted and signed out."),
        (status = 401, body = ErrorBody),
        (status = 409, body = ErrorBody,
            description = "Code `planned_cares_remain` or `only_nurse_of_practice`."),
    ))]
pub async fn delete_me(
    State(state): State<AppState>,
    nurse: CurrentNurse,
) -> Result<StatusCode, ApiError> {
    let mut transaction = state.pool.begin().await?;
    let (planned_cares, sole_nurse): (bool, bool) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM cares
                        WHERE nurse_id = $1 AND status = 'planned' AND ends_at > now()),
                EXISTS (SELECT 1 FROM group_members m
                        WHERE m.nurse_id = $1
                          AND NOT EXISTS (SELECT 1 FROM group_members other
                                          WHERE other.group_id = m.group_id
                                            AND other.nurse_id <> $1)
                          AND EXISTS (SELECT 1 FROM patients p
                                      WHERE p.group_id = m.group_id AND p.archived_at IS NULL))
         FROM nurses WHERE id = $1 FOR UPDATE",
    )
    .bind(nurse.id)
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
            message: "You are the only nurse of a practice with patients. Add a nurse or archive the patients first.",
        });
    }
    sqlx::query(
        "UPDATE nurses SET first_name = 'Former', last_name = 'nurse',
                email = 'deleted-' || id || '@deleted.invalid', phone_number = NULL,
                street = NULL, postal_code = NULL, city = NULL, country = NULL,
                deleted_at = now(), updated_at = now(), updated_by = $1
         WHERE id = $1",
    )
    .bind(nurse.id)
    .execute(&mut *transaction)
    .await?;
    for statement in [
        "DELETE FROM demo_credentials WHERE nurse_id = $1",
        "DELETE FROM sessions WHERE nurse_id = $1",
        "DELETE FROM group_members WHERE nurse_id = $1",
    ] {
        sqlx::query(statement)
            .bind(nurse.id)
            .execute(&mut *transaction)
            .await?;
    }
    audit::record(
        &mut transaction,
        &nurse,
        Action::Delete,
        Target::Nurse(nurse.id),
    )
    .await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The signed-in nurse and everyone who shares a group with them.
#[utoipa::path(get, path = "/v1/nurses", tag = "nurses", security(("session" = [])),
    responses((status = 200, body = Vec<Nurse>), (status = 401, body = ErrorBody)))]
pub async fn list(
    State(state): State<AppState>,
    nurse: CurrentNurse,
) -> Result<Json<Vec<Nurse>>, ApiError> {
    let nurses = visible(&state, &nurse, None).await?;
    Ok(Json(nurses))
}

/// One nurse, if they share a group with the signed-in nurse.
#[utoipa::path(get, path = "/v1/nurses/{id}", tag = "nurses", security(("session" = [])),
    params(("id" = Uuid, Path)),
    responses(
        (status = 200, body = Nurse),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn show(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(id): PathId,
) -> Result<Json<Nurse>, ApiError> {
    find_visible(&state, &nurse, id).await.map(Json)
}

async fn find_visible(
    state: &AppState,
    viewer: &CurrentNurse,
    id: Uuid,
) -> Result<Nurse, ApiError> {
    visible(state, viewer, Some(id))
        .await?
        .pop()
        .ok_or(ApiError::NotFound)
}

/// The single place that decides which nurses a nurse may see.
async fn visible(
    state: &AppState,
    viewer: &CurrentNurse,
    only: Option<Uuid>,
) -> Result<Vec<Nurse>, ApiError> {
    let nurses = sqlx::query_as(
        "SELECT id, first_name, last_name, phone_number, email,
                street, postal_code, city, country
         FROM nurses n
         WHERE ($2::uuid IS NULL OR n.id = $2)
           AND (n.id = $1 OR EXISTS (
                SELECT 1 FROM group_members mine
                JOIN group_members theirs ON theirs.group_id = mine.group_id
                WHERE mine.nurse_id = $1 AND theirs.nurse_id = n.id))
         ORDER BY last_name, first_name, id",
    )
    .bind(viewer.id)
    .bind(only)
    .fetch_all(&state.pool)
    .await?;
    Ok(nurses)
}
