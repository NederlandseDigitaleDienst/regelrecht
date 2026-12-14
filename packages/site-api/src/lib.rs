//! The small backend of the regelrecht website.
//!
//! The docs image serves the site with nginx and runs this server next to it,
//! on localhost; nginx proxies the few dynamic paths to it. For now that is
//! one: the signup form ([`signup`]). It is not a ZAD component of its own,
//! and it holds no state beyond its rate-limit counters.

use std::sync::Arc;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post};

pub mod signup;

/// What the handlers share.
#[derive(Clone)]
pub struct AppState {
    /// The signup form's webhook and rate limits.
    pub signup: Arc<signup::Signup>,
    /// Posts to the webhook. Built with a timeout, so a slow chat server
    /// cannot hold a request open.
    pub http_client: reqwest::Client,
}

/// The routes, bound to `state`.
pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(|| async { "OK" }))
        .route(
            "/api/aanmelden",
            post(signup::submit).layer(DefaultBodyLimit::max(signup::MAX_BODY_BYTES)),
        )
        .with_state(state)
}
