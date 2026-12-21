use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection, types::Json as Jsonb};
use time::Date;
use utoipa::ToSchema;
use uuid::Uuid;

use super::patients::lock as lock_patient;
use crate::{
    AppState,
    audit::{self, Action, Target},
    auth::CurrentNurse,
    error::{ApiError, ErrorBody},
    extract::{ApiJson, PathId},
    validate::{self, iso_date},
};

/// Shared start of every query, as a macro so queries stay static strings.
macro_rules! treatment_select {
    () => {
        "SELECT id, patient_id, version, type, action, duration_minutes,
                             start_date, end_date, recurrence, prescription_id
                      FROM treatments"
    };
}

#[derive(Serialize, FromRow, ToSchema)]
pub struct Treatment {
    pub id: Uuid,
    pub patient_id: Uuid,
    /// Send back with a change. A change made from an old version is refused.
    pub version: i32,
    #[serde(flatten)]
    #[sqlx(flatten)]
    pub plan: TreatmentPlan,
}

#[derive(Serialize, Deserialize, FromRow, ToSchema)]
pub struct TreatmentPlan {
    #[sqlx(rename = "type", try_from = "String")]
    #[serde(rename = "type")]
    pub kind: TreatmentType,
    /// What the nurse must do.
    pub action: String,
    /// Default length of one care, used to propose its end.
    pub duration_minutes: i32,
    #[serde(with = "iso_date")]
    pub start_date: Date,
    /// Leave out while the treatment has no planned end.
    #[serde(default, with = "iso_date::option")]
    pub end_date: Option<Date>,
    #[sqlx(json(nullable))]
    pub recurrence: Option<Recurrence>,
    /// The prescription this treatment carries out. Nurses give care on a
    /// medical prescription, so link it once it is recorded.
    #[serde(default)]
    pub prescription_id: Option<Uuid>,
}

#[derive(Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TreatmentType {
    Injection,
    Dressing,
    Medication,
    VitalsCheck,
    Other,
}

impl TreatmentType {
    fn as_str(self) -> &'static str {
        match self {
            Self::Injection => "injection",
            Self::Dressing => "dressing",
            Self::Medication => "medication",
            Self::VitalsCheck => "vitals_check",
            Self::Other => "other",
        }
    }
}

impl TryFrom<String> for TreatmentType {
    type Error = String;

    fn try_from(value: String) -> Result<Self, String> {
        serde_json::from_value(serde_json::Value::String(value)).map_err(|error| error.to_string())
    }
}

/// When care happens, in the practice's local time.
#[derive(Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Recurrence {
    /// Local times of day, such as "08:00".
    #[schema(example = json!(["08:00", "19:00"]))]
    pub times: Vec<String>,
    /// 1 for every day, 2 for every other day, and so on.
    pub every_days: u16,
}

#[derive(Deserialize, ToSchema)]
pub struct TreatmentUpdate {
    /// The version this change is based on.
    pub version: i32,
    #[serde(flatten)]
    pub plan: TreatmentPlan,
}

impl TreatmentPlan {
    fn validate(&self) -> Result<(), ApiError> {
        validate::required(
            &self.action,
            2_000,
            "Describe what the nurse must do, in 2,000 characters or fewer.",
        )?;
        validate::check(
            (1..=1_440).contains(&self.duration_minutes),
            "A care lasts between 1 minute and 24 hours.",
        )?;
        validate::check(
            self.end_date.is_none_or(|end| end >= self.start_date),
            "The end date can't be before the start date.",
        )?;
        if let Some(recurrence) = &self.recurrence {
            validate::check(
                (1..=24).contains(&recurrence.times.len())
                    && recurrence.times.iter().all(|time| is_time_of_day(time)),
                "Give between 1 and 24 times of day, such as 08:00.",
            )?;
            validate::check(
                (1..=365).contains(&recurrence.every_days),
                "Repeat every 1 to 365 days.",
            )?;
        }
        Ok(())
    }
}

