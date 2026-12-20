use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection};
use time::Date;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    AppState,
    audit::{self, Action, Target},
    auth::CurrentNurse,
    error::{ApiError, ErrorBody},
    extract::{ApiJson, ApiQuery, PathId},
    validate::{self, LONG, SHORT, iso_date},
};

/// What a list needs to tell patients apart, and nothing more.
#[derive(Serialize, FromRow, ToSchema)]
pub struct PatientSummary {
    pub id: Uuid,
    pub group_id: Uuid,
    pub first_name: String,
    pub last_name: String,
    #[serde(with = "iso_date")]
    pub birth_date: Date,
    pub city: String,
}

/// Who the patient is and where care is given. Health information is separate,
/// so that opening it is a deliberate, logged step.
#[derive(Serialize, FromRow, ToSchema)]
pub struct Patient {
    pub id: Uuid,
    pub group_id: Uuid,
    /// Send back with a change. A change made from an old version is refused.
    pub version: i32,
    pub archived: bool,
    #[serde(flatten)]
    #[sqlx(flatten)]
    pub identity: PatientIdentity,
}

#[derive(Serialize, Deserialize, FromRow, ToSchema)]
pub struct PatientIdentity {
    pub first_name: String,
    pub last_name: String,
    #[serde(with = "iso_date")]
    pub birth_date: Date,
    #[sqlx(flatten)]
    pub location: PatientLocation,
}

#[derive(Serialize, Deserialize, FromRow, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PatientLocation {
    pub street: String,
    pub postal_code: String,
    pub city: String,
    pub country: String,
    /// Door code, floor and so on.
    pub access_notes: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct NewPatient {
    /// The group that will share this patient.
    pub group_id: Uuid,
    #[serde(flatten)]
    pub identity: PatientIdentity,
}

#[derive(Deserialize, ToSchema)]
pub struct PatientUpdate {
    /// The version this change is based on.
    pub version: i32,
    #[serde(flatten)]
    pub identity: PatientIdentity,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListFilter {
    /// Show archived patients instead of current ones.
    #[serde(default)]
    pub archived: bool,
}

impl PatientIdentity {
    fn validate(&self) -> Result<(), ApiError> {
        for name in [&self.first_name, &self.last_name] {
            validate::required(
                name,
                100,
                "First and last names must be 1 to 100 characters.",
            )?;
        }
        validate::not_in_future(
            Some(self.birth_date),
            "The birth date can't be in the future.",
        )?;
        validate::check(
            self.birth_date.year() >= 1900,
            "The birth date must be 1900 or later.",
        )?;
        let location = &self.location;
        for line in [
            &location.street,
            &location.postal_code,
            &location.city,
            &location.country,
        ] {
            validate::required(
                line,
                SHORT,
                "Enter the street, postal code, city and country.",
            )?;
        }
        validate::optional(
            location.access_notes.as_deref(),
            LONG,
            "The access notes are too long.",
        )
    }
}

/// Patients of the signed-in nurse's groups.
#[utoipa::path(get, path = "/v1/patients", tag = "patients", security(("session" = [])),
    params(ListFilter),
    responses((status = 200, body = Vec<PatientSummary>), (status = 401, body = ErrorBody)))]
pub async fn list(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    ApiQuery(filter): ApiQuery<ListFilter>,
) -> Result<Json<Vec<PatientSummary>>, ApiError> {
    let mut transaction = state.pool.begin().await?;
    let patients: Vec<PatientSummary> = sqlx::query_as(
        "SELECT id, group_id, first_name, last_name, birth_date, city
         FROM patients
         WHERE group_id IN (SELECT group_id FROM group_members WHERE nurse_id = $1)
           AND (archived_at IS NOT NULL) = $2
         ORDER BY last_name, first_name, id",
    )
    .bind(nurse.id)
    .bind(filter.archived)
    .fetch_all(&mut *transaction)
    .await?;
    let ids: Vec<Uuid> = patients.iter().map(|patient| patient.id).collect();
    audit::record_listed_patients(&mut transaction, &nurse, &ids).await?;
    transaction.commit().await?;
    Ok(Json(patients))
}

/// Add a patient to one of the signed-in nurse's groups.
#[utoipa::path(post, path = "/v1/patients", tag = "patients", security(("session" = [])),
    request_body = NewPatient,
    responses(
        (status = 201, body = Patient),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody, description = "The nurse is not in this group"),
        (status = 422, body = ErrorBody),
    ))]
pub async fn create(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    ApiJson(NewPatient { group_id, identity }): ApiJson<NewPatient>,
) -> Result<(StatusCode, Json<Patient>), ApiError> {
    identity.validate()?;
    let mut transaction = state.pool.begin().await?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO patients (group_id, first_name, last_name, birth_date, street,
                               postal_code, city, country, access_notes, created_by, updated_by)
         SELECT group_id, trim($3), trim($4), $5, trim($6), trim($7), trim($8), trim($9), $10,
                nurse_id, nurse_id
         FROM group_members WHERE nurse_id = $1 AND group_id = $2
         RETURNING id",
    )
    .bind(nurse.id)
    .bind(group_id)
    .bind(identity.first_name)
    .bind(identity.last_name)
    .bind(identity.birth_date)
    .bind(identity.location.street)
    .bind(identity.location.postal_code)
    .bind(identity.location.city)
    .bind(identity.location.country)
    .bind(identity.location.access_notes)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(ApiError::NotFound)?;
    audit::record(
        &mut transaction,
        &nurse,
        Action::Create,
        Target::Patient(id),
    )
    .await?;
    let patient = find(&mut transaction, &nurse, id).await?;
    transaction.commit().await?;
    Ok((StatusCode::CREATED, Json(patient)))
}

