//! Sign-in and sessions.
//!
//! [`IdentityProvider`] proves who a nurse is. The build phase uses demo
//! passwords; Pro Santé Connect (OIDC) can replace it without touching sessions
//! or request handlers.

use argon2::{
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{
        SaltString,
        rand_core::{OsRng, RngCore},
    },
};
use async_trait::async_trait;
use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts},
};
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool};
use time::{Duration, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{AppState, error::ApiError, request_log::RequestId};

const SESSION_HOURS: i64 = 12;
const MAX_FAILURES: i64 = 5;
const MAX_PASSWORD_BYTES: usize = 256;

/// What a nurse presents to sign in.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Credentials {
    #[schema(example = "camille.demo@example.com")]
    pub email: String,
    #[schema(format = "password")]
    pub password: String,
}

#[async_trait]
pub trait IdentityProvider: Send + Sync {
    /// Returns the id of the nurse these credentials belong to.
    async fn authenticate(&self, credentials: Credentials) -> Result<Uuid, ApiError>;
}

/// Build-phase sign-in with a password. Never enabled in production.
pub struct DemoPasswordProvider {
    pool: PgPool,
    /// Checked when the email is unknown, so timing does not reveal accounts.
    decoy_hash: String,
}

impl DemoPasswordProvider {
    pub fn new(pool: PgPool) -> Result<Self, ApiError> {
        Ok(Self {
            pool,
            decoy_hash: hash_password(&new_token())?,
        })
    }
}

#[async_trait]
impl IdentityProvider for DemoPasswordProvider {
    async fn authenticate(&self, credentials: Credentials) -> Result<Uuid, ApiError> {
        let Credentials { email, password } = credentials;
        if password.len() > MAX_PASSWORD_BYTES {
            return Err(ApiError::InvalidCredentials);
        }
        let email = email.trim().to_lowercase();
        let email_sha256 = sha256(&email);

        let failures: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM sign_in_failures
             WHERE email_sha256 = $1 AND failed_at > now() - interval '15 minutes'",
        )
        .bind(&email_sha256)
        .fetch_one(&self.pool)
        .await?;
        if failures >= MAX_FAILURES {
            return Err(ApiError::TooManyAttempts);
        }

        let account: Option<(Uuid, String)> = sqlx::query_as(
            "SELECT n.id, c.password_hash
             FROM nurses n JOIN demo_credentials c ON c.nurse_id = n.id
             WHERE n.email = $1",
        )
        .bind(&email)
        .fetch_optional(&self.pool)
        .await?;
        let (nurse_id, hash) = match account {
            Some((id, hash)) => (Some(id), hash),
            None => (None, self.decoy_hash.clone()),
        };
        // Argon2 is slow on purpose, so keep it off the async threads.
        let matches = tokio::task::spawn_blocking(move || verify_password(&password, &hash))
            .await
            .map_err(|_| ApiError::Internal("password check stopped"))?;

        match nurse_id {
            Some(id) if matches => {
                sqlx::query("DELETE FROM sign_in_failures WHERE email_sha256 = $1")
                    .bind(&email_sha256)
                    .execute(&self.pool)
                    .await?;
                Ok(id)
            }
            _ => {
                sqlx::query("INSERT INTO sign_in_failures (email_sha256) VALUES ($1)")
                    .bind(&email_sha256)
                    .execute(&self.pool)
                    .await?;
                Err(ApiError::InvalidCredentials)
            }
        }
    }
}

pub fn hash_password(password: &str) -> Result<String, ApiError> {
    Argon2::default()
        .hash_password(password.as_bytes(), &SaltString::generate(&mut OsRng))
        .map(|hash| hash.to_string())
        .map_err(|_| ApiError::Internal("password hashing failed"))
}

fn verify_password(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|parsed| {
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok()
    })
}

/// Starts a session and returns its token, which is never stored.
pub async fn start_session(
    connection: &mut PgConnection,
    nurse_id: Uuid,
) -> Result<(String, OffsetDateTime), ApiError> {
    let token = new_token();
    let expires_at = OffsetDateTime::now_utc() + Duration::hours(SESSION_HOURS);
    sqlx::query("INSERT INTO sessions (token_sha256, nurse_id, expires_at) VALUES ($1, $2, $3)")
        .bind(sha256(&token))
        .bind(nurse_id)
        .bind(expires_at)
        .execute(connection)
        .await?;
    Ok((token, expires_at))
}

pub async fn end_session(
    connection: &mut PgConnection,
    nurse: &CurrentNurse,
) -> Result<(), ApiError> {
    sqlx::query("UPDATE sessions SET revoked_at = now() WHERE token_sha256 = $1")
        .bind(&nurse.token_sha256)
        .execute(connection)
        .await?;
    Ok(())
}

/// The signed-in nurse. Any handler that takes this requires a valid session.
#[derive(Clone)]
pub struct CurrentNurse {
    pub id: Uuid,
    pub request_id: Uuid,
    token_sha256: Vec<u8>,
}

impl CurrentNurse {
    /// For the sign-in request itself, where no session was presented.
    pub fn signing_in(id: Uuid, request_id: RequestId) -> Self {
        Self {
            id,
            request_id: request_id.0,
            token_sha256: Vec::new(),
        }
    }
}

impl FromRequestParts<AppState> for CurrentNurse {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .ok_or(ApiError::Unauthorized)?;
        let token_sha256 = sha256(token);
        let id = sqlx::query_scalar(
            "SELECT nurse_id FROM sessions
             WHERE token_sha256 = $1 AND revoked_at IS NULL AND expires_at > now()",
        )
        .bind(&token_sha256)
        .fetch_optional(&state.pool)
        .await?
        .ok_or(ApiError::Unauthorized)?;
        let RequestId(request_id) = parts
            .extensions
            .get()
            .copied()
            .ok_or(ApiError::Internal("request id missing"))?;
        Ok(Self {
            id,
            request_id,
            token_sha256,
        })
    }
}

fn new_token() -> String {
    let mut bytes = [0_u8; 32];
    OsRng.fill_bytes(&mut bytes);
    BASE64_URL_SAFE_NO_PAD.encode(bytes)
}

pub(crate) fn sha256(value: &str) -> Vec<u8> {
    Sha256::digest(value.as_bytes()).to_vec()
}
