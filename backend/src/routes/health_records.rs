//! A patient's health information. Sensitive: every read and change is logged.

use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection, types::Json as Jsonb};
use time::Date;
use utoipa::ToSchema;
use uuid::Uuid;

use super::patients::lock;
use crate::{
    AppState,
    audit::{self, Action, Target},
    auth::CurrentNurse,
    error::{ApiError, ErrorBody},
    extract::{ApiJson, PathId, PathIds},
    validate::{self, LONG, SHORT, iso_date},
};

const TOO_LONG: &str = "One of the fields is too long.";

#[derive(Serialize, ToSchema)]
pub struct HealthRecord {
    /// The patient's version, to send back when changing `care_contacts`.
    pub version: i32,
    pub care_contacts: CareContacts,
    /// Oldest first.
    pub items: Vec<HealthItem>,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CareContacts {
    pub general_practitioner: Option<GeneralPractitioner>,
    pub emergency_contact: Option<EmergencyContact>,
    /// Anything that fits nowhere else.
    pub notes: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct GeneralPractitioner {
    pub name: String,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    /// For example the RPPS number in France.
    pub professional_id: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EmergencyContact {
    pub name: String,
    pub relationship: Option<String>,
    pub phone: String,
}

#[derive(Serialize, ToSchema)]
pub struct HealthItem {
    pub id: Uuid,
    pub details: HealthDetails,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HealthDetails {
    Allergy(Allergy),
    Condition(Condition),
    Medication(Medication),
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Allergy {
    pub substance: String,
    pub reaction: Option<String>,
    pub severity: Severity,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Mild,
    Moderate,
    Severe,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    pub name: String,
    #[serde(default, with = "iso_date::option")]
    pub since: Option<Date>,
    pub notes: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Medication {
    pub name: String,
    pub dosage: Option<String>,
    pub frequency: Option<String>,
    pub prescribed_by: Option<String>,
    #[serde(default, with = "iso_date::option")]
    pub start_date: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    pub end_date: Option<Date>,
}

#[derive(Deserialize, ToSchema)]
pub struct CareContactsUpdate {
    /// The patient version this change is based on.
    pub version: i32,
    #[serde(flatten)]
    pub care_contacts: CareContacts,
}

impl CareContacts {
    fn validate(&self) -> Result<(), ApiError> {
        if let Some(practitioner) = &self.general_practitioner {
            validate::required(&practitioner.name, SHORT, "Enter the doctor's name.")?;
            validate::phone(practitioner.phone.as_deref())?;
            for field in [
                &practitioner.email,
                &practitioner.address,
                &practitioner.professional_id,
            ] {
                validate::optional(field.as_deref(), SHORT, TOO_LONG)?;
            }
        }
        if let Some(contact) = &self.emergency_contact {
            validate::required(&contact.name, SHORT, "Enter the emergency contact's name.")?;
            validate::phone(Some(&contact.phone))?;
            validate::optional(contact.relationship.as_deref(), SHORT, TOO_LONG)?;
        }
        validate::optional(self.notes.as_deref(), LONG, TOO_LONG)
    }
}

impl HealthDetails {
    fn kind(&self) -> &'static str {
        match self {
            Self::Allergy(_) => "allergy",
            Self::Condition(_) => "condition",
            Self::Medication(_) => "medication",
        }
    }

    fn validate(&self) -> Result<(), ApiError> {
        match self {
            Self::Allergy(allergy) => {
                validate::required(
                    &allergy.substance,
                    SHORT,
                    "Enter the substance, in 200 characters or fewer.",
                )?;
                validate::optional(allergy.reaction.as_deref(), SHORT, TOO_LONG)
            }
            Self::Condition(condition) => {
                validate::required(
                    &condition.name,
                    SHORT,
                    "Enter the condition, in 200 characters or fewer.",
                )?;
                validate::not_in_future(
                    condition.since,
                    "The start of the condition can't be in the future.",
                )?;
                validate::optional(condition.notes.as_deref(), LONG, TOO_LONG)
            }
            Self::Medication(medication) => {
                validate::required(
                    &medication.name,
                    SHORT,
                    "Enter the medication, in 200 characters or fewer.",
                )?;
                for field in [
                    &medication.dosage,
                    &medication.frequency,
                    &medication.prescribed_by,
                ] {
                    validate::optional(field.as_deref(), SHORT, TOO_LONG)?;
                }
                validate::check(
                    medication
                        .start_date
                        .zip(medication.end_date)
                        .is_none_or(|(start, end)| end >= start),
                    "The end date can't be before the start date.",
                )
            }
        }
    }
}

/// A patient's health information.
#[utoipa::path(get, path = "/v1/patients/{id}/health", tag = "health information",
    security(("session" = [])), params(("id" = Uuid, Path)),
    responses(
        (status = 200, body = HealthRecord),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn show(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(patient_id): PathId,
) -> Result<Json<HealthRecord>, ApiError> {
    let mut transaction = state.pool.begin().await?;
    let record = find(&mut transaction, &nurse, patient_id).await?;
    audit::record(
        &mut transaction,
        &nurse,
        Action::Read,
        Target::Health(patient_id),
    )
    .await?;
    transaction.commit().await?;
    Ok(Json(record))
}

/// Replace the doctor, emergency contact and notes. The earlier version is kept.
#[utoipa::path(put, path = "/v1/patients/{id}/health/contacts", tag = "health information",
    security(("session" = [])), params(("id" = Uuid, Path)), request_body = CareContactsUpdate,
    responses(
        (status = 200, body = HealthRecord),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody, description = "Changed by someone else since"),
        (status = 422, body = ErrorBody),
    ))]
pub async fn update_contacts(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(patient_id): PathId,
    ApiJson(update): ApiJson<CareContactsUpdate>,
) -> Result<Json<HealthRecord>, ApiError> {
    let contacts = update.care_contacts;
    contacts.validate()?;
    let mut transaction = state.pool.begin().await?;
    lock(&mut transaction, &nurse, patient_id, Some(update.version)).await?;
    sqlx::query(
        "UPDATE patients SET general_practitioner = $3, emergency_contact = $4, health_notes = $5,
                version = version + 1, updated_at = now(), updated_by = $1
         WHERE id = $2",
    )
    .bind(nurse.id)
    .bind(patient_id)
    .bind(contacts.general_practitioner.map(Jsonb))
    .bind(contacts.emergency_contact.map(Jsonb))
    .bind(contacts.notes)
    .execute(&mut *transaction)
    .await?;
    audit::record(
        &mut transaction,
        &nurse,
        Action::Update,
        Target::Health(patient_id),
    )
    .await?;
    let record = find(&mut transaction, &nurse, patient_id).await?;
    transaction.commit().await?;
    Ok(Json(record))
}

/// Add an allergy, condition or medication.
#[utoipa::path(post, path = "/v1/patients/{id}/health/items", tag = "health information",
    security(("session" = [])), params(("id" = Uuid, Path)), request_body = HealthDetails,
    responses(
        (status = 201, body = HealthItem),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 422, body = ErrorBody),
    ))]
