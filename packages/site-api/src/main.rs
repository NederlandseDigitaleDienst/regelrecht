//! The site-api binary: listens on localhost, next to nginx in the docs image.

use std::sync::Arc;
use std::time::Duration;

use regelrecht_site_api::signup::Signup;
use regelrecht_site_api::{AppState, router};

/// The port nginx proxies to (`docs/nginx.conf`); `SITE_API_PORT` overrides.
const DEFAULT_PORT: u16 = 7402;

/// How long one post to the webhook may take.
const WEBHOOK_TIMEOUT: Duration = Duration::from_secs(10);

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    regelrecht_shared::telemetry::init_subscriber("info");

    let port = match std::env::var("SITE_API_PORT") {
        Ok(port) => port.parse()?,
        Err(_) => DEFAULT_PORT,
    };
    let http_client = reqwest::Client::builder()
        .timeout(WEBHOOK_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let state = AppState {
        signup: Arc::new(Signup::from_env()),
        http_client,
    };

    // Localhost only: nginx in the same container is the one caller.
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    tracing::info!("site-api listening on 127.0.0.1:{port}");
    axum::serve(listener, router(state)).await?;
    Ok(())
}
