//! What the server is built from.
//!
//! The server runs on a [`ControllableClock`] that starts on the case's
//! `speeldatum`, with the chronicles and the sessions in memory
//! ([`InMemoryStore`]), and the test login ([`crate::login`]). Both are gone
//! when the server stops.
//!
//! The surface decides the routes ([`crate::api::router`]), the session
//! cookie and the mark on each session ([`crate::sessions::SurfaceSessions`]),
//! and which build of the screens is served: the directory of the surface's
//! name under `REGELHET_FRONTEND`.

use std::sync::Arc;

use axum::Router;
use axum::middleware;
use regelrecht_poc_chronolexografie::kern::Corpus;
use tower_sessions_memory_store::MemoryStore;

use crate::api::{AppState, router};
use crate::case::{self, CaseError};
use crate::clock::{Clock, ControllableClock};
use crate::config::Config;
use crate::frontend::with_frontend;
use crate::service::{Service, ServiceError};
use crate::sessions::with_sessions;
use crate::store::memory::InMemoryStore;
use crate::store::{ChronicleStore, StoreError};

/// Why the server does not start.
#[derive(Debug, thiserror::Error)]
pub enum StartupError {
    #[error(
        "REGELHET_SUBJECT_CLAIM is `{0}`, while the case logs in on `{1}` (inloggen.sleutel); \
         set it to `{1}` or leave it out"
    )]
    ClaimNotCaseKey(String, String),
    #[error("the chronicle store: {0}")]
    Store(#[from] StoreError),
    #[error("the case: {0}")]
    Case(#[from] CaseError),
    #[error("the service: {0}")]
    Service(#[from] ServiceError),
}

/// The router of the server for `config`.
///
/// # Errors
///
/// When the manifest gives no case to run, the subject claim does not fit
/// the case, the store fails, or the service does not start.
pub async fn build(config: &Config) -> Result<Router, StartupError> {
    let (corpus, messages) = case::load_chosen(&config.manifest, config.case.as_deref())?;
    for message in &messages {
        tracing::warn!(%message, "loading the case");
    }
    let subject_claim = subject_claim_of(config, &corpus)?;
    let chronicles: Arc<dyn ChronicleStore> = Arc::new(InMemoryStore::new());
    let clock = Arc::new(ControllableClock::new(
        Arc::clone(&chronicles),
        corpus.casus.speeldatum,
    ));
    let today = clock.today().await?;
    tracing::info!(
        surface = %config.surface,
        case = %corpus.casus.id,
        manifest = %config.manifest.display(),
        today = %today,
        "starting"
    );
    let service = Service::start(corpus, chronicles, Arc::clone(&clock) as _)
        .await?
        .with_heavy_work(config.heavy);
    let state = AppState::new(Arc::new(service), config.surface, clock, &subject_claim)
        .with_accent(config.accent)
        .with_title(config.title.clone());
    Ok(serve(state, config))
}

/// The claim that identifies an applicant: the one the configuration sets,
/// or else the key the case logs in on.
///
/// # Errors
///
/// [`StartupError::ClaimNotCaseKey`] when the configuration sets another
/// claim than the key the case logs in on.
fn subject_claim_of(config: &Config, corpus: &Corpus) -> Result<String, StartupError> {
    // A case that logs in on a key of its own fills that key, whatever the
    // setting: a KvK number under `bsn` would pass no check of either.
    if let (Some(set), Some(login)) = (&config.subject_claim, &corpus.casus.inloggen)
        && *set != login.sleutel
    {
        return Err(StartupError::ClaimNotCaseKey(
            set.clone(),
            login.sleutel.clone(),
        ));
    }
    Ok(config.subject_claim_for(corpus.casus.inloggen.as_ref().map(|l| l.sleutel.as_str())))
}

/// The routes for `state`, with its screens and its sessions in memory,
/// under the base path of `config`, and the security headers around
/// everything.
fn serve(state: AppState, config: &Config) -> Router {
    let frontend = config.frontend.join(config.surface.name());
    let app = with_frontend(router(state.clone()), &frontend).layer(
        middleware::from_fn_with_state(state, regelrecht_auth::refresh_session_token::<AppState>),
    );
    let app = with_sessions(
        app,
        MemoryStore::default(),
        config.surface,
        config.https,
        config.base_path.cookie_path(),
    );
    with_security_headers(config.base_path.mount(app))
}

/// `app` with the security headers the other services of the workspace set
/// ([`regelrecht_auth::security_headers`]), as its outermost layer so the
/// frontend's fallback is covered too. The policy is the editor's: an SPA
/// with the NLDD components, a WebAssembly engine and calls to its own
/// origin only.
fn with_security_headers(app: Router) -> Router {
    app.layer(middleware::from_fn(
        regelrecht_auth::security_headers::security_headers(
            regelrecht_auth::security_headers::EDITOR_CSP,
        ),
    ))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::case::FIXTURE;
    use crate::config::DEFAULT_PORT;
    use crate::surface::Surface;

    fn config() -> Config {
        Config {
            surface: Surface::All,
            manifest: PathBuf::from(FIXTURE),
            case: None,
            frontend: PathBuf::from("/nonexistent/frontend"),
            port: DEFAULT_PORT,
            base_path: crate::base_path::BasePath::default(),
            subject_claim: None,
            accent: None,
            title: None,
            https: false,
            heavy: crate::service::HeavyWork::default(),
        }
    }

    #[tokio::test]
    async fn the_server_starts_on_the_manifest_without_its_screens() {
        // The frontend directory of `config` does not exist: the server
        // serves the API alone.
        let _router = build(&config()).await.unwrap();
    }

    #[tokio::test]
    async fn a_manifest_without_a_case_does_not_start() {
        let mut c = config();
        c.manifest = PathBuf::from("/nonexistent/bron.yaml");
        let e = build(&c).await.unwrap_err();
        assert!(matches!(e, StartupError::Case(_)), "{e}");
    }

    #[tokio::test]
    async fn a_case_the_manifest_does_not_make_does_not_start() {
        let mut c = config();
        c.case = Some("zorgtoeslag".into());
        let e = build(&c).await.unwrap_err();
        assert!(
            matches!(e, StartupError::Case(CaseError::UnknownCase { .. })),
            "{e}"
        );
    }
}
