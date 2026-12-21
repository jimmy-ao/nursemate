//! Prescriptions and the photos of their pages.

use std::time::Duration;

use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgConnection};
use time::{Date, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

use super::patients::lock as lock_patient;
use crate::{
    AppState,
    audit::{self, Action, Target},
    auth::CurrentNurse,
    error::{ApiError, ErrorBody},
    extract::{ApiJson, PathId},
    photos::Fetched,
    validate::{self, iso_date},
};

/// Largest photo of one page.
pub const MAX_PHOTO_BYTES: u64 = 10 * 1024 * 1024;
/// How long an upload or view link works.
const LINK_LIFETIME: Duration = Duration::from_secs(5 * 60);
/// How long after asking for a link the upload can still be completed.
const UPLOAD_WINDOW_MINUTES: i32 = 15;

/// Shared start of every query, as a macro so queries stay static strings.
macro_rules! prescription_select {
    () => {
        "SELECT p.id, p.patient_id, p.prescriber_name, p.prescribed_on, p.valid_until, p.notes,
                p.created_at, p.created_by,
                (SELECT COALESCE(jsonb_agg(jsonb_build_object(
                            'id', pg.id, 'content_type', pg.content_type,
                            'size_bytes', pg.size_bytes, 'sha256', pg.sha256)
                        ORDER BY pg.uploaded_at), '[]'::jsonb)
                 FROM prescription_pages pg
                 WHERE pg.prescription_id = p.id AND pg.uploaded_at IS NOT NULL) AS pages
         FROM prescriptions p"
    };
}

#[derive(Serialize, FromRow, ToSchema)]
pub struct Prescription {
    pub id: Uuid,
    pub patient_id: Uuid,
    #[serde(flatten)]
    #[sqlx(flatten)]
    pub details: PrescriptionDetails,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    pub created_by: Uuid,
    /// Pages whose photo has been uploaded and checked, in order.
    #[sqlx(json)]
    pub pages: Vec<Page>,
}

#[derive(Serialize, Deserialize, FromRow, ToSchema)]
pub struct PrescriptionDetails {
    /// Usually the general practitioner.
    pub prescriber_name: String,
    #[serde(with = "iso_date")]
    pub prescribed_on: Date,
    #[serde(default, with = "iso_date::option")]
    pub valid_until: Option<Date>,
    pub notes: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct Page {
    pub id: Uuid,
    pub content_type: String,
    pub size_bytes: i32,
    /// Of the photo as uploaded, so a copy can be checked later.
    pub sha256: String,
}

#[derive(Clone, Copy, Deserialize, ToSchema)]
pub enum PhotoType {
    #[serde(rename = "image/jpeg")]
    Jpeg,
    #[serde(rename = "image/heic")]
    Heic,
}

impl PhotoType {
    fn as_str(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Heic => "image/heic",
        }
    }

    /// Whether the bytes really are a photo of this type.
    fn matches(self, bytes: &[u8]) -> bool {
        match self {
            Self::Jpeg => bytes.starts_with(&[0xFF, 0xD8, 0xFF]),
            Self::Heic => {
                bytes.get(4..8) == Some(b"ftyp".as_slice())
                    && bytes.get(8..12).is_some_and(|brand| {
                        [b"heic", b"heix", b"mif1", b"heim", b"heis"]
                            .iter()
                            .any(|known| known.as_slice() == brand)
                    })
            }
        }
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewPage {
    pub content_type: PhotoType,
}

/// Where and how to upload one page's photo.
#[derive(Serialize, ToSchema)]
pub struct PageUpload {
    pub page_id: Uuid,
    /// PUT the photo here, with the same `Content-Type`, then call complete.
    pub upload_url: String,
    #[serde(with = "time::serde::rfc3339")]
    pub expires_at: OffsetDateTime,
}

#[derive(Serialize, ToSchema)]
pub struct PhotoLink {
    /// GET the photo here. Don't keep it: it stops working at `expires_at`.
    pub url: String,
    #[serde(with = "time::serde::rfc3339")]
    pub expires_at: OffsetDateTime,
}

impl PrescriptionDetails {
    fn validate(&self) -> Result<(), ApiError> {
        validate::required(&self.prescriber_name, 200, "Give the prescriber's name.")?;
        validate::optional(self.notes.as_deref(), 2_000, "The notes are too long.")?;
        validate::not_in_future(
            Some(self.prescribed_on),
            "The prescription date can't be in the future.",
        )?;
        validate::check(
            self.valid_until
                .is_none_or(|until| until >= self.prescribed_on),
            "The prescription can't end before it was written.",
        )
    }
}

/// A patient's prescriptions, newest first.
#[utoipa::path(get, path = "/v1/patients/{id}/prescriptions", tag = "prescriptions",
    security(("session" = [])), params(("id" = Uuid, Path)),
    responses(
        (status = 200, body = Vec<Prescription>),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn list(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(patient_id): PathId,
) -> Result<Json<Vec<Prescription>>, ApiError> {
    let mut transaction = state.pool.begin().await?;
    lock_patient(&mut transaction, &nurse, patient_id, None).await?;
    let prescriptions = sqlx::query_as(concat!(
        prescription_select!(),
        " WHERE p.patient_id = $1 ORDER BY p.prescribed_on DESC, p.created_at DESC"
    ))
    .bind(patient_id)
    .fetch_all(&mut *transaction)
    .await?;
    let target = Target::Prescriptions(patient_id);
    audit::record(&mut transaction, &nurse, Action::List, target).await?;
    transaction.commit().await?;
    Ok(Json(prescriptions))
}

/// Record a prescription, then add photos of its pages.
#[utoipa::path(post, path = "/v1/patients/{id}/prescriptions", tag = "prescriptions",
    security(("session" = [])), params(("id" = Uuid, Path)), request_body = PrescriptionDetails,
    responses(
        (status = 201, body = Prescription),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 422, body = ErrorBody),
    ))]
pub async fn create(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(patient_id): PathId,
    ApiJson(details): ApiJson<PrescriptionDetails>,
) -> Result<(StatusCode, Json<Prescription>), ApiError> {
    details.validate()?;
    let mut transaction = state.pool.begin().await?;
    lock_patient(&mut transaction, &nurse, patient_id, None).await?;
    let id = sqlx::query_scalar(
        "INSERT INTO prescriptions (patient_id, prescriber_name, prescribed_on, valid_until,
                                    notes, created_by)
         VALUES ($2, trim($3), $4, $5, nullif(trim($6), ''), $1) RETURNING id",
    )
    .bind(nurse.id)
    .bind(patient_id)
    .bind(&details.prescriber_name)
    .bind(details.prescribed_on)
    .bind(details.valid_until)
    .bind(details.notes.as_deref())
    .fetch_one(&mut *transaction)
    .await?;
    let target = Target::Prescription { id, patient_id };
    audit::record(&mut transaction, &nurse, Action::Create, target).await?;
    let prescription = find(&mut transaction, &nurse, id).await?;
    transaction.commit().await?;
    Ok((StatusCode::CREATED, Json(prescription)))
}

