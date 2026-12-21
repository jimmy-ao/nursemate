//! Scheduled cares and the calendars built from them.

use std::collections::BTreeSet;

use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection};
use time::{Duration, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::treatments::{TreatmentType, lock as lock_treatment};
use crate::{
    AppState,
    audit::{self, Action, Target},
    auth::CurrentNurse,
    error::{ApiError, ErrorBody},
    extract::{ApiJson, ApiQuery, PathId},
    validate,
};

/// Shared start of every query, as a macro so queries stay static strings.
macro_rules! care_select {
    () => {
        "SELECT c.id, c.version, c.treatment_id, c.nurse_id, c.starts_at,
                             c.ends_at, c.status, c.done_at, c.note, t.type, t.action,
                             c.patient_id, p.first_name, p.last_name, p.street,
                             p.postal_code, p.city, p.country
                      FROM cares c
                      JOIN treatments t ON t.id = c.treatment_id
                      JOIN patients p ON p.id = c.patient_id"
    };
}

const MAX_RANGE_DAYS: i64 = 62;
const MAX_BATCH: usize = 200;

/// One scheduled care, with just enough about the patient to plan the round.
#[derive(Serialize, FromRow, ToSchema)]
pub struct Care {
    pub id: Uuid,
    pub version: i32,
    pub treatment_id: Uuid,
    pub nurse_id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    pub starts_at: OffsetDateTime,
    /// Always after `starts_at`. A care can last several days.
    #[serde(with = "time::serde::rfc3339")]
    pub ends_at: OffsetDateTime,
    #[sqlx(try_from = "String")]
    pub status: CareStatus,
    #[serde(with = "time::serde::rfc3339::option")]
    pub done_at: Option<OffsetDateTime>,
    pub note: Option<String>,
    #[sqlx(rename = "type", try_from = "String")]
    pub treatment_type: TreatmentType,
    pub action: String,
    #[sqlx(flatten)]
    pub patient: CarePatient,
}

#[derive(Serialize, FromRow, ToSchema)]
pub struct CarePatient {
    #[sqlx(rename = "patient_id")]
    pub id: Uuid,
    pub first_name: String,
    pub last_name: String,
    pub street: String,
    pub postal_code: String,
    pub city: String,
    pub country: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CareStatus {
    Planned,
    Done,
    Missed,
    Cancelled,
}

impl CareStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Done => "done",
            Self::Missed => "missed",
            Self::Cancelled => "cancelled",
        }
    }
}

impl TryFrom<String> for CareStatus {
    type Error = String;

    fn try_from(value: String) -> Result<Self, String> {
        serde_json::from_value(serde_json::Value::String(value)).map_err(|error| error.to_string())
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewCare {
    #[serde(with = "time::serde::rfc3339")]
    pub starts_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub ends_at: OffsetDateTime,
    /// A nurse of the patient's group.
    pub nurse_id: Uuid,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewCares {
    /// Up to 200 cares at once.
    pub cares: Vec<NewCare>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CareUpdate {
    /// The version this change is based on.
    pub version: i32,
    #[serde(with = "time::serde::rfc3339")]
    pub starts_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub ends_at: OffsetDateTime,
    pub nurse_id: Uuid,
    pub status: CareStatus,
    /// What was done, or why it was not.
    pub note: Option<String>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CalendarFilter {
    /// Cares that end after this time.
    #[serde(with = "time::serde::rfc3339")]
    #[param(value_type = String, format = DateTime)]
    pub from: OffsetDateTime,
    /// Cares that start before this time. At most 62 days after `from`.
    #[serde(with = "time::serde::rfc3339")]
    #[param(value_type = String, format = DateTime)]
    pub to: OffsetDateTime,
    /// Only this nurse's cares. Leave out for the whole group.
    pub nurse_id: Option<Uuid>,
    pub patient_id: Option<Uuid>,
    pub treatment_id: Option<Uuid>,
}

fn check_times(starts_at: OffsetDateTime, ends_at: OffsetDateTime) -> Result<(), ApiError> {
    validate::check(ends_at > starts_at, "The end must be after the start.")?;
    validate::check(
        ends_at - starts_at <= Duration::days(31),
        "A care can last 31 days at most.",
    )
}

/// Cares of the signed-in nurse's groups in a period: the group calendar, or
/// with `nurse_id` a personal one.
#[utoipa::path(get, path = "/v1/cares", tag = "cares", security(("session" = [])),
    params(CalendarFilter),
    responses(
        (status = 200, body = Vec<Care>),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 422, body = ErrorBody),
    ))]
pub async fn calendar(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    ApiQuery(filter): ApiQuery<CalendarFilter>,
) -> Result<Json<Vec<Care>>, ApiError> {
    validate::check(
        filter.to > filter.from && filter.to - filter.from <= Duration::days(MAX_RANGE_DAYS),
        "Ask for at most 62 days at a time.",
    )?;
    let mut transaction = state.pool.begin().await?;
    let cares: Vec<Care> = sqlx::query_as(concat!(
        care_select!(),
        "
         WHERE p.group_id IN (SELECT group_id FROM group_members WHERE nurse_id = $1)
           AND c.ends_at > $2 AND c.starts_at < $3
           AND ($4::uuid IS NULL OR c.nurse_id = $4)
           AND ($5::uuid IS NULL OR c.patient_id = $5)
           AND ($6::uuid IS NULL OR c.treatment_id = $6)
         ORDER BY c.starts_at, c.id"
    ))
    .bind(nurse.id)
    .bind(filter.from)
    .bind(filter.to)
    .bind(filter.nurse_id)
    .bind(filter.patient_id)
    .bind(filter.treatment_id)
    .fetch_all(&mut *transaction)
    .await?;
    let patients: BTreeSet<Uuid> = cares.iter().map(|care| care.patient.id).collect();
    let patients: Vec<Uuid> = patients.into_iter().collect();
    audit::record_listed_patients(&mut transaction, &nurse, &patients).await?;
    transaction.commit().await?;
    Ok(Json(cares))
}

/// Schedule cares for a treatment.
#[utoipa::path(post, path = "/v1/treatments/{id}/cares", tag = "cares",
    security(("session" = [])), params(("id" = Uuid, Path)), request_body = NewCares,
    responses(
        (status = 201, body = Vec<Care>),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 422, body = ErrorBody,
         description = "A care is outside the treatment dates, or its nurse is not in the group"),
    ))]
