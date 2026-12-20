use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    AppState,
    audit::{self, Action, Entity},
    auth::CurrentNurse,
    error::{ApiError, ErrorBody},
    extract::{ApiJson, PathId},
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
    pub phone_number: Option<String>,
    /// Replaces the whole address.
    pub location: Option<Location>,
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
        if !self.phone_number.as_deref().is_none_or(is_e164) {
            return Err(ApiError::Validation(
                "Enter the phone number in international format, such as +33199000001.",
            ));
        }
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

fn is_e164(phone: &str) -> bool {
    phone.strip_prefix('+').is_some_and(|digits| {
        (7..=15).contains(&digits.len())
            && !digits.starts_with('0')
            && digits.bytes().all(|byte| byte.is_ascii_digit())
    })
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
            phone_number = COALESCE($4, phone_number),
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
    .bind(update.phone_number)
    .bind(replaces_location)
    .bind(location.street)
    .bind(location.postal_code)
    .bind(location.city)
    .bind(location.country)
    .fetch_one(&mut *transaction)
    .await?;
    audit::record(
        &mut transaction,
        &nurse,
        Action::Update,
        Entity::Nurse,
        nurse.id,
    )
    .await?;
    transaction.commit().await?;
    Ok(Json(updated))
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

#[cfg(test)]
mod tests {
    use super::is_e164;

    #[test]
    fn accepts_only_international_phone_numbers() {
        assert!(is_e164("+33199000001"));
        for phone in [
            "0199000001",
            "+0199000001",
            "+331",
            "+33 1 99 00",
            "+3319900000112345",
        ] {
            assert!(!is_e164(phone), "{phone} should be rejected");
        }
    }
}
