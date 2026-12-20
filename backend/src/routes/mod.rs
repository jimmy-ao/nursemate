pub mod groups;
pub mod health;
pub mod nurses;
pub mod session;

use axum::{
    Router,
    routing::{get, post},
};

use crate::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health::live))
        .route("/health/ready", get(health::ready))
        .route(
            "/v1/session",
            post(session::sign_in).delete(session::sign_out),
        )
        .route("/v1/me", get(nurses::me).patch(nurses::update_me))
        .route("/v1/nurses", get(nurses::list))
        .route("/v1/nurses/{id}", get(nurses::show))
        .route("/v1/groups", get(groups::list))
}
