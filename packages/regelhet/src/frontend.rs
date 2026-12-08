//! The built screens of an instance: served from its directory, with a deep
//! link falling back to `index.html`, and the cache headers that keep a new
//! build from mixing with an old one.

use std::path::Path;

use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::IntoResponse;
use tower::ServiceExt;
use tower_http::services::{ServeDir, ServeFile};

use crate::api::ApiError;

/// `app` with the built frontend in `dir` behind it, when `dir` holds an
/// `index.html`: a path that is no route of the API is a file of the
/// frontend, or else its `index.html`, so a deep link opens the app. A path
/// under `/api/` or `/auth/` that is no route stays a `404` of the API, so
/// a mistyped call never gets a page back. Without the frontend the server
/// serves the API alone.
///
/// The page names its scripts by a hash of their content, so a new build
/// gives them new names and removes the old. A browser that kept the old
/// page would then ask for scripts that are gone, and get the page back in
/// their place: the app opens without its screens. So the page goes out with
/// `no-cache`, which has the browser check it on every load, and a missing
/// file under `/assets/` is a `404`, never the page.
pub(crate) fn with_frontend(app: Router, dir: &Path) -> Router {
    let index = dir.join("index.html");
    if !index.is_file() {
        tracing::info!(frontend = %dir.display(), "no built frontend; serving the API alone");
        return app;
    }
    tracing::info!(frontend = %dir.display(), "serving the frontend");
    let files = ServeDir::new(dir).fallback(ServeFile::new(index));
    let assets = ServeDir::new(dir);
    app.fallback(move |request: Request| {
        let files = files.clone();
        let assets = assets.clone();
        async move {
            let path = request.uri().path();
            // `/fsc4b/` too: a route of FSC voor Burgers that does not exist,
            // or a channel that is off, answers 404 to an app, not the screens.
            if path.starts_with("/api/")
                || path.starts_with("/auth/")
                || path.starts_with("/fsc4b/")
                || path.starts_with("/organisatie/")
            {
                return ApiError::new(StatusCode::NOT_FOUND, "there is no such route")
                    .into_response();
            }
            let mut response = if path.starts_with("/assets/") {
                match assets.oneshot(request).await {
                    Ok(response) => response.map(Body::new),
                    Err(e) => match e {},
                }
            } else {
                match files.oneshot(request).await {
                    Ok(response) => response.map(Body::new),
                    Err(e) => match e {},
                }
            };
            let is_page = response
                .headers()
                .get(header::CONTENT_TYPE)
                .is_some_and(|t| t.as_bytes().starts_with(b"text/html"));
            if is_page {
                response
                    .headers_mut()
                    .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
            }
            response
        }
    })
}