/// One patient's identity and address.
#[utoipa::path(get, path = "/v1/patients/{id}", tag = "patients", security(("session" = [])),
    params(("id" = Uuid, Path)),
    responses(
        (status = 200, body = Patient),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn show(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(id): PathId,
) -> Result<Json<Patient>, ApiError> {
    let mut transaction = state.pool.begin().await?;
    let patient = find(&mut transaction, &nurse, id).await?;
    audit::record(&mut transaction, &nurse, Action::Read, Target::Patient(id)).await?;
    transaction.commit().await?;
    Ok(Json(patient))
}

/// Replace a patient's identity and address. The earlier version is kept.
#[utoipa::path(put, path = "/v1/patients/{id}", tag = "patients", security(("session" = [])),
    params(("id" = Uuid, Path)), request_body = PatientUpdate,
    responses(
        (status = 200, body = Patient),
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
    ApiJson(PatientUpdate { version, identity }): ApiJson<PatientUpdate>,
) -> Result<Json<Patient>, ApiError> {
    identity.validate()?;
    let mut transaction = state.pool.begin().await?;
    lock(&mut transaction, &nurse, id, Some(version)).await?;
    sqlx::query(
        "UPDATE patients SET first_name = trim($3), last_name = trim($4), birth_date = $5,
                street = trim($6), postal_code = trim($7), city = trim($8), country = trim($9),
                access_notes = $10,
                version = version + 1, updated_at = now(), updated_by = $1
         WHERE id = $2",
    )
    .bind(nurse.id)
    .bind(id)
    .bind(identity.first_name)
    .bind(identity.last_name)
    .bind(identity.birth_date)
    .bind(identity.location.street)
    .bind(identity.location.postal_code)
    .bind(identity.location.city)
    .bind(identity.location.country)
    .bind(identity.location.access_notes)
    .execute(&mut *transaction)
    .await?;
    audit::record(
        &mut transaction,
        &nurse,
        Action::Update,
        Target::Patient(id),
    )
    .await?;
    let patient = find(&mut transaction, &nurse, id).await?;
    transaction.commit().await?;
    Ok(Json(patient))
}

/// Move a patient out of the current list. Nothing is deleted.
#[utoipa::path(post, path = "/v1/patients/{id}/archive", tag = "patients",
    security(("session" = [])), params(("id" = Uuid, Path)),
    responses(
        (status = 200, body = Patient),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn archive(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(id): PathId,
) -> Result<Json<Patient>, ApiError> {
    set_archived(&state, &nurse, id, true).await
}

/// Bring an archived patient back to the current list.
#[utoipa::path(post, path = "/v1/patients/{id}/restore", tag = "patients",
    security(("session" = [])), params(("id" = Uuid, Path)),
    responses(
        (status = 200, body = Patient),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn restore(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(id): PathId,
) -> Result<Json<Patient>, ApiError> {
    set_archived(&state, &nurse, id, false).await
}

async fn set_archived(
    state: &AppState,
    nurse: &CurrentNurse,
    id: Uuid,
    archived: bool,
) -> Result<Json<Patient>, ApiError> {
    let mut transaction = state.pool.begin().await?;
    lock(&mut transaction, nurse, id, None).await?;
    let changed = sqlx::query(
        "UPDATE patients SET archived_at = CASE WHEN $3 THEN now() END,
                version = version + 1, updated_at = now(), updated_by = $1
         WHERE id = $2 AND (archived_at IS NOT NULL) <> $3",
    )
    .bind(nurse.id)
    .bind(id)
    .bind(archived)
    .execute(&mut *transaction)
    .await?
    .rows_affected();
    let action = match (changed > 0, archived) {
        (false, _) => Action::Read,
        (true, true) => Action::Archive,
        (true, false) => Action::Restore,
    };
    audit::record(&mut transaction, nurse, action, Target::Patient(id)).await?;
    let patient = find(&mut transaction, nurse, id).await?;
    transaction.commit().await?;
    Ok(Json(patient))
}

async fn find(
    connection: &mut PgConnection,
    nurse: &CurrentNurse,
    id: Uuid,
) -> Result<Patient, ApiError> {
    sqlx::query_as(
        "SELECT id, group_id, version, archived_at IS NOT NULL AS archived,
                first_name, last_name, birth_date,
                street, postal_code, city, country, access_notes
         FROM patients
         WHERE id = $2 AND group_id IN (SELECT group_id FROM group_members WHERE nurse_id = $1)",
    )
    .bind(nurse.id)
    .bind(id)
    .fetch_optional(connection)
    .await?
    .ok_or(ApiError::NotFound)
}

/// Checks the nurse may change this patient, and holds the row until the
/// transaction ends. Every change to a patient goes through here.
pub(super) async fn lock(
    connection: &mut PgConnection,
    nurse: &CurrentNurse,
    id: Uuid,
    expected_version: Option<i32>,
) -> Result<(), ApiError> {
    let version: i32 = sqlx::query_scalar(
        "SELECT version FROM patients
         WHERE id = $2 AND group_id IN (SELECT group_id FROM group_members WHERE nurse_id = $1)
         FOR UPDATE",
    )
    .bind(nurse.id)
    .bind(id)
    .fetch_optional(connection)
    .await?
    .ok_or(ApiError::NotFound)?;
    match expected_version {
        Some(expected) if expected != version => Err(ApiError::Conflict),
        _ => Ok(()),
    }
}
