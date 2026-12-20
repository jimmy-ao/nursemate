use axum::{Extension, Json, extract::State, http::StatusCode};
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::{
    AppState,
    audit::{self, Action, Entity},
    auth::{self, Credentials, CurrentNurse},
    error::{ApiError, ErrorBody},
    extract::ApiJson,
    request_log::RequestId,
};

#[derive(Serialize, ToSchema)]
pub struct Session {
    /// Send as `Authorization: Bearer <token>`.
    pub token: String,
    #[serde(with = "time::serde::rfc3339")]
    pub expires_at: OffsetDateTime,
}

/// Sign in and start a session.
#[utoipa::path(post, path = "/v1/session", tag = "session", request_body = Credentials,
    responses(
        (status = 201, body = Session),
        (status = 401, body = ErrorBody),
        (status = 429, body = ErrorBody),
    ))]
pub async fn sign_in(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    ApiJson(credentials): ApiJson<Credentials>,
) -> Result<(StatusCode, Json<Session>), ApiError> {
    let nurse_id = state.identity.authenticate(credentials).await?;
    let nurse = CurrentNurse::signing_in(nurse_id, request_id);
    let mut transaction = state.pool.begin().await?;
    let (token, expires_at) = auth::start_session(&mut transaction, nurse_id).await?;
    audit::record(
        &mut transaction,
        &nurse,
        Action::SignIn,
        Entity::Nurse,
        nurse_id,
    )
    .await?;
    transaction.commit().await?;
    Ok((StatusCode::CREATED, Json(Session { token, expires_at })))
}

/// Sign out and end the session.
#[utoipa::path(delete, path = "/v1/session", tag = "session", security(("session" = [])),
    responses((status = 204), (status = 401, body = ErrorBody)))]
pub async fn sign_out(
    State(state): State<AppState>,
    nurse: CurrentNurse,
) -> Result<StatusCode, ApiError> {
    let mut transaction = state.pool.begin().await?;
    auth::end_session(&mut transaction, &nurse).await?;
    audit::record(
        &mut transaction,
        &nurse,
        Action::SignOut,
        Entity::Nurse,
        nurse.id,
    )
    .await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
