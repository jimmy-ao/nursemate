//! Medical handover: notes between nurses of a practice on a patient.

use std::collections::BTreeSet;

use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgConnection};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::patients::lock as lock_patient;
use crate::{
    AppState,
    audit::{self, Action, Target},
    auth::CurrentNurse,
    error::{ApiError, ErrorBody},
    extract::{ApiJson, PathId},
    validate,
};

const MAX_UNREAD: i64 = 100;

/// Shared start of every query, as a macro so queries stay static strings.
/// `$1` is the signed-in nurse.
macro_rules! handover_select {
    () => {
        "SELECT h.id, h.patient_id, p.first_name AS patient_first_name,
                p.last_name AS patient_last_name, h.care_id, h.corrects_id,
                (SELECT c.id FROM handover_notes c WHERE c.corrects_id = h.id) AS corrected_by_id,
                h.author_nurse_id, a.first_name AS author_first_name,
                a.last_name AS author_last_name, h.written_at, h.done, h.to_watch, h.priority,
                EXISTS (SELECT 1 FROM handover_reads r
                        WHERE r.note_id = h.id AND r.nurse_id = $1) AS read,
                (SELECT COALESCE(jsonb_agg(jsonb_build_object(
                            'nurse_id', r.nurse_id,
                            'read_at', to_char(r.read_at AT TIME ZONE 'UTC',
                                               'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'))
                        ORDER BY r.read_at), '[]'::jsonb)
                 FROM handover_reads r WHERE r.note_id = h.id) AS read_by
         FROM handover_notes h
         JOIN patients p ON p.id = h.patient_id
         JOIN nurses a ON a.id = h.author_nurse_id"
    };
}

#[derive(Serialize, FromRow, ToSchema)]
pub struct HandoverNote {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub patient_first_name: String,
    pub patient_last_name: String,
    /// The care the note reports on, if any.
    pub care_id: Option<Uuid>,
    /// The earlier note this one corrects.
    pub corrects_id: Option<Uuid>,
    /// The later note that corrects this one.
    pub corrected_by_id: Option<Uuid>,
    pub author_nurse_id: Uuid,
    pub author_first_name: String,
    pub author_last_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub written_at: OffsetDateTime,
    /// What was done: care given, observations, vitals.
    pub done: String,
    /// What the next nurse should check or do.
    pub to_watch: Option<String>,
    #[sqlx(try_from = "String")]
    pub priority: Priority,
    /// Whether the signed-in nurse has read it.
    pub read: bool,
    #[sqlx(json)]
    pub read_by: Vec<Reader>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct Reader {
    pub nurse_id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    pub read_at: OffsetDateTime,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    #[default]
    Normal,
    Important,
}

impl Priority {
    fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Important => "important",
        }
    }
}

impl TryFrom<String> for Priority {
    type Error = String;

    fn try_from(value: String) -> Result<Self, String> {
        serde_json::from_value(serde_json::Value::String(value)).map_err(|error| error.to_string())
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewHandoverNote {
    pub done: String,
    pub to_watch: Option<String>,
    #[serde(default)]
    pub priority: Priority,
    /// A care of this patient.
    pub care_id: Option<Uuid>,
    /// To correct a note: notes are never edited, so the correction is a new
    /// note. A note can be corrected once; correct the correction after that.
    pub corrects_id: Option<Uuid>,
}

/// A patient's handover notes, newest first.
#[utoipa::path(get, path = "/v1/patients/{id}/handovers", tag = "handovers",
    security(("session" = [])), params(("id" = Uuid, Path)),
    responses(
        (status = 200, body = Vec<HandoverNote>),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn list(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(patient_id): PathId,
) -> Result<Json<Vec<HandoverNote>>, ApiError> {
    let mut transaction = state.pool.begin().await?;
    lock_patient(&mut transaction, &nurse, patient_id, None).await?;
    let notes = sqlx::query_as(concat!(
        handover_select!(),
        " WHERE h.patient_id = $2 ORDER BY h.written_at DESC, h.id"
    ))
    .bind(nurse.id)
    .bind(patient_id)
    .fetch_all(&mut *transaction)
    .await?;
    audit::record(
        &mut transaction,
        &nurse,
        Action::List,
        Target::Handovers(patient_id),
    )
    .await?;
    transaction.commit().await?;
    Ok(Json(notes))
}

/// Notes of the signed-in nurse's groups that they have not read yet, newest first.
#[utoipa::path(get, path = "/v1/handovers/unread", tag = "handovers",
    security(("session" = [])),
    responses(
        (status = 200, body = Vec<HandoverNote>, description = "At most 100, from the last 30 days"),
        (status = 401, body = ErrorBody),
    ))]
pub async fn unread(
    State(state): State<AppState>,
    nurse: CurrentNurse,
) -> Result<Json<Vec<HandoverNote>>, ApiError> {
    let mut transaction = state.pool.begin().await?;
    let notes: Vec<HandoverNote> = sqlx::query_as(concat!(
        handover_select!(),
        " WHERE p.group_id IN (SELECT group_id FROM group_members WHERE nurse_id = $1)
            AND p.archived_at IS NULL
            AND h.written_at > now() - interval '30 days'
            AND NOT EXISTS (SELECT 1 FROM handover_reads r
                            WHERE r.note_id = h.id AND r.nurse_id = $1)
          ORDER BY h.written_at DESC, h.id
          LIMIT $2"
    ))
    .bind(nurse.id)
    .bind(MAX_UNREAD)
    .fetch_all(&mut *transaction)
    .await?;
    let patients: BTreeSet<Uuid> = notes.iter().map(|note| note.patient_id).collect();
    let patients: Vec<Uuid> = patients.into_iter().collect();
    audit::record_listed_patients(&mut transaction, &nurse, &patients).await?;
    transaction.commit().await?;
    Ok(Json(notes))
}

/// How many notes `GET /v1/handovers/unread` would return, for a badge.
#[derive(Serialize, ToSchema)]
pub struct UnreadCount {
    /// At most 100.
    pub count: i64,
}

/// The number of unread notes, without their content, so it can be checked
/// often. It shows no patient data, so it is not written to the audit log.
#[utoipa::path(get, path = "/v1/handovers/unread/count", tag = "handovers",
    security(("session" = [])),
    responses((status = 200, body = UnreadCount), (status = 401, body = ErrorBody)))]