fn is_time_of_day(value: &str) -> bool {
    let Some((hours, minutes)) = value.split_once(':') else {
        return false;
    };
    let two_digits = |part: &str| part.len() == 2 && part.bytes().all(|b| b.is_ascii_digit());
    two_digits(hours)
        && two_digits(minutes)
        && hours.parse::<u8>().is_ok_and(|hours| hours < 24)
        && minutes.parse::<u8>().is_ok_and(|minutes| minutes < 60)
}

/// A patient's treatments, newest first.
#[utoipa::path(get, path = "/v1/patients/{id}/treatments", tag = "treatments",
    security(("session" = [])), params(("id" = Uuid, Path)),
    responses(
        (status = 200, body = Vec<Treatment>),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn list(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(patient_id): PathId,
) -> Result<Json<Vec<Treatment>>, ApiError> {
    let mut transaction = state.pool.begin().await?;
    lock_patient(&mut transaction, &nurse, patient_id, None).await?;
    let treatments = sqlx::query_as(concat!(
        treatment_select!(),
        " WHERE patient_id = $1 ORDER BY start_date DESC, created_at DESC"
    ))
    .bind(patient_id)
    .fetch_all(&mut *transaction)
    .await?;
    audit::record(
        &mut transaction,
        &nurse,
        Action::List,
        Target::Treatments(patient_id),
    )
    .await?;
    transaction.commit().await?;
    Ok(Json(treatments))
}

/// Add a treatment to a patient.
#[utoipa::path(post, path = "/v1/patients/{id}/treatments", tag = "treatments",
    security(("session" = [])), params(("id" = Uuid, Path)), request_body = TreatmentPlan,
    responses(
        (status = 201, body = Treatment),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 422, body = ErrorBody),
    ))]
pub async fn create(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(patient_id): PathId,
    ApiJson(plan): ApiJson<TreatmentPlan>,
) -> Result<(StatusCode, Json<Treatment>), ApiError> {
    plan.validate()?;
    let mut transaction = state.pool.begin().await?;
    lock_patient(&mut transaction, &nurse, patient_id, None).await?;
    let id = sqlx::query_scalar(
        "INSERT INTO treatments (patient_id, type, action, duration_minutes, start_date,
                                 end_date, recurrence, prescription_id, created_by, updated_by)
         VALUES ($2, $3, trim($4), $5, $6, $7, $8, $9, $1, $1) RETURNING id",
    )
    .bind(nurse.id)
    .bind(patient_id)
    .bind(plan.kind.as_str())
    .bind(&plan.action)
    .bind(plan.duration_minutes)
    .bind(plan.start_date)
    .bind(plan.end_date)
    .bind(plan.recurrence.as_ref().map(Jsonb))
    .bind(plan.prescription_id)
    .fetch_one(&mut *transaction)
    .await
    .map_err(rule_broken)?;
    let target = Target::Treatment { id, patient_id };
    audit::record(&mut transaction, &nurse, Action::Create, target).await?;
    let treatment = find(&mut transaction, &nurse, id).await?;
    transaction.commit().await?;
    Ok((StatusCode::CREATED, Json(treatment)))
}

