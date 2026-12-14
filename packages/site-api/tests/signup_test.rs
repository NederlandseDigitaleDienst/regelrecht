//! `POST /api/aanmelden` through the router: what reaches the webhook, and
//! what the form hears back. The field checks, the escaping and the counters
//! have unit tests in `src/signup.rs`; this covers the route around them.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use regelrecht_site_api::signup::Signup;
use regelrecht_site_api::{AppState, router};
use serde_json::{Value, json};
use tower::ServiceExt;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const HOOK_PATH: &str = "/hooks/fictief";

fn app(webhook_url: Option<String>) -> Router {
    router(AppState {
        signup: Arc::new(Signup::new(webhook_url, 1)),
        http_client: reqwest::Client::new(),
    })
}

async fn webhook(status: u16) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(HOOK_PATH))
        .respond_with(ResponseTemplate::new(status))
        .mount(&server)
        .await;
    server
}

fn hook_url(server: &MockServer) -> Option<String> {
    Some(format!("{}{HOOK_PATH}", server.uri()))
}

fn valid() -> Value {
    json!({
        "naam": "Jan Fictief",
        "email": "jan@example.org",
        "organisatie": "Voorbeeldorganisatie",
        "functie": "Tester",
        "bijdragen": "Ja",
        "_honey": "",
    })
}

async fn post(app: &Router, body: String, forwarded_for: &str) -> StatusCode {
    let request = Request::post("/api/aanmelden")
        .header("content-type", "application/json")
        .header("x-forwarded-for", forwarded_for)
        .body(Body::from(body))
        .unwrap();
    app.clone().oneshot(request).await.unwrap().status()
}

async fn texts(server: &MockServer) -> Vec<String> {
    let requests = server.received_requests().await.unwrap_or_default();
    requests
        .iter()
        .map(|request| {
            let body: Value = serde_json::from_slice(&request.body).unwrap();
            assert_eq!(body.as_object().unwrap().len(), 1, "only `text` is sent");
            body["text"].as_str().unwrap().to_string()
        })
        .collect()
}

#[tokio::test]
async fn a_valid_signup_reaches_the_webhook_as_one_composed_message() {
    let server = webhook(200).await;
    let app = app(hook_url(&server));
    let mut body = valid();
    body["naam"] = json!("Jan @channel");

    assert_eq!(
        post(&app, body.to_string(), "192.0.2.1").await,
        StatusCode::OK
    );

    let texts = texts(&server).await;
    assert_eq!(texts.len(), 1);
    assert!(texts[0].starts_with("#### Nieuwe aanmelding: RegelRecht\n"));
    assert!(!texts[0].contains("@channel"));
}

#[tokio::test]
async fn a_filled_honeypot_is_answered_200_and_forwarded_nowhere() {
    let server = webhook(200).await;
    let app = app(hook_url(&server));
    let mut body = valid();
    body["_honey"] = json!("Spam BV");

    assert_eq!(
        post(&app, body.to_string(), "192.0.2.1").await,
        StatusCode::OK
    );
    assert!(texts(&server).await.is_empty());
}

#[tokio::test]
async fn a_refused_body_is_told_apart_by_its_status() {
    let server = webhook(200).await;
    let app = app(hook_url(&server));
    let mut unknown = valid();
    unknown["text"] = json!("@all");
    let mut too_long = valid();
    too_long["naam"] = json!("a".repeat(5000));

    assert_eq!(
        post(&app, unknown.to_string(), "192.0.2.1").await,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        post(&app, "{niet json".to_string(), "192.0.2.2").await,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        post(&app, too_long.to_string(), "192.0.2.3").await,
        StatusCode::PAYLOAD_TOO_LARGE
    );
    let text_plain = Request::post("/api/aanmelden")
        .header("content-type", "text/plain")
        .body(Body::from(valid().to_string()))
        .unwrap();
    let status = app.clone().oneshot(text_plain).await.unwrap().status();
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert!(texts(&server).await.is_empty());
}

#[tokio::test]
async fn without_a_webhook_a_signup_is_refused_with_503() {
    let request = Request::post("/api/aanmelden")
        .header("content-type", "application/json")
        .body(Body::from(valid().to_string()))
        .unwrap();
    let response = app(None).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    assert!(String::from_utf8_lossy(&body).contains("not configured"));
}

#[tokio::test]
async fn a_failing_chat_server_answers_502() {
    let server = webhook(500).await;
    let app = app(hook_url(&server));
    assert_eq!(
        post(&app, valid().to_string(), "192.0.2.1").await,
        StatusCode::BAD_GATEWAY
    );
}

#[tokio::test]
async fn one_client_is_limited_even_when_it_forges_earlier_entries() {
    let server = webhook(200).await;
    let app = app(hook_url(&server));
    let mut statuses = Vec::new();
    for i in 0..11 {
        let forwarded = format!("198.51.100.{i}, 203.0.113.9");
        statuses.push(post(&app, valid().to_string(), &forwarded).await);
    }
    assert!(
        statuses[..10].iter().all(|s| *s == StatusCode::OK),
        "{statuses:?}"
    );
    assert_eq!(statuses[10], StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(
        post(&app, valid().to_string(), "203.0.113.10").await,
        StatusCode::OK
    );
}

#[tokio::test]
async fn rotating_through_an_ipv6_network_does_not_escape_the_limit() {
    let server = webhook(200).await;
    let app = app(hook_url(&server));
    let mut statuses = Vec::new();
    for i in 0..11 {
        let forwarded = format!("2001:db8:1:2::{i:x}");
        statuses.push(post(&app, valid().to_string(), &forwarded).await);
    }
    assert!(
        statuses[..10].iter().all(|s| *s == StatusCode::OK),
        "{statuses:?}"
    );
    assert_eq!(statuses[10], StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn a_refused_client_is_told_when_to_come_back() {
    let server = webhook(200).await;
    let app = app(hook_url(&server));
    for _ in 0..10 {
        post(&app, valid().to_string(), "203.0.113.20").await;
    }
    let request = Request::post("/api/aanmelden")
        .header("content-type", "application/json")
        .header("x-forwarded-for", "203.0.113.20")
        .body(Body::from(valid().to_string()))
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    let retry_after: u64 = response.headers()["retry-after"]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!(retry_after > 0);
}

#[tokio::test]
async fn honeypot_and_junk_posts_do_not_use_up_everyones_limit() {
    let server = webhook(200).await;
    let app = app(hook_url(&server));
    let mut honeypot = valid();
    honeypot["_honey"] = json!("Spam BV");
    for i in 0..=255u8 {
        let bot = format!("198.51.100.{i}");
        post(&app, honeypot.to_string(), &bot).await;
        post(&app, "{niet json".to_string(), &bot).await;
    }
    assert_eq!(
        post(&app, valid().to_string(), "203.0.113.30").await,
        StatusCode::OK
    );
}
