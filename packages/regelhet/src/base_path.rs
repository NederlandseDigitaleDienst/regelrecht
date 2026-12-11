//! The path the server serves itself under (`REGELHET_BASE_PATH`): `/` on
//! its own, or a prefix such as `/regelhet/` behind a proxy that forwards
//! the path unchanged, as the poc portal does
//! (`docs/src/content/docs/components/poc-portal.md`).
//!
//! The screens are built with the same prefix (`POC_BASE`, the `base` of
//! Vite), so the page names its scripts and calls the API under it. The
//! server puts the prefix in the router ([`BasePath::mount`]), not in a layer
//! that rewrites the URI: axum matches the path before a layer runs, so a
//! rewritten path comes too late to choose another route.

use std::str::FromStr;

use axum::Router;
use axum::response::Redirect;
use axum::routing::get;

/// Where the server is mounted: the root, or a prefix of one or more
/// segments. Kept without the closing slash (`/regelhet`), and empty for
/// the root.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BasePath(String);

/// Why a value is no base path.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "`{0}` is no base path: it is `/`, or segments of letters, digits, `-`, `_` and `.` \
     between slashes, such as `/regelhet/`"
)]
pub struct BadBasePath(pub String);

impl FromStr for BasePath {
    type Err = BadBasePath;

    /// `/`, `/regelhet`, `/regelhet/` and `regelhet` all parse; the slashes
    /// around the prefix are optional. A segment that is empty, `.` or `..`,
    /// or holds another character, does not.
    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        let trimmed = raw.trim().trim_matches('/');
        if trimmed.is_empty() {
            return Ok(Self::default());
        }
        let valid = trimmed.split('/').all(|segment| {
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && segment
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        });
        if !valid {
            return Err(BadBasePath(raw.to_string()));
        }
        Ok(Self(format!("/{trimmed}")))
    }
}

impl BasePath {
    /// The prefix without the closing slash: `/regelhet`, or empty for the
    /// root.
    pub fn prefix(&self) -> &str {
        &self.0
    }

    /// The path of the session cookie: the prefix without the closing slash,
    /// which a browser sends to `/regelhet` as well as to everything under
    /// it. With the slash it would skip `/regelhet` itself, the address the
    /// bare `/regelhet/` redirects to.
    pub fn cookie_path(&self) -> &str {
        if self.0.is_empty() { "/" } else { &self.0 }
    }

    /// `app` under this path. At the root it is `app` itself. Under a prefix
    /// `/regelhet` and everything below it reach `app` without the prefix;
    /// `nest` does not route the bare `/regelhet/`, so that one redirects to
    /// `/regelhet`. `/health` also answers outside the prefix, for a probe
    /// of the platform that does not know it.
    pub fn mount(&self, app: Router) -> Router {
        if self.0.is_empty() {
            return app;
        }
        self.nest_into(Router::new().route("/health", get(|| async { "ok" })), app)
    }

    /// `apps`, each under its own path, in one router, as several
    /// instances of the server in one process serve them
    /// ([`crate::instances`]). Each path is mounted as [`BasePath::mount`]
    /// mounts one, and `/health` answers once, outside them all. The paths
    /// above the first, such as `/regelhet` above `/regelhet/gemeente`,
    /// lead to it, so an address that names no instance opens the first.
    /// The paths must not overlap ([`BasePath::overlaps`]), and none may be
    /// the root or `/health`: axum refuses a second route there
    /// ([`crate::instances`] checks both).
    pub fn mount_all(apps: Vec<(BasePath, Router)>) -> Router {
        let mut router = Router::new().route("/health", get(|| async { "ok" }));
        if let Some((first, _)) = apps.first() {
            let segments: Vec<&str> = first.segments().collect();
            for n in 1..segments.len() {
                let above = format!("/{}", segments[..n].join("/"));
                let to = first.0.clone();
                let redirect = move || async move { Redirect::temporary(&to) };
                router = router
                    .route(&above, get(redirect.clone()))
                    .route(&format!("{above}/"), get(redirect));
            }
            let to = first.0.clone();
            router = router.route("/", get(move || async move { Redirect::temporary(&to) }));
        }
        for (base, app) in apps {
            router = base.nest_into(router, app);
        }
        router
    }

    /// Whether this path and `other` share an address: the one is the
    /// other, or lies above it, segment by segment. `/regelhet` lies above
    /// `/regelhet/ggd`, not above `/regelhet-ggd`. The root lies above
    /// every path.
    pub fn overlaps(&self, other: &BasePath) -> bool {
        let (mut a, mut b) = (self.segments(), other.segments());
        loop {
            match (a.next(), b.next()) {
                (Some(x), Some(y)) if x == y => {}
                (Some(_), Some(_)) => return false,
                _ => return true,
            }
        }
    }

    /// The segments of the path, none for the root.
    fn segments(&self) -> impl Iterator<Item = &str> {
        self.0.split('/').filter(|s| !s.is_empty())
    }

