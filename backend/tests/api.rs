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
    for (method, path) in [
        (Method::DELETE, "/v1/session"),
        (Method::GET, "/v1/me"),
        (Method::PATCH, "/v1/me"),
        (Method::GET, "/v1/nurses"),
        (Method::GET, nurse.as_str()),
        (Method::GET, "/v1/groups"),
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

#[test]
fn the_committed_contract_is_current() {
    let committed: Value = serde_json::from_str(include_str!("../openapi.json")).unwrap();
    assert_eq!(
        committed,
        serde_json::to_value(ApiDoc::openapi()).unwrap(),
        "run: cargo run --bin openapi > openapi.json"
    );
}
