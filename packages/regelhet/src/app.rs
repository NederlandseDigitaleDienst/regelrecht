//! What the server is built from.
//!
//! The server runs on a [`ControllableClock`] that starts on the case's
//! `speeldatum`, with the store the configuration names ([`InMemoryStore`]
//! or [`PostgresStore`]), and the test login ([`crate::login`]).
//!
//! The surface decides the routes ([`crate::api::router`]), the session
//! cookie and the mark on each session ([`crate::sessions::SurfaceSessions`]),
//! and which build of the screens is served: the directory of the surface's
//! name under `REGELHET_FRONTEND`.
//!
//! When Postgres is asked for and cannot be reached or migrated, the server
//! does not start: it never falls back to memory. The sessions then live
//! beside the chronicles ([`crate::sessions`]), so an instance that
//! restarts keeps its logins and a second instance of the same surface
//! serves them too.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::middleware;
use regelrecht_poc_chronolexografie::kern::Corpus;
use sqlx::PgPool;
use tower_sessions_memory_store::MemoryStore;

use crate::api::{AppState, router};
use crate::case::{self, CaseError};
use crate::clock::ControllableClock;
use crate::config::{Config, StoreChoice};
use crate::frontend::with_frontend;
use crate::link::clock::PeerClock;
use crate::link::{Link, LinkError};
use crate::service::{Service, ServiceError};
use crate::sessions::{postgres_sessions, with_sessions};
use crate::store::memory::InMemoryStore;
use crate::store::postgres::{CONNECT_TIMEOUT, PostgresStore};
use crate::store::{ChronicleStore, StoreError};

