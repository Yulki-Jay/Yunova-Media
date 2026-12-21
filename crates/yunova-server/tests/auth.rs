use std::time::Duration;

use axum::{
    body::{Body, to_bytes},
    http::{HeaderMap, HeaderValue, Request, StatusCode},
};
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;
use uuid::Uuid;
use yunova_server::{
    AppState,
    auth::{AuthContext, AuthError, parse_credentials, token_hash},
    router,
};

fn offline() -> axum::Router {
    router(AppState {
        pool: PgPoolOptions::new()
            .max_connections(1)
            .acquire_timeout(Duration::from_millis(80))
            .connect_lazy("postgresql://test:database-secret@127.0.0.1:1/absent?sslmode=disable")
            .unwrap(),
        health_timeout: Duration::from_millis(80),
    })
}

#[test]
fn authentication_sources_and_metadata_are_parsed_without_secret_debug() {
    for (header, value) in [
        (
            "Authorization",
            "Emby Client=\"web\", DeviceId=\"dev\", Token=\"private-token\"",
        ),
        (
            "X-Emby-Authorization",
            "MediaBrowser Client=\"web\", DeviceId=\"dev\", Token=\"private-token\"",
        ),
        ("X-Emby-Token", "private-token"),
        ("X-MediaBrowser-Token", "private-token"),
        ("Authorization", "Bearer private-token"),
    ] {
        let mut headers = HeaderMap::new();
        headers.insert(header, HeaderValue::from_str(value).unwrap());
        let parsed = parse_credentials(&headers, Some("private-token")).unwrap();
        assert!(!format!("{parsed:?}").contains("private-token"));
        assert_eq!(parsed, parse_credentials(&headers, None).unwrap());
    }
    assert_ne!(
        parse_credentials(&HeaderMap::new(), None).unwrap(),
        parse_credentials(&HeaderMap::new(), Some("private-token")).unwrap()
    );
    assert_eq!(
        token_hash("private-token"),
        "eacb9ab8f6db03232e40f809d83464809bdfd41203c70051cc4b42e380732afa"
    );
    assert_ne!(token_hash("private-token"), token_hash("other-token"));
}

#[test]
fn rejects_conflicting_duplicate_malformed_and_unbounded_credentials() {
    for value in [
        "Basic password",
        "Emby Token=\"one\",Token=\"two\"",
        "Emby Token=\"one",
        "Emby UserId=bad",
        "Emby Token=\"\"",
        "Emby Token=\"a\"junk",
        "Bearer ",
    ] {
        let mut headers = HeaderMap::new();
        headers.insert("Authorization", HeaderValue::from_str(value).unwrap());
        assert_eq!(
            parse_credentials(&headers, None).unwrap_err(),
            AuthError::BadRequest
        );
    }
    let mut headers = HeaderMap::new();
    headers.insert("X-Emby-Token", HeaderValue::from_static("one"));
    assert_eq!(
        parse_credentials(&headers, Some("two")).unwrap_err(),
        AuthError::BadRequest
    );
    headers.append("X-Emby-Token", HeaderValue::from_static("one"));
    assert_eq!(
        parse_credentials(&headers, None).unwrap_err(),
        AuthError::BadRequest
    );
    assert_eq!(
        parse_credentials(&HeaderMap::new(), Some(&"x".repeat(257))).unwrap_err(),
        AuthError::BadRequest
    );
    let mut headers = HeaderMap::new();
    headers.insert(
        "Authorization",
        HeaderValue::from_str(&format!("Emby Device=\"{}\"", "a".repeat(4096))).unwrap(),
    );
    assert_eq!(
        parse_credentials(&headers, None).unwrap_err(),
        AuthError::BadRequest
    );
}

#[test]
fn self_or_admin_policy_does_not_elevate_other_users() {
    let user_id = Uuid::new_v4();
    let mut context = AuthContext {
        server_id: Uuid::new_v4(),
        user_id,
        token_id: Uuid::new_v4(),
        device_id: Uuid::new_v4(),
        is_admin: false,
    };
    assert!(context.require_user(user_id).is_ok());
    assert_eq!(
        context.require_user(Uuid::new_v4()),
        Err(AuthError::Forbidden)
    );
    assert_eq!(context.require_admin(), Err(AuthError::Forbidden));
    context.is_admin = true;
    assert!(context.require_admin().is_ok());
    assert!(context.require_user(Uuid::new_v4()).is_ok());
}

#[tokio::test]
async fn unauthenticated_protected_routes_fail_before_database_access() {
    for (method, path) in [
        ("GET", "/System/Info"),
        ("GET", "/Users"),
        ("GET", "/Users/550e8400-e29b-41d4-a716-446655440000"),
        ("GET", "/Sessions"),
        ("POST", "/Sessions/Logout"),
    ] {
        let response = offline()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(path)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{path}");
        assert_eq!(response.headers()["cache-control"], "no-store");
    }
}

#[tokio::test]
async fn errors_are_json_and_do_not_echo_secrets_or_database_details() {
    for (method, path, body, auth, expected) in [
        (
            "GET",
            "/System/Info/Public",
            "",
            None,
            StatusCode::SERVICE_UNAVAILABLE,
        ),
        (
            "GET",
            "/Users/Public",
            "",
            None,
            StatusCode::SERVICE_UNAVAILABLE,
        ),
        (
            "GET",
            "/Users?api_key=one&api_key=two",
            "",
            None,
            StatusCode::BAD_REQUEST,
        ),
        (
            "POST",
            "/Users/AuthenticateByName",
            r#"{"Username":"secret-user","Pw":false}"#,
            None,
            StatusCode::BAD_REQUEST,
        ),
        (
            "POST",
            "/Users/AuthenticateByName",
            r#"{"Username":"secret-user","Password":"password-secret"}"#,
            None,
            StatusCode::BAD_REQUEST,
        ),
        (
            "GET",
            "/Sessions",
            "",
            Some("Basic password-secret"),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json");
        if let Some(auth) = auth {
            request = request.header("Authorization", auth);
        }
        let response = offline()
            .oneshot(request.body(Body::from(body)).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), expected, "{path}");
        assert_eq!(response.headers()["content-type"], "application/json");
        let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
        let text = String::from_utf8(bytes.to_vec()).unwrap();
        for secret in [
            "secret-user",
            "password-secret",
            "database-secret",
            "postgresql",
            "127.0.0.1",
        ] {
            assert!(!text.contains(secret));
        }
    }
}
