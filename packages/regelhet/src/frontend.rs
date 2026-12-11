//! The built screens of an instance: served from its directory, with a deep
//! link falling back to `index.html`, and the cache headers that keep a new
//! build from mixing with an old one.
//!
//! The page goes out for the path the instance serves itself under
//! ([`BasePath`], [`for_path`]). A build made with a relative base
//! (`POC_BASE=./`) names its files as `./assets/…`; the server writes the
//! path in front of them, and names it in a `<meta name="regelhet-basis">`
//! that the screens read (`frontend-regelhet/src/gedeeld/basis.ts`). So one
//! build serves every instance, whatever its path. The page cannot carry a
//! `<base>` for this: the security headers forbid one (`base-uri 'none'`).
//! A build made for one path names its files by that path, and only gains
//! the element.

use std::path::Path;

use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use tower::ServiceExt;
use tower_http::services::ServeDir;

use crate::api::ApiError;
use crate::base_path::BasePath;

/// The name of the `<meta>` that names the path of the instance.
const BASE_META: &str = "regelhet-basis";

/// `app` with the built frontend in `dir` behind it, when `dir` holds an
/// `index.html`: a path that is no route of the API is a file of the
/// frontend, or else its `index.html`, so a deep link opens the app. A path
/// under `/api/` or `/auth/` that is no route stays a `404` of the API, so
/// a mistyped call never gets a page back. Without the frontend the server
/// serves the API alone. The page is read at each request and written for
/// `base` ([`for_path`]).
///
/// The page names its scripts by a hash of their content, so a new build
/// gives them new names and removes the old. A browser that kept the old
/// page would then ask for scripts that are gone, and get the page back in
/// their place: the app opens without its screens. So every page goes out
/// with `no-cache`, which has the browser check it on every load, and a
/// missing file under `/assets/` is a `404`, never the page.
pub(crate) fn with_frontend(app: Router, dir: &Path, base: &BasePath) -> Router {
    let index = dir.join("index.html");
    if !index.is_file() {
        tracing::info!(frontend = %dir.display(), "no built frontend; serving the API alone");
        return app;
    }
    tracing::info!(frontend = %dir.display(), "serving the frontend");
    let files = ServeDir::new(dir).append_index_html_on_directories(false);
    let base = base.clone();
    app.fallback(move |request: Request| {
        let files = files.clone();
        let index = index.clone();
        let base = base.clone();
        async move {
            let path = request.uri().path();
            if path.starts_with("/api/") || path.starts_with("/auth/") {
                return ApiError::new(StatusCode::NOT_FOUND, "there is no such route")
                    .into_response();
            }
            if path == "/" || path == "/index.html" {
                return page(&index, &base).await;
            }
            let is_asset = path.starts_with("/assets/");
            let mut response = match files.oneshot(request).await {
                Ok(response) => response.map(Body::new),
                Err(e) => match e {},
            };
            if response.status() == StatusCode::NOT_FOUND && !is_asset {
                return page(&index, &base).await;
            }
            let is_html = response
                .headers()
                .get(header::CONTENT_TYPE)
                .is_some_and(|t| t.as_bytes().starts_with(b"text/html"));
            if is_html {
                response
                    .headers_mut()
                    .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
            }
            response
        }
    })
}

/// The page at `index`, written for `base` and never kept by the browser
/// without asking; a `500` when it cannot be read.
async fn page(index: &Path, base: &BasePath) -> Response {
    match tokio::fs::read_to_string(index).await {
        Ok(page) => (
            [
                (
                    header::CONTENT_TYPE,
                    HeaderValue::from_static("text/html; charset=utf-8"),
                ),
                (header::CACHE_CONTROL, HeaderValue::from_static("no-cache")),
            ],
            for_path(&page, base),
        )
            .into_response(),
        Err(e) => {
            tracing::error!(index = %index.display(), error = %e, "the page of the frontend does not read");
            ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "the page does not read")
                .into_response()
        }
    }
}

/// `page` for the path `base`: every `="./` or `='./` in the text, which is
/// how a build with a relative base names its files, starts with the path
/// instead, and a `<meta name="regelhet-basis">` names the path as the
/// first element of the head. A page without a head keeps its text, and its
/// screens fall back on the base of their build. The path needs no
/// escaping: a [`BasePath`] holds only letters, digits, `-`, `_`, `.` and
/// slashes. The text is the `index.html` Vite writes, which holds no
/// inline script; a page that did would have such a string rewritten too.
fn for_path(page: &str, base: &BasePath) -> String {
    let path = format!("{}/", base.prefix());
    let page = page
        .replace("=\"./", &format!("=\"{path}"))
        .replace("='./", &format!("='{path}"));
    let head = page
        .find("<head")
        .and_then(|at| page[at..].find('>').map(|end| at + end + 1));
    match head {
        Some(after) => format!(
            r#"{}<meta name="{BASE_META}" content="{path}">{}"#,
            &page[..after],
            &page[after..]
        ),
        None => page,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use http_body_util::BodyExt;

    use super::*;

    #[test]
    fn the_page_names_its_path_and_its_files_under_it() {
        let base: BasePath = "/regelhet/ggd/".parse().unwrap();
        assert_eq!(
            for_path(
                r#"<html><head lang="nl"><script src="./assets/a.js"></script><link href='./b.css'></head></html>"#,
                &base
            ),
            r#"<html><head lang="nl"><meta name="regelhet-basis" content="/regelhet/ggd/"><script src="/regelhet/ggd/assets/a.js"></script><link href='/regelhet/ggd/b.css'></head></html>"#
        );
        // A build for one path keeps its names; at the root the path is `/`.
        assert_eq!(
            for_path(
                r#"<head><script src="/x/a.js"></script></head>"#,
                &BasePath::default()
            ),
            r#"<head><meta name="regelhet-basis" content="/"><script src="/x/a.js"></script></head>"#
        );
        assert_eq!(for_path("<p>x</p>", &base), "<p>x</p>");
    }

    async fn get(app: &Router, path: &str) -> (StatusCode, String) {
        let response = app
            .clone()
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        (status, String::from_utf8_lossy(&body).into_owned())
    }

    #[tokio::test]
    async fn a_deep_link_gets_the_page_for_its_path_and_a_file_itself() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("index.html"),
            r#"<head><script src="./assets/app.js"></script></head>"#,
        )
        .unwrap();
        std::fs::create_dir(dir.path().join("assets")).unwrap();
        std::fs::write(dir.path().join("assets/app.js"), "js").unwrap();
        let base: BasePath = "/regelhet/ggd".parse().unwrap();
        let app = with_frontend(Router::new(), dir.path(), &base);
        let page = r#"<head><meta name="regelhet-basis" content="/regelhet/ggd/"><script src="/regelhet/ggd/assets/app.js"></script></head>"#.to_string();
        for path in ["/", "/index.html", "/backoffice/zaak/1"] {
            assert_eq!(
                get(&app, path).await,
                (StatusCode::OK, page.clone()),
                "{path}"
            );
        }
        assert_eq!(
            get(&app, "/assets/app.js").await,
            (StatusCode::OK, "js".into())
        );
        assert_eq!(get(&app, "/assets/weg.js").await.0, StatusCode::NOT_FOUND);
        assert_eq!(get(&app, "/api/weg").await.0, StatusCode::NOT_FOUND);
    }
}