pub async fn schedule(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(treatment_id): PathId,
    ApiJson(NewCares { cares }): ApiJson<NewCares>,
) -> Result<(StatusCode, Json<Vec<Care>>), ApiError> {
    validate::check(
        (1..=MAX_BATCH).contains(&cares.len()),
        "Schedule between 1 and 200 cares at once.",
    )?;
    for care in &cares {
        check_times(care.starts_at, care.ends_at)?;
    }
    let mut transaction = state.pool.begin().await?;
    let patient_id = lock_treatment(&mut transaction, &nurse, treatment_id, None).await?;
    let mut ids = Vec::with_capacity(cares.len());
    for care in &cares {
        let id = sqlx::query_scalar(
            "INSERT INTO cares (treatment_id, patient_id, nurse_id, starts_at, ends_at,
                                created_by, updated_by)
             VALUES ($2, $3, $4, $5, $6, $1, $1) RETURNING id",
        )
        .bind(nurse.id)
        .bind(treatment_id)
        .bind(patient_id)
        .bind(care.nurse_id)
        .bind(care.starts_at)
        .bind(care.ends_at)
        .fetch_one(&mut *transaction)
        .await
        .map_err(rule_broken)?;
        audit::record(
            &mut transaction,
            &nurse,
            Action::Create,
            Target::Care { id, patient_id },
        )
        .await?;
        ids.push(id);
    }
    let created = find_many(&mut transaction, &nurse, &ids).await?;
    transaction.commit().await?;
    Ok((StatusCode::CREATED, Json(created)))
}

/// Move, reassign or record the outcome of a care. The earlier version is kept.
#[utoipa::path(put, path = "/v1/cares/{id}", tag = "cares", security(("session" = [])),
    params(("id" = Uuid, Path)), request_body = CareUpdate,
    responses(
        (status = 200, body = Care),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody, description = "Changed by someone else since"),
        (status = 422, body = ErrorBody),
    ))]
pub async fn update(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(id): PathId,
    ApiJson(update): ApiJson<CareUpdate>,
) -> Result<Json<Care>, ApiError> {
    check_times(update.starts_at, update.ends_at)?;
    validate::optional(update.note.as_deref(), 5_000, "The note is too long.")?;
    let mut transaction = state.pool.begin().await?;
    let (patient_id, version): (Uuid, i32) = sqlx::query_as(
        "SELECT c.patient_id, c.version FROM cares c
         JOIN patients p ON p.id = c.patient_id
         JOIN group_members m ON m.group_id = p.group_id AND m.nurse_id = $1
         WHERE c.id = $2
         FOR UPDATE OF c",
    )
    .bind(nurse.id)
    .bind(id)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(ApiError::NotFound)?;
    if version != update.version {
        return Err(ApiError::Conflict);
    }
    sqlx::query(
        "UPDATE cares SET starts_at = $3, ends_at = $4, nurse_id = $5, status = $6,
                done_at = CASE WHEN $6 = 'done' THEN COALESCE(done_at, now()) END,
                note = $7, version = version + 1, updated_at = now(), updated_by = $1
         WHERE id = $2",
    )
    .bind(nurse.id)
    .bind(id)
    .bind(update.starts_at)
    .bind(update.ends_at)
    .bind(update.nurse_id)
    .bind(update.status.as_str())
    .bind(
        update
            .note
            .as_deref()
            .map(str::trim)
            .filter(|note| !note.is_empty()),
    )
    .execute(&mut *transaction)
    .await
    .map_err(rule_broken)?;
    audit::record(
        &mut transaction,
        &nurse,
        Action::Update,
        Target::Care { id, patient_id },
    )
    .await?;
    let care = find_many(&mut transaction, &nurse, &[id])
        .await?
        .pop()
        .ok_or(ApiError::NotFound)?;
    transaction.commit().await?;
    Ok(Json(care))
}

/// Turns the database's care rules into messages for the nurse.
fn rule_broken(error: sqlx::Error) -> ApiError {
    let constraint = match &error {
        sqlx::Error::Database(database) => database.constraint(),
        _ => None,
    };
    match constraint {
        Some("care_within_treatment") => {
            ApiError::Validation("This care falls outside the treatment's dates.")
        }
        Some("care_nurse_in_group") => {
            ApiError::Validation("This nurse is not in the patient's group.")
        }
        _ => ApiError::Database(error),
    }
}

async fn find_many(
    connection: &mut PgConnection,
    nurse: &CurrentNurse,
    ids: &[Uuid],
) -> Result<Vec<Care>, ApiError> {
    let cares = sqlx::query_as(concat!(
        care_select!(),
        "
         WHERE c.id = ANY($2)
           AND p.group_id IN (SELECT group_id FROM group_members WHERE nurse_id = $1)
         ORDER BY c.starts_at, c.id"
    ))
    .bind(nurse.id)
    .bind(ids)
    .fetch_all(connection)
    .await?;
    Ok(cares)
}
