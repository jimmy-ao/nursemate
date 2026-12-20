use std::sync::Arc;

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use nursemate_api::{
    AppState, app,
    auth::{DemoPasswordProvider, hash_password},
    openapi::ApiDoc,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use utoipa::OpenApi;
use uuid::Uuid;

const PASSWORD: &str = "demo-password-for-tests";

fn service(pool: &PgPool) -> Router {
    app(AppState {
        pool: pool.clone(),
        identity: Arc::new(DemoPasswordProvider::new(pool.clone()).unwrap()),
    })
}

async fn add_nurse(pool: &PgPool, name: &str) -> Uuid {
    let id = sqlx::query_scalar(
        "INSERT INTO nurses (first_name, last_name, email) VALUES ($1, 'Demo', $2) RETURNING id",
    )
    .bind(name)
    .bind(email(name))
    .fetch_one(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO demo_credentials VALUES ($1, $2)")
        .bind(id)
        .bind(hash_password(PASSWORD).unwrap())
        .execute(pool)
        .await
        .unwrap();
    id
}

async fn add_group(pool: &PgPool, name: &str, members: &[Uuid]) -> Uuid {
    let id = sqlx::query_scalar("INSERT INTO practice_groups (name) VALUES ($1) RETURNING id")
        .bind(name)
        .fetch_one(pool)
        .await
        .unwrap();
    for member in members {
        sqlx::query("INSERT INTO group_members (group_id, nurse_id) VALUES ($1, $2)")
            .bind(id)
            .bind(member)
            .execute(pool)
            .await
            .unwrap();
    }
    id
}

fn email(name: &str) -> String {
    format!("{}@example.com", name.to_lowercase())
}

async fn send(
    service: &Router,
    method: Method,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut request = Request::builder().method(method).uri(path);
    if let Some(token) = token {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let request = match body {
        Some(body) => request
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string())),
        None => request.body(Body::empty()),
    }
    .unwrap();
    let response = service.clone().oneshot(request).await.unwrap();
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    assert!(response.headers().contains_key("x-request-id"));
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn attempt(service: &Router, name: &str, password: &str) -> (StatusCode, Value) {
    let body = json!({ "email": email(name), "password": password });
    send(service, Method::POST, "/v1/session", None, Some(body)).await
}

async fn sign_in(service: &Router, name: &str) -> String {
    let (status, body) = attempt(service, name, PASSWORD).await;
    assert_eq!(status, StatusCode::CREATED);
    body["token"].as_str().unwrap().to_owned()
}

#[sqlx::test]
async fn every_private_route_needs_a_session(pool: PgPool) {
    let service = service(&pool);
    let nurse = format!("/v1/nurses/{}", Uuid::new_v4());
    let patient = format!("/v1/patients/{}", Uuid::new_v4());
    for (method, path) in [
        (Method::DELETE, "/v1/session"),
        (Method::GET, "/v1/me"),
        (Method::PATCH, "/v1/me"),
        (Method::GET, "/v1/nurses"),
        (Method::GET, nurse.as_str()),
        (Method::GET, "/v1/groups"),
        (Method::GET, "/v1/patients"),
        (Method::POST, "/v1/patients"),
        (Method::GET, patient.as_str()),
        (Method::PUT, patient.as_str()),
        (Method::POST, &format!("{patient}/archive")),
        (Method::POST, &format!("{patient}/restore")),
        (Method::GET, &format!("{patient}/health")),
        (Method::PUT, &format!("{patient}/health/contacts")),
        (Method::POST, &format!("{patient}/health/items")),
        (
            Method::PUT,
            &format!("{patient}/health/items/{}", Uuid::new_v4()),
        ),
        (
            Method::DELETE,
            &format!("{patient}/health/items/{}", Uuid::new_v4()),
        ),
    ] {
        for token in [None, Some("not-a-token")] {
            let (status, body) = send(&service, method.clone(), path, token, None).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {path}");
            assert_eq!(body["code"], "unauthorized");
        }
    }
}

#[sqlx::test]
async fn signing_out_ends_the_session(pool: PgPool) {
    let nurse = add_nurse(&pool, "Camille").await;
    let service = service(&pool);
    let token = sign_in(&service, "Camille").await;
    let (status, body) = send(&service, Method::GET, "/v1/me", Some(&token), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["id"], nurse.to_string());

    let (status, _) = send(&service, Method::DELETE, "/v1/session", Some(&token), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = send(&service, Method::GET, "/v1/me", Some(&token), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn expired_sessions_are_rejected(pool: PgPool) {
    add_nurse(&pool, "Camille").await;
    let service = service(&pool);
    let token = sign_in(&service, "Camille").await;
    sqlx::query(
        "UPDATE sessions SET created_at = now() - interval '2 hours',
                             expires_at = now() - interval '1 hour'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let (status, _) = send(&service, Method::GET, "/v1/me", Some(&token), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn a_wrong_password_and_an_unknown_email_look_the_same(pool: PgPool) {
    add_nurse(&pool, "Camille").await;
    let service = service(&pool);
    let wrong = attempt(&service, "Camille", "wrong").await;
    let unknown = attempt(&service, "Nobody", "wrong").await;
    assert_eq!(wrong.0, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong, unknown);
}

#[sqlx::test]
async fn repeated_failures_pause_sign_in(pool: PgPool) {
    add_nurse(&pool, "Camille").await;
    let service = service(&pool);
    for _ in 0..5 {
        attempt(&service, "Camille", "wrong").await;
    }
    let (status, _) = attempt(&service, "Camille", PASSWORD).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test]
async fn nurses_only_see_people_in_their_groups(pool: PgPool) {
    let camille = add_nurse(&pool, "Camille").await;
    let sacha = add_nurse(&pool, "Sacha").await;
    let outsider = add_nurse(&pool, "Noa").await;
    let shared = add_group(&pool, "Shared", &[camille, sacha]).await;
    add_group(&pool, "Other", &[outsider]).await;
    let service = service(&pool);
    let token = sign_in(&service, "Camille").await;

    let (_, nurses) = send(&service, Method::GET, "/v1/nurses", Some(&token), None).await;
    let ids: Vec<_> = nurses
        .as_array()
        .unwrap()
        .iter()
        .map(|n| &n["id"])
        .collect();
    assert_eq!(ids, [&json!(camille), &json!(sacha)]);

    let (_, groups) = send(&service, Method::GET, "/v1/groups", Some(&token), None).await;
    assert_eq!(groups.as_array().unwrap().len(), 1);
    assert_eq!(groups[0]["id"], json!(shared));

    for (id, expected) in [(sacha, StatusCode::OK), (outsider, StatusCode::NOT_FOUND)] {
        let path = format!("/v1/nurses/{id}");
        let (status, _) = send(&service, Method::GET, &path, Some(&token), None).await;
        assert_eq!(status, expected);
    }
}

#[sqlx::test]
async fn profile_changes_are_saved_and_audited(pool: PgPool) {
    let nurse = add_nurse(&pool, "Camille").await;
    let service = service(&pool);
    let token = sign_in(&service, "Camille").await;
    let change = json!({ "phone_number": "+33199000009", "location": { "city": "Ville-Démo" } });
    let (status, body) = send(
        &service,
        Method::PATCH,
        "/v1/me",
        Some(&token),
        Some(change),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["phone_number"], "+33199000009");
    assert_eq!(body["location"]["city"], "Ville-Démo");
    assert_eq!(body["first_name"], "Camille");

    let actions: Vec<String> =
        sqlx::query_scalar("SELECT action FROM audit_log WHERE actor_nurse_id = $1 ORDER BY id")
            .bind(nurse)
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(actions, ["sign_in", "update"]);
}

#[sqlx::test]
async fn invalid_profile_changes_are_rejected(pool: PgPool) {
    add_nurse(&pool, "Camille").await;
    let service = service(&pool);
    let token = sign_in(&service, "Camille").await;
    for (change, expected) in [
        (
            json!({ "first_name": "  " }),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            json!({ "phone_number": "0199000001" }),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            json!({ "email": "new@example.com" }),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        let (status, _) = send(
            &service,
            Method::PATCH,
            "/v1/me",
            Some(&token),
            Some(change),
        )
        .await;
        assert_eq!(status, expected);
    }
}

#[sqlx::test]
async fn the_audit_log_cannot_be_changed(pool: PgPool) {
    add_nurse(&pool, "Camille").await;
    sign_in(&service(&pool), "Camille").await;
    for statement in [
        "UPDATE audit_log SET action = 'x'",
        "DELETE FROM audit_log",
        "TRUNCATE audit_log",
    ] {
        assert!(sqlx::query(statement).execute(&pool).await.is_err());
    }
}

fn demo_patient(extra: Value) -> Value {
    let mut patient = json!({
        "first_name": "Patient",
        "last_name": "Fictif",
        "birth_date": "1940-01-01",
        "location": {
            "street": "1 rue de l'Exemple", "postal_code": "00000",
            "city": "Ville-Démo", "country": "France"
        }
    });
    for (key, value) in extra.as_object().unwrap() {
        patient[key] = value.clone();
    }
    patient
}

/// A signed-in nurse with one patient, and another nurse outside the group.
struct Practice {
    service: Router,
    group: Uuid,
    token: String,
    outsider: String,
    /// Path of the patient.
    patient: String,
}

impl Practice {
    async fn new(pool: &PgPool) -> Self {
        let camille = add_nurse(pool, "Camille").await;
        let noa = add_nurse(pool, "Noa").await;
        let group = add_group(pool, "Demo", &[camille]).await;
        add_group(pool, "Other", &[noa]).await;
        let service = service(pool);
        let token = sign_in(&service, "Camille").await;
        let outsider = sign_in(&service, "Noa").await;
        let body = demo_patient(json!({ "group_id": group }));
        let (status, created) = send(
            &service,
            Method::POST,
            "/v1/patients",
            Some(&token),
            Some(body),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(created["version"], 1);
        let patient = format!("/v1/patients/{}", created["id"].as_str().unwrap());
        Self {
            service,
            group,
            token,
            outsider,
            patient,
        }
    }

    async fn send(&self, method: Method, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        send(&self.service, method, path, Some(&self.token), body).await
    }
}

#[sqlx::test]
async fn other_groups_cannot_reach_a_patient(pool: PgPool) {
    let practice = Practice::new(&pool).await;
    let path = &practice.patient;
    let allergy = json!({ "kind": "allergy", "substance": "Pollen", "severity": "mild" });
    let (_, item) = practice
        .send(
            Method::POST,
            &format!("{path}/health/items"),
            Some(allergy.clone()),
        )
        .await;
    let item = format!("{path}/health/items/{}", item["id"].as_str().unwrap());
    let contacts = json!({ "version": 1, "notes": "x" });

    for (method, path, body) in [
        (Method::GET, path.clone(), None),
        (
            Method::PUT,
            path.clone(),
            Some(demo_patient(json!({ "version": 1 }))),
        ),
        (Method::POST, format!("{path}/archive"), None),
        (Method::POST, format!("{path}/restore"), None),
        (Method::GET, format!("{path}/health"), None),
        (
            Method::PUT,
            format!("{path}/health/contacts"),
            Some(contacts),
        ),
        (
            Method::POST,
            format!("{path}/health/items"),
            Some(allergy.clone()),
        ),
        (Method::PUT, item.clone(), Some(allergy.clone())),
        (Method::DELETE, item.clone(), None),
        (
            Method::POST,
            "/v1/patients".to_owned(),
            Some(demo_patient(json!({ "group_id": practice.group }))),
        ),
    ] {
        let token = Some(practice.outsider.as_str());
        let (status, _) = send(&practice.service, method.clone(), &path, token, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {path}");
    }
    let token = Some(practice.outsider.as_str());
    let (_, list) = send(&practice.service, Method::GET, "/v1/patients", token, None).await;
    assert_eq!(list, json!([]));
}

#[sqlx::test]
async fn an_outdated_change_is_refused_and_old_versions_are_kept(pool: PgPool) {
    let practice = Practice::new(&pool).await;
    let path = &practice.patient;
    let change = demo_patient(json!({ "version": 1, "last_name": "Corrigé" }));
    let (status, patient) = practice.send(Method::PUT, path, Some(change.clone())).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(patient["last_name"], "Corrigé");
    assert_eq!(patient["version"], 2);

    let (status, body) = practice.send(Method::PUT, path, Some(change)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "conflict");
    let contacts = json!({ "version": 1, "notes": "x" });
    let (status, _) = practice
        .send(
            Method::PUT,
            &format!("{path}/health/contacts"),
            Some(contacts),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let previous: Vec<String> =
        sqlx::query_scalar("SELECT previous ->> 'last_name' FROM record_history")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(previous, ["Fictif"]);
    let erase = sqlx::query("DELETE FROM record_history")
        .execute(&pool)
        .await;
    assert!(erase.is_err());
}

#[sqlx::test]
async fn archived_patients_leave_the_current_list(pool: PgPool) {
    let practice = Practice::new(&pool).await;
    for (action, current, archived) in [("archive", 0, 1), ("restore", 1, 0)] {
        let path = format!("{}/{action}", practice.patient);
        let (status, patient) = practice.send(Method::POST, &path, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(patient["archived"], action == "archive");
        for (path, count) in [
            ("/v1/patients", current),
            ("/v1/patients?archived=true", archived),
        ] {
            let (_, list) = practice.send(Method::GET, path, None).await;
            assert_eq!(
                list.as_array().unwrap().len(),
                count,
                "{path} after {action}"
            );
        }
    }
}

#[sqlx::test]
async fn health_information_can_be_added_corrected_and_removed(pool: PgPool) {
    let practice = Practice::new(&pool).await;
    let health = format!("{}/health", practice.patient);
    let contacts = json!({
        "version": 1,
        "general_practitioner": { "name": "Dr Fictif", "phone": "+33199000010" },
        "emergency_contact": { "name": "Proche Fictif", "phone": "+33199000011" },
        "notes": null
    });
    let (status, record) = practice
        .send(Method::PUT, &format!("{health}/contacts"), Some(contacts))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(record["version"], 2);

    let items = format!("{health}/items");
    let mut ids = Vec::new();
    for item in [
        json!({ "kind": "allergy", "substance": "Pollen", "severity": "severe" }),
        json!({ "kind": "condition", "name": "Exemple", "since": "2020-05-01" }),
        json!({ "kind": "medication", "name": "Placebo", "start_date": "2026-01-01" }),
    ] {
        let (status, created) = practice.send(Method::POST, &items, Some(item)).await;
        assert_eq!(status, StatusCode::CREATED);
        ids.push(created["id"].as_str().unwrap().to_owned());
    }
    let allergy = format!("{items}/{}", ids[0]);
    let mild = json!({ "kind": "allergy", "substance": "Pollen", "severity": "mild" });
    let (status, _) = practice.send(Method::PUT, &allergy, Some(mild)).await;
    assert_eq!(status, StatusCode::OK);
    let other_kind = json!({ "kind": "condition", "name": "Exemple" });
    let (status, _) = practice.send(Method::PUT, &allergy, Some(other_kind)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = practice
        .send(Method::DELETE, &format!("{items}/{}", ids[2]), None)
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (_, record) = practice.send(Method::GET, &health, None).await;
    assert_eq!(
        record["care_contacts"]["general_practitioner"]["name"],
        "Dr Fictif"
    );
    assert_eq!(record["items"].as_array().unwrap().len(), 2);
    assert_eq!(record["items"][0]["details"]["severity"], "mild");
    assert_eq!(record["items"][1]["details"]["since"], "2020-05-01");

    let history: Vec<String> = sqlx::query_scalar(
        "SELECT operation FROM record_history WHERE table_name = 'health_items' ORDER BY id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(history, ["UPDATE", "DELETE"]);
}

#[sqlx::test]
async fn invalid_patient_data_is_rejected(pool: PgPool) {
    let practice = Practice::new(&pool).await;
    let group = practice.group;
    for extra in [
        json!({ "group_id": group, "first_name": " " }),
        json!({ "group_id": group, "birth_date": "2999-01-01" }),
        json!({ "group_id": group, "birth_date": "1800-01-01" }),
    ] {
        let (status, _) = practice
            .send(Method::POST, "/v1/patients", Some(demo_patient(extra)))
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let items = format!("{}/health/items", practice.patient);
    for (item, expected) in [
        (
            json!({ "kind": "medication", "name": "Placebo",
                    "start_date": "2026-02-01", "end_date": "2026-01-01" }),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            json!({ "kind": "unknown", "name": "x" }),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({ "kind": "allergy", "substance": "x", "severity": "mild", "extra": 1 }),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        let (status, _) = practice.send(Method::POST, &items, Some(item)).await;
        assert_eq!(status, expected);
    }
}

#[sqlx::test]
async fn every_access_to_a_patient_is_logged(pool: PgPool) {
    let practice = Practice::new(&pool).await;
    let path = &practice.patient;
    practice.send(Method::GET, "/v1/patients", None).await;
    practice.send(Method::GET, path, None).await;
    practice
        .send(Method::GET, &format!("{path}/health"), None)
        .await;
    practice
        .send(Method::POST, &format!("{path}/archive"), None)
        .await;

    let entries: Vec<(String, String)> = sqlx::query_as(
        "SELECT action, entity_type FROM audit_log WHERE patient_id = $1 ORDER BY id",
    )
    .bind(Uuid::parse_str(path.rsplit('/').next().unwrap()).unwrap())
    .fetch_all(&pool)
    .await
    .unwrap();
    let entries: Vec<_> = entries
        .iter()
        .map(|(a, e)| (a.as_str(), e.as_str()))
        .collect();
    assert_eq!(
        entries,
        [
            ("create", "patient"),
            ("list", "patient"),
            ("read", "patient"),
            ("read", "health"),
            ("archive", "patient"),
        ]
    );
}

#[test]
fn the_committed_contract_is_current() {
    let committed: Value = serde_json::from_str(include_str!("../openapi.json")).unwrap();
    assert_eq!(
        committed,
        serde_json::to_value(ApiDoc::openapi()).unwrap(),
        "run: cargo run --bin openapi > openapi.json"
    );
}
