//! Append-only record of who accessed or changed what. Never holds field values.

use sqlx::PgConnection;
use uuid::Uuid;

use crate::{auth::CurrentNurse, error::ApiError};

#[derive(Clone, Copy, Debug)]
pub enum Action {
    SignIn,
    SignOut,
    /// Shown as one line of a list.
    List,
    Read,
    Create,
    Update,
    Delete,
    Archive,
    Restore,
    /// Joined a practice.
    Join,
    /// Left a practice.
    Leave,
    /// Took another nurse out of a practice: one entry for the practice and one for the nurse.
    RemoveMember,
}

impl Action {
    fn as_str(self) -> &'static str {
        match self {
            Self::SignIn => "sign_in",
            Self::SignOut => "sign_out",
            Self::List => "list",
            Self::Read => "read",
            Self::Create => "create",
            Self::Update => "update",
            Self::Delete => "delete",
            Self::Archive => "archive",
            Self::Restore => "restore",
            Self::Join => "join",
            Self::Leave => "leave",
            Self::RemoveMember => "remove_member",
        }
    }
}

/// The record an action touched.
#[derive(Clone, Copy, Debug)]
pub enum Target {
    Nurse(Uuid),
    /// A practice (group of nurses).
    Group(Uuid),
    Invite(Uuid),
    /// Identity and address.
    Patient(Uuid),
    /// The patient's health information as a whole.
    Health(Uuid),
    HealthItem {
        id: Uuid,
        patient_id: Uuid,
    },
    /// The patient's treatments as a whole.
    Treatments(Uuid),
    Treatment {
        id: Uuid,
        patient_id: Uuid,
    },
    Care {
        id: Uuid,
        patient_id: Uuid,
    },
    /// The patient's prescriptions as a whole.
    Prescriptions(Uuid),
    Prescription {
        id: Uuid,
        patient_id: Uuid,
    },
    PrescriptionPage {
        id: Uuid,
        patient_id: Uuid,
    },
    /// The patient's handover notes as a whole.
    Handovers(Uuid),
    Handover {
        id: Uuid,
        patient_id: Uuid,
    },
}

impl Target {
    fn parts(self) -> (&'static str, Uuid, Option<Uuid>) {
        match self {
            Self::Nurse(id) => ("nurse", id, None),
            Self::Group(id) => ("group", id, None),
            Self::Invite(id) => ("practice_invite", id, None),
            Self::Patient(id) => ("patient", id, Some(id)),
            Self::Health(id) => ("health", id, Some(id)),
            Self::HealthItem { id, patient_id } => ("health_item", id, Some(patient_id)),
            Self::Treatments(id) => ("treatments", id, Some(id)),
            Self::Treatment { id, patient_id } => ("treatment", id, Some(patient_id)),
            Self::Care { id, patient_id } => ("care", id, Some(patient_id)),
            Self::Prescriptions(id) => ("prescriptions", id, Some(id)),
            Self::Prescription { id, patient_id } => ("prescription", id, Some(patient_id)),
            Self::PrescriptionPage { id, patient_id } => {
                ("prescription_page", id, Some(patient_id))
            }
            Self::Handovers(id) => ("handovers", id, Some(id)),
            Self::Handover { id, patient_id } => ("handover", id, Some(patient_id)),
        }
    }
}

/// Pass the transaction that makes the change, so neither is saved without the other.
pub async fn record(
    connection: &mut PgConnection,
    actor: &CurrentNurse,
    action: Action,
    target: Target,
) -> Result<(), ApiError> {
    let (entity_type, entity_id, patient_id) = target.parts();
    sqlx::query(
        "INSERT INTO audit_log
            (actor_nurse_id, action, entity_type, entity_id, patient_id, request_id)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(actor.id)
    .bind(action.as_str())
    .bind(entity_type)
    .bind(entity_id)
    .bind(patient_id)
    .bind(actor.request_id)
    .execute(connection)
    .await?;
    Ok(())
}

/// One entry for each patient shown in a list.
pub async fn record_listed_patients(
    connection: &mut PgConnection,
    actor: &CurrentNurse,
    patient_ids: &[Uuid],
) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO audit_log
            (actor_nurse_id, action, entity_type, entity_id, patient_id, request_id)
         SELECT $1, $2, 'patient', id, id, $3 FROM unnest($4::uuid[]) AS id",
    )
    .bind(actor.id)
    .bind(Action::List.as_str())
    .bind(actor.request_id)
    .bind(patient_ids)
    .execute(connection)
    .await?;
    Ok(())
}
