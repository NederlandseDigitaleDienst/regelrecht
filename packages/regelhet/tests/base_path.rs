//! The server under a prefix, as behind the poc portal: the API, the login
//! and the logout answer under it, the session cookie is scoped to it, and
//! nothing answers outside it.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use common::{config, server};
use regelrecht_regelhet::app;
use regelrecht_regelhet::config::Config;
use serde_json::json;
use tower::ServiceExt;

fn under_prefix() -> Config {
    Config {
        base_path: "/regelhet/".parse().unwrap(),
        ..config()
    }
}

#[tokio::test]
async fn under_a_prefix_the_login_the_api_and_the_logout_stay_under_it() {
    let app = app::build(&under_prefix()).await.unwrap();

    let login = Request::post("/regelhet/auth/testlogin")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({ "sub": "admin-1", "rollen": ["regelhet-admin"], "claims": {} }).to_string(),
        ))
        .unwrap();
    let response = app.clone().oneshot(login).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let set_cookie = response
        .headers()
        .get(header::SET_COOKIE)
        .expect("the login sets the session cookie")
        .to_str()
        .unwrap()
        .to_string();
    // Without the closing slash, so it goes to `/regelhet` itself too.
    assert!(set_cookie.contains("Path=/regelhet;"), "{set_cookie}");
    let cookie = set_cookie.split(';').next().unwrap().to_string();

    let me = Request::get("/regelhet/api/ik")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(me).await.unwrap().status(),
        StatusCode::OK
    );

    let logout = Request::get("/regelhet/auth/logout")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(logout).await.unwrap();
    assert!(response.status().is_redirection());
    assert_eq!(response.headers()[header::LOCATION], "/regelhet");

    let outside = Request::get("/api/casus").body(Body::empty()).unwrap();
    assert_eq!(
        app.oneshot(outside).await.unwrap().status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn at_the_root_the_logout_goes_back_to_the_root() {
    let app = server().await;
    let logout = Request::get("/auth/logout").body(Body::empty()).unwrap();
    let response = app.oneshot(logout).await.unwrap();
    assert_eq!(response.headers()[header::LOCATION], "/");
}