    /// `router` with `app` under this path, which is not the root, and the
    /// bare path with its closing slash leading to the path without it.
    fn nest_into(&self, router: Router, app: Router) -> Router {
        let to = self.0.clone();
        router
            .route(
                &format!("{}/", self.0),
                get(move || async move { Redirect::permanent(&to) }),
            )
            .nest(&self.0, app)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use tower::ServiceExt;

    use super::*;

    #[test]
    fn the_slashes_around_a_prefix_are_optional() {
        for raw in ["/regelhet/", "/regelhet", "regelhet", " /regelhet/ "] {
            let base: BasePath = raw.parse().unwrap();
            assert_eq!(base.prefix(), "/regelhet", "{raw}");
            assert_eq!(base.cookie_path(), "/regelhet", "{raw}");
        }
        let nested: BasePath = "/a/b/".parse().unwrap();
        assert_eq!(nested.prefix(), "/a/b");
    }

    #[test]
    fn the_root_has_no_prefix() {
        for raw in ["/", "", "  "] {
            let base: BasePath = raw.parse().unwrap();
            assert_eq!(base, BasePath::default(), "{raw:?}");
            assert_eq!(base.prefix(), "");
            assert_eq!(base.cookie_path(), "/");
        }
    }

    #[test]
    fn a_path_with_another_character_or_an_empty_segment_is_refused() {
        for raw in [
            "/a b/",
            "/a//b/",
            "/../",
            "/a/./b",
            "/regelhet?x",
            "/r%2fx/",
        ] {
            assert_eq!(
                raw.parse::<BasePath>(),
                Err(BadBasePath(raw.to_string())),
                "{raw}"
            );
        }
    }

    async fn status_and_location(app: &Router, path: &str) -> (StatusCode, Option<String>) {
        let response = app
            .clone()
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let location = response
            .headers()
            .get(header::LOCATION)
            .map(|l| l.to_str().unwrap().to_string());
        (response.status(), location)
    }

    #[tokio::test]
    async fn under_a_prefix_the_app_answers_there_and_nowhere_else() {
        let app = Router::new()
            .route("/health", get(|| async { "ok" }))
            .route("/other", get(|| async { "other" }));
        let base: BasePath = "/regelhet/".parse().unwrap();
        let mounted = base.mount(app.clone());
        assert_eq!(
            status_and_location(&mounted, "/regelhet/health").await,
            (StatusCode::OK, None)
        );
        assert_eq!(
            status_and_location(&mounted, "/other").await.0,
            StatusCode::NOT_FOUND
        );
        // The probe of the platform knows no prefix.
        assert_eq!(
            status_and_location(&mounted, "/health").await,
            (StatusCode::OK, None)
        );
        assert_eq!(
            status_and_location(&mounted, "/regelhet/").await,
            (StatusCode::PERMANENT_REDIRECT, Some("/regelhet".into()))
        );
        let at_root = BasePath::default().mount(app);
        assert_eq!(
            status_and_location(&at_root, "/health").await,
            (StatusCode::OK, None)
        );
    }

    #[test]
    fn paths_overlap_when_one_lies_above_the_other() {
        let p = |raw: &str| raw.parse::<BasePath>().unwrap();
        assert!(p("/regelhet/").overlaps(&p("/regelhet/ggd/")));
        assert!(p("/regelhet/ggd/").overlaps(&p("/regelhet/")));
        assert!(p("/a/").overlaps(&p("/a/")));
        assert!(BasePath::default().overlaps(&p("/a/")));
        assert!(!p("/regelhet/").overlaps(&p("/regelhet-ggd/")));
        assert!(!p("/regelhet/gemeente/").overlaps(&p("/regelhet/ggd/")));
    }

    #[tokio::test]
    async fn several_apps_each_answer_under_their_own_path() {
        let app =
            |name: &'static str| Router::new().route("/naam", get(move || async move { name }));
        let gemeente: BasePath = "/regelhet/gemeente/".parse().unwrap();
        let ggd: BasePath = "/regelhet/ggd/".parse().unwrap();
        let mounted = BasePath::mount_all(vec![(gemeente, app("gemeente")), (ggd, app("ggd"))]);
        for (path, name) in [
            ("/regelhet/gemeente/naam", "gemeente"),
            ("/regelhet/ggd/naam", "ggd"),
        ] {
            let response = mounted
                .clone()
                .oneshot(Request::get(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK, "{path}");
            let body = http_body_util::BodyExt::collect(response.into_body())
                .await
                .unwrap();
            assert_eq!(body.to_bytes(), name, "{path}");
        }
        assert_eq!(
            status_and_location(&mounted, "/health").await,
            (StatusCode::OK, None)
        );
        assert_eq!(
            status_and_location(&mounted, "/regelhet/ggd/").await,
            (StatusCode::PERMANENT_REDIRECT, Some("/regelhet/ggd".into()))
        );
        // The paths above the first lead to it.
        for above in ["/", "/regelhet", "/regelhet/"] {
            assert_eq!(
                status_and_location(&mounted, above).await,
                (
                    StatusCode::TEMPORARY_REDIRECT,
                    Some("/regelhet/gemeente".into())
                ),
                "{above}"
            );
        }
        assert_eq!(
            status_and_location(&mounted, "/regelhet/elders").await.0,
            StatusCode::NOT_FOUND
        );
    }
}
