//! The API contract, written to `openapi.json` for the clients.

use utoipa::{
    Modify, OpenApi,
    openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
};

use crate::routes::{groups, health, nurses, session};

#[derive(OpenApi)]
#[openapi(
    info(title = "NurseMate API", description = "Build phase: demo data only."),
    paths(
        health::live,
        health::ready,
        session::sign_in,
        session::sign_out,
        nurses::me,
        nurses::update_me,
        nurses::list,
        nurses::show,
        groups::list,
    ),
    modifiers(&SessionSecurity)
)]
pub struct ApiDoc;

struct SessionSecurity;

impl Modify for SessionSecurity {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        openapi
            .components
            .get_or_insert_with(Default::default)
            .add_security_scheme(
                "session",
                SecurityScheme::Http(HttpBuilder::new().scheme(HttpAuthScheme::Bearer).build()),
            );
    }
}