pub async fn add_item(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(patient_id): PathId,
    ApiJson(details): ApiJson<HealthDetails>,
) -> Result<(StatusCode, Json<HealthItem>), ApiError> {
    details.validate()?;
    let mut transaction = state.pool.begin().await?;
    lock(&mut transaction, &nurse, patient_id, None).await?;
    let id = sqlx::query_scalar(
        "INSERT INTO health_items (patient_id, kind, details, created_by, updated_by)
         VALUES ($2, $3, $4, $1, $1) RETURNING id",
    )
    .bind(nurse.id)
    .bind(patient_id)
    .bind(details.kind())
    .bind(Jsonb(&details))
    .fetch_one(&mut *transaction)
    .await?;
    let target = Target::HealthItem { id, patient_id };
    audit::record(&mut transaction, &nurse, Action::Create, target).await?;
    transaction.commit().await?;
    Ok((StatusCode::CREATED, Json(HealthItem { id, details })))
}

/// Correct an allergy, condition or medication. The earlier version is kept.
#[utoipa::path(put, path = "/v1/patients/{id}/health/items/{item_id}", tag = "health information",
    security(("session" = [])), params(("id" = Uuid, Path), ("item_id" = Uuid, Path)),
    request_body = HealthDetails,
    responses(
        (status = 200, body = HealthItem),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody, description = "No such item of this kind"),
        (status = 422, body = ErrorBody),
    ))]