/// Get a link to upload the photo of one page. JPEG or HEIC, 10 MB at most,
/// with location and other metadata removed by the app first.
#[utoipa::path(post, path = "/v1/prescriptions/{id}/pages", tag = "prescriptions",
    security(("session" = [])), params(("id" = Uuid, Path)), request_body = NewPage,
    responses(
        (status = 201, body = PageUpload),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn add_page(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(prescription_id): PathId,
    ApiJson(page): ApiJson<NewPage>,
) -> Result<(StatusCode, Json<PageUpload>), ApiError> {
    let mut transaction = state.pool.begin().await?;
    let prescription = find(&mut transaction, &nurse, prescription_id).await?;
    let page_id = Uuid::new_v4();
    let key = format!("prescriptions/{}/{page_id}", prescription.patient_id);
    sqlx::query(
        "INSERT INTO prescription_pages (id, prescription_id, patient_id, object_key,
                                         content_type, created_by)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(page_id)
    .bind(prescription_id)
    .bind(prescription.patient_id)
    .bind(&key)
    .bind(page.content_type.as_str())
    .bind(nurse.id)
    .execute(&mut *transaction)
    .await?;
    let target = Target::PrescriptionPage {
        id: page_id,
        patient_id: prescription.patient_id,
    };
    audit::record(&mut transaction, &nurse, Action::Create, target).await?;
    let upload_url = state
        .photos
        .upload_url(&key, page.content_type.as_str(), LINK_LIFETIME)
        .await?;
    transaction.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(PageUpload {
            page_id,
            upload_url,
            expires_at: OffsetDateTime::now_utc() + LINK_LIFETIME,
        }),
    ))
}

/// Check the uploaded photo and add the page to the prescription. A photo that
/// is missing, too large or not of its type is removed and refused.
#[utoipa::path(post, path = "/v1/prescription-pages/{id}/complete", tag = "prescriptions",
    security(("session" = [])), params(("id" = Uuid, Path)),
    responses(
        (status = 200, body = Page),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 422, body = ErrorBody),
    ))]
