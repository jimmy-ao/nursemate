//! The API contract, written to `openapi.json` for the clients.

use utoipa::{
    Modify, OpenApi,
    openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
};

use crate::routes::{
    cares, groups, handovers, health, health_records, nurses, patients, prescriptions, session,
    treatments,
};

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
        nurses::delete_me,
        nurses::list,
        nurses::show,
        groups::list,
        groups::create,
        groups::invite,
        groups::accept,
        groups::leave,
        groups::update,
        groups::remove_member,
        patients::list,
        patients::create,
        patients::show,
        patients::update,
        patients::archive,
        patients::restore,
        health_records::show,
        health_records::update_contacts,
        health_records::add_item,
        health_records::update_item,
        health_records::remove_item,
        treatments::list,
        treatments::create,
        treatments::show,
        treatments::update,
        cares::calendar,
        cares::schedule,
        cares::update,
        handovers::list,
        handovers::unread,
        handovers::unread_count,
        handovers::create,
        handovers::mark_read,
        prescriptions::list,
        prescriptions::create,
        prescriptions::add_page,
        prescriptions::complete_page,
        prescriptions::view_page,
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
