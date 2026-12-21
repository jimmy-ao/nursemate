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
    photos::MemoryPhotoStore,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use utoipa::OpenApi;
use uuid::Uuid;

const PASSWORD: &str = "demo-password-for-tests";

fn service(pool: &PgPool) -> Router {
    service_with(pool, Arc::default())
}

fn service_with(pool: &PgPool, photos: Arc<MemoryPhotoStore>) -> Router {
    app(AppState {
        pool: pool.clone(),
        identity: Arc::new(DemoPasswordProvider::new(pool.clone()).unwrap()),
        photos,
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
        (
            Method::GET,
            "/v1/cares?from=2027-01-01T00:00:00Z&to=2027-01-02T00:00:00Z",
        ),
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
    photos: Arc<MemoryPhotoStore>,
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
        let photos = Arc::<MemoryPhotoStore>::default();
        let service = service_with(pool, photos.clone());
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
            photos,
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

impl Practice {
    async fn me(&self, token: &str) -> String {
        let (_, me) = send(&self.service, Method::GET, "/v1/me", Some(token), None).await;
        me["id"].as_str().unwrap().to_owned()
    }

    /// A week-long treatment, and the path of its cares.
    async fn treatment(&self) -> (String, String) {
        let plan = json!({
            "type": "injection",
            "action": "Injection sous-cutanée, flacon de démonstration",
            "duration_minutes": 15,
            "start_date": "2027-01-04",
            "end_date": "2027-01-10",
            "recurrence": { "times": ["08:00", "19:00"], "every_days": 1 },
        });
        let (status, treatment) = self
            .send(
                Method::POST,
                &format!("{}/treatments", self.patient),
                Some(plan),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{treatment}");
        let id = treatment["id"].as_str().unwrap();
        (
            format!("/v1/treatments/{id}"),
            format!("/v1/treatments/{id}/cares"),
        )
    }
}

fn care(nurse: &str, starts_at: &str, ends_at: &str) -> Value {
    json!({ "nurse_id": nurse, "starts_at": starts_at, "ends_at": ends_at })
}

const JANUARY: &str = "/v1/cares?from=2027-01-01T00:00:00Z&to=2027-02-01T00:00:00Z";

#[sqlx::test]
async fn cares_are_scheduled_within_their_treatment(pool: PgPool) {
    let practice = Practice::new(&pool).await;
    let me = practice.me(&practice.token).await;
    let (treatment, cares) = practice.treatment().await;

    let batch = json!({ "cares": [
        care(&me, "2027-01-04T07:00:00Z", "2027-01-04T07:15:00Z"),
        // Overnight watch over several days.
        care(&me, "2027-01-05T20:00:00Z", "2027-01-07T08:00:00Z"),
    ]});
    let (status, created) = practice.send(Method::POST, &cares, Some(batch)).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created.as_array().unwrap().len(), 2);
    assert_eq!(created[0]["status"], "planned");
    assert_eq!(created[0]["treatment_type"], "injection");
    assert_eq!(created[0]["patient"]["last_name"], "Fictif");

    let (_, group) = practice.send(Method::GET, JANUARY, None).await;
    assert_eq!(group.as_array().unwrap().len(), 2);
    let (_, mine) = practice
        .send(Method::GET, &format!("{JANUARY}&nurse_id={me}"), None)
        .await;
    assert_eq!(mine.as_array().unwrap().len(), 2);
    let (_, nobody) = practice
        .send(
            Method::GET,
            &format!("{JANUARY}&nurse_id={}", Uuid::new_v4()),
            None,
        )
        .await;
    assert_eq!(nobody, json!([]));
    // A care that started the day before still shows on the days it lasts.
    let (_, sixth) = practice
        .send(
            Method::GET,
            "/v1/cares?from=2027-01-06T00:00:00Z&to=2027-01-07T00:00:00Z",
            None,
        )
        .await;
    assert_eq!(sixth.as_array().unwrap().len(), 1);

    let noa = practice.me(&practice.outsider).await;
    for (batch, reason) in [
        (
            care(&me, "2027-01-11T07:00:00Z", "2027-01-11T07:15:00Z"),
            "after the treatment",
        ),
        (
            care(&me, "2027-01-03T07:00:00Z", "2027-01-03T07:15:00Z"),
            "before the treatment",
        ),
        (
            care(&noa, "2027-01-05T07:00:00Z", "2027-01-05T07:15:00Z"),
            "nurse of another group",
        ),
        (
            care(&me, "2027-01-05T07:15:00Z", "2027-01-05T07:00:00Z"),
            "ends before it starts",
        ),
    ] {
        let (status, _) = practice
            .send(Method::POST, &cares, Some(json!({ "cares": [batch] })))
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{reason}");
    }
    let (status, _) = practice
        .send(Method::POST, &cares, Some(json!({ "cares": [] })))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _) = practice
        .send(
            Method::GET,
            "/v1/cares?from=2027-01-01T00:00:00Z&to=2027-04-01T00:00:00Z",
            None,
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // The end of a treatment can't move before its cares.
    let shorter = json!({
        "version": 1, "type": "injection", "action": "Injection", "duration_minutes": 15,
        "start_date": "2027-01-04", "end_date": "2027-01-06",
    });
    let (status, _) = practice.send(Method::PUT, &treatment, Some(shorter)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test]
async fn other_groups_cannot_reach_treatments_or_cares(pool: PgPool) {
    let practice = Practice::new(&pool).await;
    let me = practice.me(&practice.token).await;
    let (treatment, cares) = practice.treatment().await;
    let batch = json!({ "cares": [care(&me, "2027-01-04T07:00:00Z", "2027-01-04T07:15:00Z")] });
    let (_, created) = practice
        .send(Method::POST, &cares, Some(batch.clone()))
        .await;
    let care_path = format!("/v1/cares/{}", created[0]["id"].as_str().unwrap());
    let update = json!({
        "version": 1, "nurse_id": me, "status": "done",
        "starts_at": "2027-01-04T07:00:00Z", "ends_at": "2027-01-04T07:15:00Z",
    });
    let plan = json!({
        "version": 1, "type": "dressing", "action": "x", "duration_minutes": 5,
        "start_date": "2027-01-04",
    });
    let outsider = Some(practice.outsider.as_str());
    for (method, path, body) in [
        (
            Method::GET,
            format!("{}/treatments", practice.patient),
            None,
        ),
        (
            Method::POST,
            format!("{}/treatments", practice.patient),
            Some(plan.clone()),
        ),
        (Method::GET, treatment.clone(), None),
        (Method::PUT, treatment.clone(), Some(plan)),
        (Method::POST, cares.clone(), Some(batch)),
        (Method::PUT, care_path, Some(update)),
    ] {
        let (status, _) = send(&practice.service, method.clone(), &path, outsider, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {path}");
    }
    let (status, calendar) = send(&practice.service, Method::GET, JANUARY, outsider, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(calendar, json!([]));
}

#[sqlx::test]
async fn care_outcomes_are_recorded_and_traced(pool: PgPool) {
    let practice = Practice::new(&pool).await;
    let me = practice.me(&practice.token).await;
    let (_, cares) = practice.treatment().await;
    let batch = json!({ "cares": [care(&me, "2027-01-04T07:00:00Z", "2027-01-04T07:15:00Z")] });
    let (_, created) = practice.send(Method::POST, &cares, Some(batch)).await;
    let id = created[0]["id"].as_str().unwrap();
    let path = format!("/v1/cares/{id}");
    let done = json!({
        "version": 1, "nurse_id": me, "status": "done", "note": "  RAS  ",
        "starts_at": "2027-01-04T07:00:00Z", "ends_at": "2027-01-04T07:15:00Z",
    });

    let (status, care) = practice.send(Method::PUT, &path, Some(done.clone())).await;
    assert_eq!(status, StatusCode::OK, "{care}");
    assert_eq!(care["status"], "done");
    assert_eq!(care["note"], "RAS");
    assert_eq!(care["version"], 2);
    assert!(care["done_at"].is_string());

    let (status, _) = practice.send(Method::PUT, &path, Some(done)).await;
    assert_eq!(status, StatusCode::CONFLICT);

    let kept: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM record_history WHERE table_name = 'cares' AND record_id = $1",
    )
    .bind(Uuid::parse_str(id).unwrap())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(kept, 1);
    let actions: Vec<String> =
        sqlx::query_scalar("SELECT action FROM audit_log WHERE entity_type = 'care' ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(actions, ["create", "update"]);
    let listed: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_log WHERE action = 'list' AND patient_id IS NOT NULL",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let (_, _) = practice.send(Method::GET, JANUARY, None).await;
    let listed_after: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_log WHERE action = 'list' AND patient_id IS NOT NULL",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(listed_after, listed + 1);
}

impl Practice {
    /// Another nurse of the same group, signed in.
    async fn colleague(&self, pool: &PgPool) -> String {
        let sacha = add_nurse(pool, "Sacha").await;
        sqlx::query("INSERT INTO group_members (group_id, nurse_id) VALUES ($1, $2)")
            .bind(self.group)
            .bind(sacha)
            .execute(pool)
            .await
            .unwrap();
        sign_in(&self.service, "Sacha").await
    }

    async fn note(&self, body: Value) -> (StatusCode, Value) {
        let path = format!("{}/handovers", self.patient);
        self.send(Method::POST, &path, Some(body)).await
    }
}

#[sqlx::test]
async fn handover_notes_reach_the_rest_of_the_practice(pool: PgPool) {
    let practice = Practice::new(&pool).await;
    let sacha = practice.colleague(&pool).await;
    let (status, note) = practice
        .note(json!({
            "done": "  Pansement refait, RAS (démo)  ",
            "to_watch": "Surveiller la cicatrice",
            "priority": "important",
        }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{note}");
    assert_eq!(note["done"], "Pansement refait, RAS (démo)");
    assert_eq!(note["read"], true);
    assert_eq!(note["author_first_name"], "Camille");
    assert_eq!(note["patient_last_name"], "Fictif");

    let (_, mine) = practice
        .send(Method::GET, "/v1/handovers/unread", None)
        .await;
    assert_eq!(mine, json!([]));
    let sacha = Some(sacha.as_str());
    let (_, unread) = send(
        &practice.service,
        Method::GET,
        "/v1/handovers/unread",
        sacha,
        None,
    )
    .await;
    assert_eq!(unread.as_array().unwrap().len(), 1);
    assert_eq!(unread[0]["read"], false);
    let count = "/v1/handovers/unread/count";
    let (_, badge) = send(&practice.service, Method::GET, count, sacha, None).await;
    assert_eq!(badge, json!({ "count": 1 }));
    let (_, badge) = practice.send(Method::GET, count, None).await;
    assert_eq!(badge, json!({ "count": 0 }), "the author has read it");

    let read = format!("/v1/handovers/{}/read", note["id"].as_str().unwrap());
    for _ in 0..2 {
        let (status, note) = send(&practice.service, Method::POST, &read, sacha, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(note["read"], true);
        assert_eq!(note["read_by"].as_array().unwrap().len(), 2);
    }
    let (_, unread) = send(
        &practice.service,
        Method::GET,
        "/v1/handovers/unread",
        sacha,
        None,
    )
    .await;
    assert_eq!(unread, json!([]));
    let (_, badge) = send(&practice.service, Method::GET, count, sacha, None).await;
    assert_eq!(badge, json!({ "count": 0 }));

    let (_, notes) = practice
        .send(
            Method::GET,
            &format!("{}/handovers", practice.patient),
            None,
        )
        .await;
    assert_eq!(notes[0]["read_by"].as_array().unwrap().len(), 2);
    let actions: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM audit_log WHERE entity_type LIKE 'handover%' ORDER BY id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(actions, ["create", "read", "read", "list"]);
}

#[sqlx::test]
async fn handover_notes_are_corrected_by_new_notes_only(pool: PgPool) {
    let practice = Practice::new(&pool).await;
    let (_, first) = practice
        .note(json!({ "done": "Injection faite (démo)" }))
        .await;
    let first_id = first["id"].as_str().unwrap();
    let (status, correction) = practice
        .note(json!({ "done": "Injection faite à 8 h, pas 9 h (démo)", "corrects_id": first_id }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{correction}");
    assert_eq!(correction["corrects_id"], first_id);
    let (status, _) = practice
        .note(json!({ "done": "Autre correction", "corrects_id": first_id }))
        .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (_, notes) = practice
        .send(
            Method::GET,
            &format!("{}/handovers", practice.patient),
            None,
        )
        .await;
    assert_eq!(notes.as_array().unwrap().len(), 2);
    let original = notes
        .as_array()
        .unwrap()
        .iter()
        .find(|note| note["id"] == first_id)
        .unwrap();
    assert_eq!(original["corrected_by_id"], correction["id"]);

    let id = Uuid::parse_str(first_id).unwrap();
    for statement in [
        "UPDATE handover_notes SET done = 'changed' WHERE id = $1",
        "DELETE FROM handover_notes WHERE id = $1",
        "DELETE FROM handover_reads WHERE note_id = $1",
    ] {
        let result = sqlx::query(statement).bind(id).execute(&pool).await;
        assert!(result.is_err(), "{statement}");
    }
}

#[sqlx::test]
async fn handover_notes_stay_within_the_practice(pool: PgPool) {
    let practice = Practice::new(&pool).await;
    let (_, note) = practice
        .note(json!({ "done": "Visite faite (démo)" }))
        .await;
    let outsider = Some(practice.outsider.as_str());
    let notes = format!("{}/handovers", practice.patient);
    let read = format!("/v1/handovers/{}/read", note["id"].as_str().unwrap());
    for (method, path, body) in [
        (Method::GET, notes.clone(), None),
        (Method::POST, notes.clone(), Some(json!({ "done": "x" }))),
        (Method::POST, read, None),
    ] {
        let (status, _) = send(&practice.service, method.clone(), &path, outsider, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {path}");
    }
    let (_, unread) = send(
        &practice.service,
        Method::GET,
        "/v1/handovers/unread",
        outsider,
        None,
    )
    .await;
    assert_eq!(unread, json!([]));

    for body in [
        json!({ "done": "   " }),
        json!({ "done": "x", "care_id": Uuid::new_v4() }),
        json!({ "done": "x", "corrects_id": Uuid::new_v4() }),
        json!({ "done": "x", "priority": "urgent" }),
    ] {
        let (status, _) = practice.note(body.clone()).await;
        assert!(status.is_client_error(), "{body}");
    }
}

/// The first bytes of a JPEG file, enough to pass the type check.
const FAKE_JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0, 16, b'J', b'F', b'I', b'F', 0];

impl Practice {
    async fn prescription(&self) -> Value {
        let body = json!({ "prescriber_name": "Dr Exemple (démo)", "prescribed_on": "2026-12-01" });
        let path = format!("{}/prescriptions", self.patient);
        let (status, prescription) = self.send(Method::POST, &path, Some(body)).await;
        assert_eq!(status, StatusCode::CREATED, "{prescription}");
        prescription
    }

    /// Asks for an upload link, uploads `bytes` to it, and completes the page.
    async fn upload(&self, prescription: &Value, bytes: &[u8]) -> (StatusCode, Value, String) {
        let path = format!(
            "/v1/prescriptions/{}/pages",
            prescription["id"].as_str().unwrap()
        );
        let (status, upload) = self
            .send(
                Method::POST,
                &path,
                Some(json!({ "content_type": "image/jpeg" })),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{upload}");
        let url = upload["upload_url"].as_str().unwrap().to_owned();
        self.photos.put(&url, bytes);
        let page = upload["page_id"].as_str().unwrap();
        let (status, body) = self
            .send(
                Method::POST,
                &format!("/v1/prescription-pages/{page}/complete"),
                None,
            )
            .await;
        (status, body, url)
    }
}

#[sqlx::test]
async fn prescription_photos_are_checked_and_viewed_through_short_links(pool: PgPool) {
    let practice = Practice::new(&pool).await;
    let prescription = practice.prescription().await;
    assert_eq!(prescription["pages"], json!([]));

    let (status, page, url) = practice.upload(&prescription, FAKE_JPEG).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!(page["size_bytes"], FAKE_JPEG.len());
    assert_eq!(page["sha256"].as_str().unwrap().len(), 64);
    let key = url.trim_start_matches("memory://");
    assert!(
        key.starts_with("prescriptions/"),
        "keys hold ids only: {key}"
    );
    assert!(!key.contains("Fictif"));

    let page_path = format!("/v1/prescription-pages/{}", page["id"].as_str().unwrap());
    let (status, _) = practice
        .send(Method::POST, &format!("{page_path}/complete"), None)
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "a page is completed once");
    let (status, link) = practice
        .send(Method::GET, &format!("{page_path}/photo"), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert!(link["expires_at"].is_string());

    let (_, list) = practice
        .send(
            Method::GET,
            &format!("{}/prescriptions", practice.patient),
            None,
        )
        .await;
    assert_eq!(list[0]["pages"].as_array().unwrap().len(), 1);

    // A treatment can name its prescription.
    let plan = json!({
        "type": "dressing", "action": "Pansement (démo)", "duration_minutes": 20,
        "start_date": "2026-12-02", "prescription_id": prescription["id"],
    });
    let (status, treatment) = practice
        .send(
            Method::POST,
            &format!("{}/treatments", practice.patient),
            Some(plan),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{treatment}");
    assert_eq!(treatment["prescription_id"], prescription["id"]);

    let reads: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_log WHERE entity_type = 'prescription_page' AND action = 'read'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(reads, 1);
}

#[sqlx::test]
async fn uploads_that_are_not_photos_are_removed(pool: PgPool) {
    let practice = Practice::new(&pool).await;
    let prescription = practice.prescription().await;

    let (status, _, url) = practice
        .upload(&prescription, b"%PDF-1.7 not a photo")
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        !practice
            .photos
            .contains(url.trim_start_matches("memory://"))
    );

    let too_large = [FAKE_JPEG, &vec![0; 10 * 1024 * 1024]].concat();
    let (status, _, url) = practice.upload(&prescription, &too_large).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        !practice
            .photos
            .contains(url.trim_start_matches("memory://"))
    );

    let (_, list) = practice
        .send(
            Method::GET,
            &format!("{}/prescriptions", practice.patient),
            None,
        )
        .await;
    assert_eq!(list[0]["pages"], json!([]), "refused pages are not shown");
}

#[sqlx::test]
async fn prescriptions_stay_within_the_practice(pool: PgPool) {
    let practice = Practice::new(&pool).await;
    let prescription = practice.prescription().await;
    let (_, page, _) = practice.upload(&prescription, FAKE_JPEG).await;
    let outsider = Some(practice.outsider.as_str());
    let pages = format!(
        "/v1/prescriptions/{}/pages",
        prescription["id"].as_str().unwrap()
    );
    let page = format!("/v1/prescription-pages/{}", page["id"].as_str().unwrap());
    let list = format!("{}/prescriptions", practice.patient);
    for (method, path, body) in [
        (Method::GET, list.clone(), None),
        (
            Method::POST,
            list,
            Some(json!({ "prescriber_name": "x", "prescribed_on": "2026-12-01" })),
        ),
        (
            Method::POST,
            pages,
            Some(json!({ "content_type": "image/jpeg" })),
        ),
        (Method::POST, format!("{page}/complete"), None),
        (Method::GET, format!("{page}/photo"), None),
    ] {
        let (status, _) = send(&practice.service, method.clone(), &path, outsider, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {path}");
    }

    // Another patient's prescription can't be linked to a treatment.
    let other = practice.prescription().await;
    let (_, second) = practice
        .send(
            Method::POST,
            "/v1/patients",
            Some(demo_patient(json!({ "group_id": practice.group }))),
        )
        .await;
    let plan = json!({
        "type": "dressing", "action": "x", "duration_minutes": 20,
        "start_date": "2026-12-02", "prescription_id": other["id"],
    });
    let path = format!("/v1/patients/{}/treatments", second["id"].as_str().unwrap());
    let (status, _) = practice.send(Method::POST, &path, Some(plan)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    for body in [
        json!({ "prescriber_name": " ", "prescribed_on": "2026-12-01" }),
        json!({ "prescriber_name": "x", "prescribed_on": "2999-01-01" }),
        json!({ "prescriber_name": "x", "prescribed_on": "2026-12-01", "valid_until": "2026-11-01" }),
    ] {
        let path = format!("{}/prescriptions", practice.patient);
        let (status, _) = practice.send(Method::POST, &path, Some(body.clone())).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    }
    let (status, _) = practice
        .send(
            Method::POST,
            &format!(
                "/v1/prescriptions/{}/pages",
                prescription["id"].as_str().unwrap()
            ),
            Some(json!({ "content_type": "application/pdf" })),
        )
        .await;
    assert!(status.is_client_error());
}

#[sqlx::test]
async fn expired_uploads_are_removed(pool: PgPool) {
    let practice = Practice::new(&pool).await;
    let prescription = practice.prescription().await;
    let (_, done, _) = practice.upload(&prescription, FAKE_JPEG).await;
    let path = format!(
        "/v1/prescriptions/{}/pages",
        prescription["id"].as_str().unwrap()
    );
    let (_, pending) = practice
        .send(
            Method::POST,
            &path,
            Some(json!({ "content_type": "image/jpeg" })),
        )
        .await;
    let url = pending["upload_url"].as_str().unwrap();
    practice.photos.put(url, FAKE_JPEG);

    let removed = nursemate_api::routes::prescriptions::remove_expired_uploads(
        &pool,
        practice.photos.as_ref(),
    )
    .await
    .unwrap();
    assert_eq!(removed, 0, "recent uploads are left alone");

    sqlx::query("UPDATE prescription_pages SET created_at = now() - interval '1 hour'")
        .execute(&pool)
        .await
        .unwrap();
    let removed = nursemate_api::routes::prescriptions::remove_expired_uploads(
        &pool,
        practice.photos.as_ref(),
    )
    .await
    .unwrap();
    assert_eq!(removed, 1, "only the unfinished page");
    assert!(
        !practice
            .photos
            .contains(url.trim_start_matches("memory://"))
    );
    let left: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM prescription_pages")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(
        left,
        vec![done["id"].as_str().unwrap().parse::<Uuid>().unwrap()]
    );
}

#[sqlx::test]
async fn nurses_can_delete_their_account(pool: PgPool) {
    let practice = Practice::new(&pool).await;
    let me = practice.me(&practice.token).await;

    // The only nurse of a practice with patients can't leave it without care.
    let (status, body) = practice.send(Method::DELETE, "/v1/me", None).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "only_nurse_of_practice");

    let sacha = practice.colleague(&pool).await;
    let (_, cares) = practice.treatment().await;
    let batch = json!({ "cares": [care(&me, "2027-01-04T07:00:00Z", "2027-01-04T07:15:00Z")] });
    let (status, _) = practice.send(Method::POST, &cares, Some(batch)).await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, body) = practice.send(Method::DELETE, "/v1/me", None).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "planned_cares_remain");

    sqlx::query("UPDATE cares SET status = 'cancelled'")
        .execute(&pool)
        .await
        .unwrap();
    let (status, _) = practice
        .note(json!({ "done": "Visite de démonstration.", "priority": "normal" }))
        .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, _) = practice.send(Method::DELETE, "/v1/me", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // Signed out everywhere, and the account can't sign in again.
    let (status, _) = practice.send(Method::GET, "/v1/me", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = attempt(&practice.service, "Camille", PASSWORD).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // The care record stays, written by a former nurse with no personal data.
    let (_, notes) = send(
        &practice.service,
        Method::GET,
        &format!("{}/handovers", practice.patient),
        Some(&sacha),
        None,
    )
    .await;
    assert_eq!(notes[0]["author_first_name"], "Former");
    let (_, team) = send(
        &practice.service,
        Method::GET,
        "/v1/nurses",
        Some(&sacha),
        None,
    )
    .await;
    assert!(
        team.as_array()
            .unwrap()
            .iter()
            .all(|nurse| nurse["id"] != me.as_str())
    );
    let (first_name, email, phone): (String, String, Option<String>) =
        sqlx::query_as("SELECT first_name, email, phone_number FROM nurses WHERE id = $1::uuid")
            .bind(&me)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(first_name, "Former");
    assert!(email.ends_with("@deleted.invalid"));
    assert_eq!(phone, None);
    let deletions: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_log WHERE action = 'delete' AND entity_type = 'nurse'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(deletions, 1);
}

#[sqlx::test]
async fn nurses_invite_colleagues_with_a_one_time_code(pool: PgPool) {
    let practice = Practice::new(&pool).await;
    let invites = format!("/v1/groups/{}/invites", practice.group);

    // Outsiders can't invite into a practice they are not in.
    let outsider = Some(practice.outsider.as_str());
    let (status, _) = send(&practice.service, Method::POST, &invites, outsider, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, invite) = practice.send(Method::POST, &invites, None).await;
    assert_eq!(status, StatusCode::CREATED, "{invite}");
    let code = invite["code"].as_str().unwrap().to_owned();
    let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM practice_invites")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, 1, "only a hash is kept");

    // Noa joins with the code typed loosely, and sees the practice's patients.
    let typed = code.to_lowercase().replace('-', " ");
    let (status, group) = send(
        &practice.service,
        Method::POST,
        "/v1/invites/accept",
        outsider,
        Some(json!({ "code": typed })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{group}");
    assert_eq!(group["member_ids"].as_array().unwrap().len(), 2);
    let (status, _) = send(
        &practice.service,
        Method::GET,
        &practice.patient,
        outsider,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // The code works once.
    let sacha = practice.colleague(&pool).await;
    let (status, _) = send(
        &practice.service,
        Method::POST,
        "/v1/invites/accept",
        Some(&sacha),
        Some(json!({ "code": code })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // Expired codes don't work either.
    let (_, later) = practice.send(Method::POST, &invites, None).await;
    sqlx::query(
        "UPDATE practice_invites SET created_at = now() - interval '3 days',
                expires_at = now() - interval '1 day'
         WHERE used_at IS NULL",
    )
    .execute(&pool)
    .await
    .unwrap();
    let (status, _) = send(
        &practice.service,
        Method::POST,
        "/v1/invites/accept",
        Some(&sacha),
        Some(json!({ "code": later["code"] })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let joins: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_log WHERE action = 'join' AND entity_type = 'group'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(joins, 1);
}

#[sqlx::test]
async fn guessing_codes_is_slowed_down(pool: PgPool) {
    let practice = Practice::new(&pool).await;
    for _ in 0..5 {
        let (status, _) = practice
            .send(
                Method::POST,
                "/v1/invites/accept",
                Some(json!({ "code": "AAAAA-AAAAA" })),
            )
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let (status, _) = practice
        .send(
            Method::POST,
            "/v1/invites/accept",
            Some(json!({ "code": "AAAAA-AAAAA" })),
        )
        .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test]
async fn nurses_start_and_leave_practices(pool: PgPool) {
    let practice = Practice::new(&pool).await;
    let (status, group) = practice
        .send(
            Method::POST,
            "/v1/groups",
            Some(json!({ "name": "  Cabinet de démonstration  " })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{group}");
    assert_eq!(group["name"], "Cabinet de démonstration");
    let (status, _) = practice
        .send(Method::POST, "/v1/groups", Some(json!({ "name": " " })))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // A practice with no patients can be left; its only nurse can't leave patients behind.
    let new_group = group["id"].as_str().unwrap();
    let (status, _) = practice
        .send(Method::POST, &format!("/v1/groups/{new_group}/leave"), None)
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let leave = format!("/v1/groups/{}/leave", practice.group);
    let (status, body) = practice.send(Method::POST, &leave, None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "only_nurse_of_practice");

    // With a colleague, planned cares must be handed over first.
    let sacha = practice.colleague(&pool).await;
    let me = practice.me(&practice.token).await;
    let (_, cares) = practice.treatment().await;
    let batch = json!({ "cares": [care(&me, "2027-01-04T07:00:00Z", "2027-01-04T07:15:00Z")] });
    practice.send(Method::POST, &cares, Some(batch)).await;
    let (status, body) = practice.send(Method::POST, &leave, None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "planned_cares_remain");
    sqlx::query("UPDATE cares SET status = 'cancelled'")
        .execute(&pool)
        .await
        .unwrap();
    let (status, _) = practice.send(Method::POST, &leave, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // Gone: no more access to the practice's patients.
    let (status, _) = practice.send(Method::GET, &practice.patient, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, groups) = send(
        &practice.service,
        Method::GET,
        "/v1/groups",
        Some(&sacha),
        None,
    )
    .await;
    assert_eq!(groups[0]["member_ids"].as_array().unwrap().len(), 1);
}

#[sqlx::test]
async fn members_rename_the_practice_and_remove_nurses(pool: PgPool) {
    let practice = Practice::new(&pool).await;
    let group = format!("/v1/groups/{}", practice.group);
    let (status, renamed) = practice
        .send(
            Method::PATCH,
            &group,
            Some(json!({ "name": " Cabinet Démo Nord " })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{renamed}");
    assert_eq!(renamed["name"], "Cabinet Démo Nord");
    let outsider = Some(practice.outsider.as_str());
    let body = Some(json!({ "name": "Pris" }));
    let (status, _) = send(&practice.service, Method::PATCH, &group, outsider, body).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let sacha = practice.colleague(&pool).await;
    let sacha_id = practice.me(&sacha).await;
    let me = practice.me(&practice.token).await;
    let remove_sacha = format!("{group}/members/{sacha_id}");

    // Sacha's planned cares must be handed over first.
    let (_, cares) = practice.treatment().await;
    let batch =
        json!({ "cares": [care(&sacha_id, "2027-01-04T07:00:00Z", "2027-01-04T07:15:00Z")] });
    let (status, _) = practice.send(Method::POST, &cares, Some(batch)).await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, body) = practice.send(Method::DELETE, &remove_sacha, None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "nurse_has_planned_cares");
    sqlx::query("UPDATE cares SET status = 'cancelled'")
        .execute(&pool)
        .await
        .unwrap();

    // Not oneself, and not from outside.
    let (status, _) = practice
        .send(Method::DELETE, &format!("{group}/members/{me}"), None)
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _) = send(
        &practice.service,
        Method::DELETE,
        &remove_sacha,
        outsider,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = practice.send(Method::DELETE, &remove_sacha, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = send(
        &practice.service,
        Method::GET,
        &practice.patient,
        Some(&sacha),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = practice.send(Method::DELETE, &remove_sacha, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let removals: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_log WHERE action = 'remove_member'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(removals, 2, "one entry for the practice, one for the nurse");
}

#[sqlx::test]
async fn leaving_the_phone_out_keeps_it_and_null_removes_it(pool: PgPool) {
    add_nurse(&pool, "Camille").await;
    let service = service(&pool);
    let token = sign_in(&service, "Camille").await;
    let edit = |change: Value| {
        send(
            &service,
            Method::PATCH,
            "/v1/me",
            Some(&token),
            Some(change),
        )
    };
    let (_, me) = edit(json!({ "phone_number": "+33199000009" })).await;
    assert_eq!(me["phone_number"], "+33199000009");
    let (_, me) = edit(json!({ "last_name": "Démo-Essai" })).await;
    assert_eq!(me["phone_number"], "+33199000009");
    let (status, me) = edit(json!({ "phone_number": null })).await;
    assert_eq!(status, StatusCode::OK, "{me}");
    assert!(me["phone_number"].is_null());
}
