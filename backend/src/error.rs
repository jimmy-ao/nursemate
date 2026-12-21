//! The one error type handlers return, and its JSON form.

use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;
use thiserror::Error;
use utoipa::ToSchema;

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("The request is not valid.")]
    BadRequest,
    #[error("{0}")]
    Validation(&'static str),
    #[error("Sign in to continue.")]
    Unauthorized,
    #[error("The email or password is incorrect.")]
    InvalidCredentials,
    #[error("Too many attempts. Try again in a few minutes.")]
    TooManyAttempts,
    #[error("Not found.")]
    NotFound,
    #[error("Someone else changed this since you opened it. Reload and try again.")]
    Conflict,
    /// The request is valid, but the current state refuses it; clients tell
    /// these apart by code.
    #[error("{message}")]
    Refused {
        code: &'static str,
        message: &'static str,
    },
    #[error("Something went wrong. Try again.")]
    Database(#[from] sqlx::Error),
    #[error("Something went wrong. Try again.")]
    Internal(&'static str),
}

/// Body of every error response.
#[derive(Serialize, ToSchema)]
pub struct ErrorBody {
    /// Stable code for clients to act on.
    #[schema(example = "validation_failed")]
    pub code: &'static str,
    /// Plain-language explanation.
    pub message: String,
}

impl ApiError {
    fn parts(&self) -> (StatusCode, &'static str) {
        match self {
            Self::BadRequest => (StatusCode::BAD_REQUEST, "bad_request"),
            Self::Validation(_) => (StatusCode::UNPROCESSABLE_ENTITY, "validation_failed"),
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
            Self::InvalidCredentials => (StatusCode::UNAUTHORIZED, "invalid_credentials"),
            Self::TooManyAttempts => (StatusCode::TOO_MANY_REQUESTS, "too_many_attempts"),
            Self::NotFound => (StatusCode::NOT_FOUND, "not_found"),
            Self::Conflict => (StatusCode::CONFLICT, "conflict"),
            Self::Refused { code, .. } => (StatusCode::CONFLICT, code),
            Self::Database(_) | Self::Internal(_) => {
                (StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
            }
        }
    }

    fn log(&self) {
        match self {
            // PostgreSQL messages can quote the offending value, which may be
            // personal data, so only the code and constraint name are logged.
            Self::Database(sqlx::Error::Database(error)) => tracing::error!(
                code = error.code().as_deref(),
                constraint = error.constraint(),
                "database rejected a query"
            ),
            Self::Database(sqlx::Error::PoolTimedOut) => {
                tracing::error!("no database connection available");
            }
            Self::Database(_) => tracing::error!("database query failed"),
            Self::Internal(context) => tracing::error!(context, "internal error"),
            _ => {}
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        self.log();
        let (status, code) = self.parts();
        let body = Json(ErrorBody {
            code,
            message: self.to_string(),
        });
        if status == StatusCode::UNAUTHORIZED {
            (status, [(header::WWW_AUTHENTICATE, "Bearer")], body).into_response()
        } else {
            (status, body).into_response()
        }
    }
}