pub async fn unread_count(
    State(state): State<AppState>,
    nurse: CurrentNurse,
) -> Result<Json<UnreadCount>, ApiError> {
    let count = sqlx::query_scalar(
        "SELECT count(*) FROM (
            SELECT 1 FROM handover_notes h JOIN patients p ON p.id = h.patient_id
            WHERE p.group_id IN (SELECT group_id FROM group_members WHERE nurse_id = $1)
              AND p.archived_at IS NULL
              AND h.written_at > now() - interval '30 days'
              AND NOT EXISTS (SELECT 1 FROM handover_reads r
                              WHERE r.note_id = h.id AND r.nurse_id = $1)
            LIMIT $2) AS unread",
    )
    .bind(nurse.id)
    .bind(MAX_UNREAD)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(UnreadCount { count }))
}

/// Leave a note on a patient. It counts as read by its author.
#[utoipa::path(post, path = "/v1/patients/{id}/handovers", tag = "handovers",
    security(("session" = [])), params(("id" = Uuid, Path)), request_body = NewHandoverNote,
    responses(
        (status = 201, body = HandoverNote),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody, description = "The note was already corrected"),
        (status = 422, body = ErrorBody),
    ))]
pub async fn create(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(patient_id): PathId,
    ApiJson(note): ApiJson<NewHandoverNote>,
) -> Result<(StatusCode, Json<HandoverNote>), ApiError> {
    let done = note.done.trim();
    let to_watch = note
        .to_watch
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty());
    validate::required(
        done,
        5_000,
        "Say what was done, in 5,000 characters or fewer.",
    )?;
    validate::optional(to_watch, 5_000, "What to watch is too long.")?;
    let mut transaction = state.pool.begin().await?;
    lock_patient(&mut transaction, &nurse, patient_id, None).await?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO handover_notes (patient_id, care_id, corrects_id, author_nurse_id,
                                     done, to_watch, priority)
         VALUES ($2, $3, $4, $1, $5, $6, $7) RETURNING id",
    )
    .bind(nurse.id)
    .bind(patient_id)
    .bind(note.care_id)
    .bind(note.corrects_id)
    .bind(done)
    .bind(to_watch)
    .bind(note.priority.as_str())
    .fetch_one(&mut *transaction)
    .await
    .map_err(rule_broken)?;
    sqlx::query("INSERT INTO handover_reads (note_id, nurse_id) VALUES ($1, $2)")
        .bind(id)
        .bind(nurse.id)
        .execute(&mut *transaction)
        .await?;
    let target = Target::Handover { id, patient_id };
    audit::record(&mut transaction, &nurse, Action::Create, target).await?;
    let note = find(&mut transaction, &nurse, id).await?;
    transaction.commit().await?;
    Ok((StatusCode::CREATED, Json(note)))
}

/// Mark a note as read by the signed-in nurse. Reading it again changes nothing.
#[utoipa::path(post, path = "/v1/handovers/{id}/read", tag = "handovers",
    security(("session" = [])), params(("id" = Uuid, Path)),
    responses(
        (status = 200, body = HandoverNote),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn mark_read(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(id): PathId,
) -> Result<Json<HandoverNote>, ApiError> {
    let mut transaction = state.pool.begin().await?;
    let note = find(&mut transaction, &nurse, id).await?;
    sqlx::query(
        "INSERT INTO handover_reads (note_id, nurse_id) VALUES ($1, $2)
         ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(nurse.id)
    .execute(&mut *transaction)
    .await?;
    let target = Target::Handover {
        id,
        patient_id: note.patient_id,
    };
    audit::record(&mut transaction, &nurse, Action::Read, target).await?;
    let note = find(&mut transaction, &nurse, id).await?;
    transaction.commit().await?;
    Ok(Json(note))
}

/// Turns the database's note rules into messages for the nurse.
fn rule_broken(error: sqlx::Error) -> ApiError {
    let constraint = match &error {
        sqlx::Error::Database(database) => database.constraint(),
        _ => None,
    };
    match constraint {
        Some("handover_care_patient") => ApiError::Validation("This care is for another patient."),
        Some("handover_corrects_patient") => {
            ApiError::Validation("The corrected note is about another patient.")
        }
        Some("handover_notes_corrects_id_key") => ApiError::Conflict,
        Some("handover_notes_care_id_fkey" | "handover_notes_corrects_id_fkey") => {
            ApiError::Validation("This care or note does not exist.")
        }
        _ => ApiError::Database(error),
    }
}

async fn find(
    connection: &mut PgConnection,
    nurse: &CurrentNurse,
    id: Uuid,
) -> Result<HandoverNote, ApiError> {
    sqlx::query_as(concat!(
        handover_select!(),
        " WHERE h.id = $2
            AND p.group_id IN (SELECT group_id FROM group_members WHERE nurse_id = $1)"
    ))
    .bind(nurse.id)
    .bind(id)
    .fetch_optional(connection)
    .await?
    .ok_or(ApiError::NotFound)
}