pub async fn update_item(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathIds(patient_id, id): PathIds,
    ApiJson(details): ApiJson<HealthDetails>,
) -> Result<Json<HealthItem>, ApiError> {
    details.validate()?;
    let mut transaction = state.pool.begin().await?;
    lock(&mut transaction, &nurse, patient_id, None).await?;
    let changed = sqlx::query(
        "UPDATE health_items SET details = $5, updated_at = now(), updated_by = $1
         WHERE patient_id = $2 AND id = $3 AND kind = $4",
    )
    .bind(nurse.id)
    .bind(patient_id)
    .bind(id)
    .bind(details.kind())
    .bind(Jsonb(&details))
    .execute(&mut *transaction)
    .await?
    .rows_affected();
    if changed == 0 {
        return Err(ApiError::NotFound);
    }
    let target = Target::HealthItem { id, patient_id };
    audit::record(&mut transaction, &nurse, Action::Update, target).await?;
    transaction.commit().await?;
    Ok(Json(HealthItem { id, details }))
}

/// Remove an allergy, condition or medication. Its last version is kept in the history.
#[utoipa::path(delete, path = "/v1/patients/{id}/health/items/{item_id}",
    tag = "health information", security(("session" = [])),
    params(("id" = Uuid, Path), ("item_id" = Uuid, Path)),
    responses(
        (status = 204),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn remove_item(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathIds(patient_id, id): PathIds,
) -> Result<StatusCode, ApiError> {
    let mut transaction = state.pool.begin().await?;
    lock(&mut transaction, &nurse, patient_id, None).await?;
    let removed = sqlx::query("DELETE FROM health_items WHERE patient_id = $1 AND id = $2")
        .bind(patient_id)
        .bind(id)
        .execute(&mut *transaction)
        .await?
        .rows_affected();
    if removed == 0 {
        return Err(ApiError::NotFound);
    }
    let target = Target::HealthItem { id, patient_id };
    audit::record(&mut transaction, &nurse, Action::Delete, target).await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(FromRow)]
struct ContactsRow {
    version: i32,
    general_practitioner: Option<Jsonb<GeneralPractitioner>>,
    emergency_contact: Option<Jsonb<EmergencyContact>>,
    health_notes: Option<String>,
}

async fn find(
    connection: &mut PgConnection,
    nurse: &CurrentNurse,
    patient_id: Uuid,
) -> Result<HealthRecord, ApiError> {
    let row: ContactsRow = sqlx::query_as(
        "SELECT version, general_practitioner, emergency_contact, health_notes
         FROM patients
         WHERE id = $2 AND group_id IN (SELECT group_id FROM group_members WHERE nurse_id = $1)",
    )
    .bind(nurse.id)
    .bind(patient_id)
    .fetch_optional(&mut *connection)
    .await?
    .ok_or(ApiError::NotFound)?;
    let items: Vec<(Uuid, Jsonb<HealthDetails>)> = sqlx::query_as(
        "SELECT id, details FROM health_items WHERE patient_id = $1 ORDER BY created_at, id",
    )
    .bind(patient_id)
    .fetch_all(connection)
    .await?;
    Ok(HealthRecord {
        version: row.version,
        care_contacts: CareContacts {
            general_practitioner: row.general_practitioner.map(|Jsonb(value)| value),
            emergency_contact: row.emergency_contact.map(|Jsonb(value)| value),
            notes: row.health_notes,
        },
        items: items
            .into_iter()
            .map(|(id, Jsonb(details))| HealthItem { id, details })
            .collect(),
    })
}