pub async fn complete_page(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(id): PathId,
) -> Result<Json<Page>, ApiError> {
    let mut transaction = state.pool.begin().await?;
    let (patient_id, key, content_type, uploaded, recent): (Uuid, String, String, bool, bool) =
        sqlx::query_as(
            "SELECT pg.patient_id, pg.object_key, pg.content_type, pg.uploaded_at IS NOT NULL,
                    pg.created_at > now() - make_interval(mins => $3)
             FROM prescription_pages pg
             JOIN patients p ON p.id = pg.patient_id
             JOIN group_members m ON m.group_id = p.group_id AND m.nurse_id = $1
             WHERE pg.id = $2
             FOR UPDATE OF pg",
        )
        .bind(nurse.id)
        .bind(id)
        .bind(UPLOAD_WINDOW_MINUTES)
        .fetch_optional(&mut *transaction)
        .await?
        .ok_or(ApiError::NotFound)?;
    if uploaded {
        return Err(ApiError::Conflict);
    }
    validate::check(recent, "This upload has expired. Add the page again.")?;
    let kind = match content_type.as_str() {
        "image/heic" => PhotoType::Heic,
        _ => PhotoType::Jpeg,
    };
    let bytes = match state.photos.fetch(&key, MAX_PHOTO_BYTES).await? {
        Fetched::Missing => {
            return Err(ApiError::Validation("The photo hasn't been uploaded."));
        }
        Fetched::TooLarge => {
            state.photos.remove(&key).await?;
            return Err(ApiError::Validation("The photo is larger than 10 MB."));
        }
        Fetched::Bytes(bytes) if !kind.matches(&bytes) => {
            state.photos.remove(&key).await?;
            return Err(ApiError::Validation(
                "The file is not a JPEG or HEIC photo.",
            ));
        }
        Fetched::Bytes(bytes) => bytes,
    };
    let sha256: String = Sha256::digest(&bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let size = i32::try_from(bytes.len()).map_err(|_| ApiError::Internal("photo size"))?;
    sqlx::query(
        "UPDATE prescription_pages SET size_bytes = $2, sha256 = $3, uploaded_at = now()
         WHERE id = $1",
    )
    .bind(id)
    .bind(size)
    .bind(&sha256)
    .execute(&mut *transaction)
    .await?;
    let target = Target::PrescriptionPage { id, patient_id };
    audit::record(&mut transaction, &nurse, Action::Update, target).await?;
    transaction.commit().await?;
    Ok(Json(Page {
        id,
        content_type,
        size_bytes: size,
        sha256,
    }))
}

/// A short-lived link to view one page's photo. Each view is logged.
#[utoipa::path(get, path = "/v1/prescription-pages/{id}/photo", tag = "prescriptions",
    security(("session" = [])), params(("id" = Uuid, Path)),
    responses(
        (status = 200, body = PhotoLink),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn view_page(
    State(state): State<AppState>,
    nurse: CurrentNurse,
    PathId(id): PathId,
) -> Result<Json<PhotoLink>, ApiError> {
    let mut transaction = state.pool.begin().await?;
    let (patient_id, key): (Uuid, String) = sqlx::query_as(
        "SELECT pg.patient_id, pg.object_key FROM prescription_pages pg
         JOIN patients p ON p.id = pg.patient_id
         JOIN group_members m ON m.group_id = p.group_id AND m.nurse_id = $1
         WHERE pg.id = $2 AND pg.uploaded_at IS NOT NULL",
    )
    .bind(nurse.id)
    .bind(id)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(ApiError::NotFound)?;
    let target = Target::PrescriptionPage { id, patient_id };
    audit::record(&mut transaction, &nurse, Action::Read, target).await?;
    let url = state.photos.view_url(&key, LINK_LIFETIME).await?;
    transaction.commit().await?;
    Ok(Json(PhotoLink {
        url,
        expires_at: OffsetDateTime::now_utc() + LINK_LIFETIME,
    }))
}

async fn find(
    connection: &mut PgConnection,
    nurse: &CurrentNurse,
    id: Uuid,
) -> Result<Prescription, ApiError> {
    sqlx::query_as(concat!(
        prescription_select!(),
        " JOIN patients pa ON pa.id = p.patient_id
          JOIN group_members m ON m.group_id = pa.group_id AND m.nurse_id = $1
          WHERE p.id = $2"
    ))
    .bind(nurse.id)
    .bind(id)
    .fetch_optional(connection)
    .await?
    .ok_or(ApiError::NotFound)
}

/// Removes pages whose upload window passed without a completed photo, with
/// whatever was uploaded for them. Returns how many were removed.
pub async fn remove_expired_uploads(
    pool: &sqlx::PgPool,
    photos: &dyn crate::photos::PhotoStore,
) -> Result<u64, ApiError> {
    let expired: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT id, object_key FROM prescription_pages
         WHERE uploaded_at IS NULL AND created_at < now() - make_interval(mins => $1)
         ORDER BY created_at LIMIT 500",
    )
    .bind(UPLOAD_WINDOW_MINUTES)
    .fetch_all(pool)
    .await?;
    let mut removed = 0;
    for (id, key) in expired {
        // The object first: a row left behind is retried next time.
        photos.remove(&key).await?;
        removed +=
            sqlx::query("DELETE FROM prescription_pages WHERE id = $1 AND uploaded_at IS NULL")
                .bind(id)
                .execute(pool)
                .await?
                .rows_affected();
    }
    Ok(removed)
}
