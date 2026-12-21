pub mod cares;
pub mod groups;
pub mod handovers;
pub mod health;
pub mod health_records;
pub mod nurses;
pub mod patients;
pub mod prescriptions;
pub mod session;
pub mod treatments;

use axum::{
    Router,
    routing::{delete, get, patch, post, put},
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
        .route(
            "/v1/me",
            get(nurses::me)
                .patch(nurses::update_me)
                .delete(nurses::delete_me),
        )
        .route("/v1/nurses", get(nurses::list))
        .route("/v1/nurses/{id}", get(nurses::show))
        .route("/v1/groups", get(groups::list).post(groups::create))
        .route("/v1/groups/{id}/invites", post(groups::invite))
        .route("/v1/groups/{id}", patch(groups::update))
        .route("/v1/groups/{id}/leave", post(groups::leave))
        .route(
            "/v1/groups/{id}/members/{nurse_id}",
            delete(groups::remove_member),
        )
        .route("/v1/invites/accept", post(groups::accept))
        .route("/v1/patients", get(patients::list).post(patients::create))
        .route(
            "/v1/patients/{id}",
            get(patients::show).put(patients::update),
        )
        .route("/v1/patients/{id}/archive", post(patients::archive))
        .route("/v1/patients/{id}/restore", post(patients::restore))
        .route(
            "/v1/patients/{id}/treatments",
            get(treatments::list).post(treatments::create),
        )
        .route(
            "/v1/treatments/{id}",
            get(treatments::show).put(treatments::update),
        )
        .route("/v1/treatments/{id}/cares", post(cares::schedule))
        .route("/v1/cares", get(cares::calendar))
        .route(
            "/v1/patients/{id}/handovers",
            get(handovers::list).post(handovers::create),
        )
        .route("/v1/handovers/unread", get(handovers::unread))
        .route("/v1/handovers/unread/count", get(handovers::unread_count))
        .route(
            "/v1/patients/{id}/prescriptions",
            get(prescriptions::list).post(prescriptions::create),
        )
        .route(
            "/v1/prescriptions/{id}/pages",
            post(prescriptions::add_page),
        )
        .route(
            "/v1/prescription-pages/{id}/complete",
            post(prescriptions::complete_page),
        )
        .route(
            "/v1/prescription-pages/{id}/photo",
            get(prescriptions::view_page),
        )
        .route("/v1/handovers/{id}/read", post(handovers::mark_read))
        .route("/v1/cares/{id}", put(cares::update))
        .route("/v1/patients/{id}/health", get(health_records::show))
        .route(
            "/v1/patients/{id}/health/contacts",
            put(health_records::update_contacts),
        )
        .route(
            "/v1/patients/{id}/health/items",
            post(health_records::add_item),
        )
        .route(
            "/v1/patients/{id}/health/items/{item_id}",
            put(health_records::update_item).delete(health_records::remove_item),
        )
}