/// One treatment.
#[utoipa::path(get, path = "/v1/treatments/{id}", tag = "treatments",
    security(("session" = [])), params(("id" = Uuid, Path)),
    responses(
        (status = 200, body = Treatment),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn show(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(id): PathId,
) -> Result<Json<Treatment>, ApiError> {
    let mut transaction = state.pool.begin().await?;
    let treatment = find(&mut transaction, &nurse, id).await?;
    let target = Target::Treatment {
        id,
        patient_id: treatment.patient_id,
    };
    audit::record(&mut transaction, &nurse, Action::Read, target).await?;
    transaction.commit().await?;
    Ok(Json(treatment))
}

/// Change a treatment, for example to set its end. The earlier version is kept.
/// Existing cares must still fit within its dates.
#[utoipa::path(put, path = "/v1/treatments/{id}", tag = "treatments",
    security(("session" = [])), params(("id" = Uuid, Path)), request_body = TreatmentUpdate,
    responses(
        (status = 200, body = Treatment),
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
    ApiJson(TreatmentUpdate { version, plan }): ApiJson<TreatmentUpdate>,
) -> Result<Json<Treatment>, ApiError> {
    plan.validate()?;
    let mut transaction = state.pool.begin().await?;
    let patient_id = lock(&mut transaction, &nurse, id, Some(version)).await?;
    let outside: bool = sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM cares c
            JOIN patients p ON p.id = c.patient_id
            JOIN practice_groups g ON g.id = p.group_id
            WHERE c.treatment_id = $1 AND c.status <> 'cancelled'
              AND ((c.starts_at AT TIME ZONE g.time_zone)::date < $2
                   OR (c.ends_at AT TIME ZONE g.time_zone)::date > COALESCE($3, 'infinity'::date)))",
    )
    .bind(id)
    .bind(plan.start_date)
    .bind(plan.end_date)
    .fetch_one(&mut *transaction)
    .await?;
    validate::check(
        !outside,
        "Some cares fall outside these dates. Move or cancel them first.",
    )?;
    sqlx::query(
        "UPDATE treatments SET type = $3, action = trim($4), duration_minutes = $5,
                start_date = $6, end_date = $7, recurrence = $8, prescription_id = $9,
                version = version + 1, updated_at = now(), updated_by = $1
         WHERE id = $2",
    )
    .bind(nurse.id)
    .bind(id)
    .bind(plan.kind.as_str())
    .bind(&plan.action)
    .bind(plan.duration_minutes)
    .bind(plan.start_date)
    .bind(plan.end_date)
    .bind(plan.recurrence.as_ref().map(Jsonb))
    .bind(plan.prescription_id)
    .execute(&mut *transaction)
    .await
    .map_err(rule_broken)?;
    let target = Target::Treatment { id, patient_id };
    audit::record(&mut transaction, &nurse, Action::Update, target).await?;
    let treatment = find(&mut transaction, &nurse, id).await?;
    transaction.commit().await?;
    Ok(Json(treatment))
}

async fn find(
    connection: &mut PgConnection,
    nurse: &CurrentNurse,
    id: Uuid,
) -> Result<Treatment, ApiError> {
    sqlx::query_as(concat!(
        treatment_select!(),
        " WHERE id = $2 AND patient_id IN (
            SELECT p.id FROM patients p
            JOIN group_members m ON m.group_id = p.group_id
            WHERE m.nurse_id = $1)"
    ))
    .bind(nurse.id)
    .bind(id)
    .fetch_optional(connection)
    .await?
    .ok_or(ApiError::NotFound)
}

/// Checks the nurse may change this treatment, holds its row until the
/// transaction ends, and returns its patient.
pub(super) async fn lock(
    connection: &mut PgConnection,
    nurse: &CurrentNurse,
    id: Uuid,
    expected_version: Option<i32>,
) -> Result<Uuid, ApiError> {
    let (patient_id, version): (Uuid, i32) = sqlx::query_as(
        "SELECT t.patient_id, t.version FROM treatments t
         JOIN patients p ON p.id = t.patient_id
         JOIN group_members m ON m.group_id = p.group_id AND m.nurse_id = $1
         WHERE t.id = $2
         FOR UPDATE OF t",
    )
    .bind(nurse.id)
    .bind(id)
    .fetch_optional(connection)
    .await?
    .ok_or(ApiError::NotFound)?;
    match expected_version {
        Some(expected) if expected != version => Err(ApiError::Conflict),
        _ => Ok(patient_id),
    }
}

/// Turns the database's treatment rules into messages for the nurse.
fn rule_broken(error: sqlx::Error) -> ApiError {
    let constraint = match &error {
        sqlx::Error::Database(database) => database.constraint(),
        _ => None,
    };
    match constraint {
        Some("prescription_patient" | "treatments_prescription_id_fkey") => {
            ApiError::Validation("This prescription is not the patient's.")
        }
        _ => ApiError::Database(error),
    }
}

#[cfg(test)]
mod tests {
    use super::is_time_of_day;

    #[test]
    fn reads_times_of_day() {
        for time in ["00:00", "08:30", "23:59"] {
            assert!(is_time_of_day(time), "{time}");
        }
        for time in ["24:00", "8:30", "08:60", "0830", "08:3a", ""] {
            assert!(!is_time_of_day(time), "{time}");
        }
    }
}