/// Why the server does not start.
#[derive(Debug, thiserror::Error)]
pub enum StartupError {
    #[error(
        "REGELHET_SUBJECT_CLAIM is `{0}`, while the case logs in on `{1}` (inloggen.sleutel); \
         set it to `{1}` or leave it out"
    )]
    ClaimNotCaseKey(String, String),
    #[error("the chronicle store ({store}): {source}")]
    Store {
        store: &'static str,
        source: StoreError,
    },
    #[error("the session store: {0}")]
    Sessions(String),
    #[error("the case: {0}")]
    Case(#[from] CaseError),
    #[error("the service: {0}")]
    Service(#[from] ServiceError),
    #[error("the link: {0}")]
    Link(#[from] LinkError),
}

/// The router of the server for `config`.
///
/// # Errors
///
/// When the manifest gives no case to run, the subject claim does not fit
/// the case, the stores do not open, the link does not open, or the
/// service does not start.
pub async fn build(config: &Config) -> Result<Router, StartupError> {
    let corpus = load_case(&config.manifest, config.case.as_deref())?;
    let app = build_unmounted(config, corpus).await?;
    Ok(with_security_headers(config.base_path.mount(app)))
}

/// The case `case` of the manifest `manifest`, or its only case; what the
/// loading noted goes to the log.
///
/// # Errors
///
/// [`StartupError::Case`] when the manifest gives no such case.
pub fn load_case(manifest: &Path, case: Option<&str>) -> Result<Corpus, StartupError> {
    let (corpus, messages) = case::load_chosen(manifest, case)?;
    for message in &messages {
        tracing::warn!(%message, "loading the case");
    }
    Ok(corpus)
}

/// The routes of the server for `config` on the case `corpus`, not yet
/// under its base path and without the security headers, which [`build`]
/// adds. The host of the PoC (`src/bin/regelhet-poc`) mounts several
/// servers built this way in one process.
///
/// # Errors
///
/// As [`build`], apart from loading the case.
pub async fn build_unmounted(config: &Config, corpus: Corpus) -> Result<Router, StartupError> {
    let subject_claim = subject_claim_of(config, &corpus)?;
    let stores = open_store(&config.store, CONNECT_TIMEOUT).await?;
    let clock = Arc::new(ControllableClock::new(
        Arc::clone(&stores.chronicles),
        corpus.casus.speeldatum,
    ));
    let today = clock.day().await.map_err(|source| StartupError::Store {
        store: config.store.name(),
        source,
    })?;
    tracing::info!(
        surface = %config.surface,
        case = %corpus.casus.id,
        manifest = %config.manifest.display(),
        today = %today,
        store = config.store.name(),
        "starting"
    );
    let own = config
        .own_cell
        .clone()
        .unwrap_or_else(|| corpus.casus.cel.clone());
    let link = Link::open(&config.link, &own)?
        .map(|link| Arc::new(link.with_names(|cell| corpus.cel_naam(cell).to_string())));
    if let Some(link) = &link {
        tracing::info!(cell = %own, peers = ?link.cells().collect::<Vec<_>>(), "linked with other servers");
    }
    let service = Service::start_as(
        corpus,
        stores.chronicles,
        Arc::clone(&clock) as _,
        own,
        link.clone(),
    )
    .await?
    .with_heavy_work(config.heavy);
    // The checks at the start run on this server's own clock; from then on
    // the day comes from the server it follows.
    let service = match (&config.clock_of, &link) {
        (None, _) => service,
        (Some(cell), Some(link)) => {
            tracing::info!(%cell, "the clock follows the server of a linked cell");
            service.with_clock(Arc::new(PeerClock::new(cell, Arc::clone(link))?))
        }
        (Some(cell), None) => return Err(LinkError::ClockOfUnlinked(cell.clone()).into()),
    };
    let state = AppState::new(Arc::new(service), config.surface, clock, &subject_claim)
        .with_accent(config.accent)
        .with_title(config.title.clone())
        .with_link(link);
    serve(state, config, stores.sessions).await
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

/// The routes for `state`, with its screens and its sessions in `sessions`
/// (Postgres) or in memory; the base path of `config` names the cookie's
/// path and the path the page is written for ([`crate::frontend`]), but
/// does not mount the routes.
///
/// # Errors
///
/// [`StartupError::Sessions`] when the sessions table cannot be made.
async fn serve(
    state: AppState,
    config: &Config,
    sessions: Option<PgPool>,
) -> Result<Router, StartupError> {
    let frontend = config.frontend.join(config.surface.name());
    let app = with_frontend(router(state.clone()), &frontend, &config.base_path).layer(
        middleware::from_fn_with_state(state, regelrecht_auth::refresh_session_token::<AppState>),
    );
    let (surface, path) = (config.surface, config.base_path.cookie_path());
    let app = match sessions {
        None => with_sessions(app, MemoryStore::default(), surface, path),
        Some(pool) => with_sessions(app, postgres_sessions(pool).await?, surface, path),
    };
    Ok(app)
}

/// `router` with a span per request in the log. The span names the path,
/// not the whole URI: a query has no place in a log.
pub fn with_request_spans(router: Router) -> Router {
    router.layer(
        tower_http::trace::TraceLayer::new_for_http().make_span_with(
            |request: &axum::http::Request<axum::body::Body>| {
                tracing::debug_span!(
                    "request",
                    method = %request.method(),
                    path = %request.uri().path(),
                )
            },
        ),
    )
}

/// `app` with the security headers the other services of the workspace set
/// ([`regelrecht_auth::security_headers`]), as its outermost layer so the
/// frontend's fallback is covered too. The policy is the editor's: an SPA
/// with the NLDD components, a WebAssembly engine and calls to its own
/// origin only.
pub fn with_security_headers(app: Router) -> Router {
    app.layer(middleware::from_fn(
        regelrecht_auth::security_headers::security_headers(
            regelrecht_auth::security_headers::EDITOR_CSP,
        ),
    ))
}

/// The stores a configuration opens: the chronicles, and the database the
/// sessions share with them when they live in Postgres.
#[derive(Debug)]
struct Stores {
    chronicles: Arc<dyn ChronicleStore>,
    sessions: Option<PgPool>,
}

/// The store `choice` names, opened; a connection to Postgres may take
/// `timeout`.
///
/// # Errors
///
/// [`StartupError::Store`] when Postgres cannot be reached or migrated.
async fn open_store(choice: &StoreChoice, timeout: Duration) -> Result<Stores, StartupError> {
    match choice {
        StoreChoice::Memory => Ok(Stores {
            chronicles: Arc::new(InMemoryStore::new()),
            sessions: None,
        }),
        StoreChoice::Postgres {
            url,
            max_connections,
        } => match PostgresStore::connect_within(url, timeout, *max_connections).await {
            Ok(store) => Ok(Stores {
                sessions: Some(store.pool().clone()),
                chronicles: Arc::new(store),
            }),
            Err(source) => Err(StartupError::Store {
                store: choice.name(),
                source,
            }),
        },
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::path::PathBuf;

    use regelrecht_shared::postgres::test_utils::TestDatabase;

    use super::*;
    use crate::case::FIXTURE;
    use crate::config::DEFAULT_PORT;
    use crate::store::postgres::{PoolSize, SCHEMA};
    use crate::surface::Surface;

    fn config() -> Config {
        Config {
            surface: Surface::All,
            store: StoreChoice::Memory,
            manifest: PathBuf::from(FIXTURE),
            case: None,
            frontend: PathBuf::from("/nonexistent/frontend"),
            port: DEFAULT_PORT,
            base_path: crate::base_path::BasePath::default(),
            subject_claim: None,
            accent: None,
            title: None,
            heavy: crate::service::HeavyWork::default(),
            own_cell: None,
            link: crate::link::settings::LinkSettings::default(),
            clock_of: None,
        }
    }

    #[tokio::test]
    async fn two_instances_starting_at_once_on_a_new_database_both_start() {
        let database = TestDatabase::create().await;
        let mut c = config();
        // On the smallest pool: each runs the store's migration and the
        // sessions' migration, each holding a lock on one connection while
        // it migrates on the other.
        c.store = StoreChoice::Postgres {
            url: database.url().to_string(),
            max_connections: PoolSize::try_from(PoolSize::MIN).unwrap(),
        };
        let mut b = c.clone();
        c.surface = Surface::Citizen;
        b.surface = Surface::Backoffice;
        let (first, second) = tokio::join!(build(&c), build(&b));
        let _citizens = first.unwrap();
        let _backoffice = second.unwrap();
    }

    #[tokio::test]
    async fn an_unreachable_postgres_does_not_fall_back_to_memory() {
        // Port 1 on the loopback: nothing listens.
        let choice = StoreChoice::postgres("postgres://regelhet@127.0.0.1:1/regelrecht");
        let e = open_store(&choice, Duration::from_millis(500))
            .await
            .unwrap_err();
        assert!(
            matches!(
                e,
                StartupError::Store {
                    store: "postgres",
                    ..
                }
            ),
            "{e}"
        );
    }

    #[tokio::test]
    async fn the_server_starts_on_postgres_with_its_sessions_beside_the_chronicles() {
        let database = TestDatabase::create().await;
        let mut c = config();
        c.store = StoreChoice::postgres(database.url().to_string());
        let _router = build(&c).await.unwrap();
        let pool = PgPool::connect(database.url()).await.unwrap();
        let tables: Vec<String> = sqlx::query_scalar(
            "SELECT table_name::text FROM information_schema.tables \
             WHERE table_schema = $1 AND table_name = 'sessions'",
        )
        .bind(SCHEMA)
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(tables, ["sessions"]);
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
