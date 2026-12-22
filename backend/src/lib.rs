//! NurseMate API. Build phase: demo data only.

pub mod audit;
pub mod auth;
pub mod config;
pub mod database;
pub mod error;
pub mod extract;
pub mod openapi;
pub mod photos;
pub mod request_log;
pub mod routes;
mod validate;

use std::{sync::Arc, time::Duration};

use axum::{Router, http::StatusCode, middleware};
use sqlx::PgPool;
use tower_http::{limit::RequestBodyLimitLayer, timeout::TimeoutLayer};

use crate::{auth::IdentityProvider, photos::PhotoStore};

const MAX_BODY_BYTES: usize = 256 * 1024;
/// Long enough for a paused Aurora database to resume (about 15 seconds),
/// and shorter than API Gateway's 29-second limit.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(25);

/// Applied on start-up and by the tests.
pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!();

/// State shared by every request handler.
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub identity: Arc<dyn IdentityProvider>,
    pub photos: Arc<dyn PhotoStore>,
}

/// Builds the whole API, ready to serve.
pub fn app(state: AppState) -> Router {
    Router::new()
        .merge(routes::router())
        .fallback(|| async { error::ApiError::NotFound })
        .layer(RequestBodyLimitLayer::new(MAX_BODY_BYTES))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            REQUEST_TIMEOUT,
        ))
        .layer(middleware::from_fn(request_log::track))
        .with_state(state)
}
