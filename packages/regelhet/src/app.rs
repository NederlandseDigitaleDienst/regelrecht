//! What the server is built from in each mode, and the refusals that keep it
//! from starting where it would run unsafely.
//!
//! The store, the clock and the login are chosen apart:
//!
//! - test mode runs on a [`ControllableClock`] that starts on the case's
//!   `speeldatum`, with the store the configuration names ([`InMemoryStore`]
//!   or [`PostgresStore`]), and logs in through Keycloak when OIDC is
//!   configured, or else through the test login;
//! - stable mode runs on the [`RealClock`], with Postgres and the login
//!   through Keycloak. The configuration already refuses it without them
//!   ([`crate::config`]); [`build_with`] refuses once more, so no caller can
//!   hand it the test login. The same holds for the surface: stable mode
//!   serves one side ([`crate::surface::Surface`]), never both.
//!
//! The surface decides the routes ([`crate::api::router`]), the session
//! cookie and the mark on each session ([`SurfaceSessions`]), and which
//! build of the screens is served: the directory of the surface's name
//! under `REGELHET_FRONTEND`.
//!
//! The front of an organisation (`REGELHET_ROL=organisatie`) is built
//! apart ([`build_front`]): no case, no store and no clock, the login and the
//! sessions in memory as the process's, and the build `organisatie` of the
//! screens. A process that belongs to an organisation gets the check of its
//! statements ([`crate::organisatie::statement::Acceptor`]).
//!
//! When Postgres is asked for and cannot be reached or migrated, the server
//! does not start: it never falls back to memory. The sessions live beside
//! the chronicles ([`crate::login`]), and so do the challenges and sessions
//! of FSC voor Burgers ([`crate::fsc4b`]) when that channel is configured.

use std::sync::Arc;
use std::time::Duration;

use std::path::Path;

use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware;
use axum::response::IntoResponse;
use sqlx::PgPool;
use tower::ServiceExt;
use tower_http::services::{ServeDir, ServeFile};
use tower_sessions::cookie::time::Duration as CookieDuration;
use tower_sessions::{ExpiredDeletion, Expiry, SessionManagerLayer, SessionStore};
use tower_sessions_memory_store::MemoryStore;

use crate::api::{ApiError, AppState, Organisation, router};
use crate::case::{self, CaseError};
use crate::clock::{Clock, ControllableClock, RealClock};
use crate::config::{
    Config, DEFAULT_SUBJECT_CLAIM, FrontSettings, Fsc4bChoice, Mode, Role, StoreChoice,
};
use crate::fsc4b::{Fsc4b, Fsc4bError};
use crate::link::{Link, LinkError};
use crate::login::{Login, SESSION_TABLE, SurfaceSessions};
use crate::organisatie::statement::{Acceptor, StatementError};
use crate::organisatie::{FrontError, FrontState};
use crate::service::{Service, ServiceError};
use crate::store::memory::InMemoryStore;
use crate::store::postgres::{
    CONNECT_TIMEOUT, MIGRATION_LOCK_KEY, PoolSize, PostgresStore, SCHEMA,
};
use crate::store::{ChronicleStore, StoreError};
use crate::surface::Surface;

/// How long a session lasts without a request, as the editor's.
const SESSION_INACTIVITY_HOURS: i64 = 8;

/// How often expired sessions are removed from Postgres.
const SESSION_CLEANUP_INTERVAL: Duration = Duration::from_secs(60);

/// Why the server does not start.
#[derive(Debug, thiserror::Error)]
pub enum StartupError {
    #[error(
        "stable mode needs the login through Keycloak, the chronicles in Postgres and the real \
         clock; it was given the test login or the store in memory"
    )]
    StableNeedsLogin,
    #[error("stable mode serves citizens or employees, not both on one address")]
    StableNeedsOneSurface,
    #[error(
        "the case has a simulated login step (inloggen.inlogstap) with the shared password of \
         the simulation; stable mode does not record a simulated authentication"
    )]
    StableSimulatedLoginStep,
    #[error(
        "Vlam is off in stable mode: it sends the decision to a language model outside this server"
    )]
    StableVlam,
    #[error("FSC voor Burgers serves citizens, and this instance serves the back office")]
    Fsc4bOnBackoffice,
    #[error(
        "the case identifies an applicant by `{0}`, which {1} does not carry; \
         set REGELHET_SUBJECT_CLAIM={0} so the login asks for it"
    )]
    CaseClaim(String, &'static str),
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
    #[error("the login: {0}")]
    Login(String),
    #[error("the case: {0}")]
    Case(#[from] CaseError),
    #[error("the service: {0}")]
    Service(#[from] ServiceError),
    #[error("FSC voor Burgers: {0}")]
    Fsc4b(#[from] Fsc4bError),
    #[error("the link with other cells: {0}")]
    Link(#[from] LinkError),
    #[error("the front of the organisation: {0}")]
    Front(#[from] FrontError),
    #[error("the organisation's key: {0}")]
    OrganisationKey(#[from] StatementError),
}

/// The directory of the screens of an organisation's front, under
/// `REGELHET_FRONTEND`, on every surface.
pub const FRONT_SCREENS: &str = "organisatie";

/// The router of the server for `config`, with its login discovered.
///
/// # Errors
///
/// When OIDC discovery fails, and as [`build_with`].
pub async fn build(config: &Config) -> Result<Router, StartupError> {
    let login = Login::discover(&config.login)
        .await
        .map_err(StartupError::Login)?;
    build_with(config, login).await
}

/// The router of the server for `config` with the login `login`.
///
/// # Errors
///
/// [`StartupError::StableNeedsLogin`] in stable mode with the test login or
/// the store in memory, [`StartupError::StableNeedsOneSurface`] in stable
/// mode on [`Surface::All`], [`StartupError::StableVlam`] in stable mode
/// with Vlam, [`StartupError::StableSimulatedLoginStep`] in stable mode for
/// a case with a simulated login step; otherwise when the
/// manifest gives no case to run, the stores do not open, or the service
/// does not start.
pub async fn build_with(config: &Config, login: Login) -> Result<Router, StartupError> {
    let membership = match &config.role {
        Role::Organisation(settings) => return build_front(config, settings, login),
        Role::Process(membership) => membership.as_ref(),
    };
    let stable = config.mode == Mode::Stable;
    if stable && (matches!(login, Login::TestLogin) || config.store == StoreChoice::Memory) {
        return Err(StartupError::StableNeedsLogin);
    }
    if stable && config.surface == Surface::All {
        return Err(StartupError::StableNeedsOneSurface);
    }
    // The configuration refuses it already; a Config built by hand does not
    // pass that check.
    if stable && config.vlam.is_some() {
        return Err(StartupError::StableVlam);
    }
    if !config.surface.serves_citizens() && !matches!(config.fsc4b, Fsc4bChoice::Off) {
        return Err(StartupError::Fsc4bOnBackoffice);
    }
    let files = case::files(&config.manifest)?;
    let (corpus, messages) = case::from_files(files.clone(), config.case.as_deref())?;
    for message in &messages {
        tracing::warn!(%message, "loading the case");
    }
    // The login step is a simulation: it takes one password every user
    // shares, and the authentication it records is made up. A stable
    // chronicle keeps what happened, so it records none.
    if stable
        && corpus
            .casus
            .inloggen
            .as_ref()
            .is_some_and(|l| l.inlogstap.is_some())
    {
        return Err(StartupError::StableSimulatedLoginStep);
    }
    let subject_claim =
        config.subject_claim_for(corpus.casus.inloggen.as_ref().map(|l| l.sleutel.as_str()));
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
    // The configuration checked its claim against Keycloak and FSC voor
    // Burgers; one the case brings is checked here.
    if config.subject_claim.is_none() && subject_claim != DEFAULT_SUBJECT_CLAIM {
        if matches!(login, Login::Oidc(_)) {
            return Err(StartupError::CaseClaim(
                subject_claim,
                "the login through Keycloak",
            ));
        }
        if !matches!(config.fsc4b, Fsc4bChoice::Off) {
            return Err(StartupError::CaseClaim(subject_claim, "FSC voor Burgers"));
        }
    }
    let stores = open_store(&config.store, CONNECT_TIMEOUT, stable).await?;
    // The test clock keeps its day in the store, so instances on one store
    // tell the same date.
    let controllable = (!stable).then(|| {
        Arc::new(ControllableClock::new(
            Arc::clone(&stores.chronicles),
            corpus.casus.speeldatum,
        ))
    });
    let clock: Arc<dyn Clock> = match &controllable {
        Some(c) => Arc::clone(c) as _,
        None => Arc::new(RealClock),
    };
    let fsc4b = Fsc4b::open(&config.fsc4b, config.mode, stores.sessions.clone())?;
    let today = clock.today().await.map_err(|source| StartupError::Store {
        store: config.store.name(),
        source,
    })?;
    tracing::info!(
        mode = %config.mode,
        surface = %config.surface,
        case = %corpus.casus.id,
        manifest = %config.manifest.display(),
        today = %today,
        store = config.store.name(),
        login = ?login,
        fsc4b = ?config.fsc4b,
        vlam = ?config.vlam,
        "starting"
    );
    let service = Service::start(corpus, stores.chronicles, clock)
        .await?
        .with_link(
            config.link.party.as_deref(),
            config.link.peers.iter().map(|p| p.cell.clone()),
        )?
        .with_fallback_entry(config.mode == Mode::Test)
        .with_heavy_work(config.heavy);
    let link = Link::open(
        &config.link,
        service.own_cell(),
        config.mode,
        regelrecht_auth::http_client(),
    )?;
    let service = Arc::new(service);
    let secure = login.secure_cookie() || config.https;
    let mut state = AppState::new(
        Arc::clone(&service),
        config.mode,
        config.surface,
        controllable,
        login,
        &subject_claim,
    );
    state = state
        .with_accent(config.accent)
        .with_title(config.title.clone());
    if let Some(vlam) = &config.vlam {
        state = state.with_vlam(vlam.clone());
    }
    if let Some(fsc4b) = fsc4b {
        let fsc4b = fsc4b
            .with_bundle(files)
            .with_origins(config.fsc4b_origins.clone());
        state = state.with_fsc4b(Arc::new(fsc4b));
    }
    if let Some(link) = link {
        let link = Arc::new(link);
        tracing::info!(own = %service.own_cell(), linked = ?link.cells().collect::<Vec<_>>(), "link open");
        link.spawn(service);
        state = state.with_link(link);
    }
    if let Some(membership) = membership {
        tracing::info!(
            organisation = %membership.organisation_id,
            process = %membership.process_id,
            "belongs to an organisation"
        );
        state = state.with_organisation(Organisation {
            name: membership.name.clone(),
            url: membership.url.clone(),
            acceptor: Arc::new(Acceptor::build(membership, config.surface, config.mode)?),
        });
    }
    let frontend = config.frontend.join(config.surface.name());
    // Around everything, so that an error under /fsc4b/ carries it too.
    let cors = state.fsc4b().and_then(|f| crate::fsc4b::cors(f.origins()));
    let app = with_frontend(router(state.clone()), &frontend).layer(
        middleware::from_fn_with_state(state, regelrecht_auth::refresh_session_token::<AppState>),
    );
    let surface = config.surface;
    let app = match stores.sessions {
        None => with_sessions(app, MemoryStore::default(), surface, secure),
        Some(pool) => with_sessions(app, postgres_sessions(pool).await?, surface, secure),
    };
    Ok(match cors {
        Some(layer) => app.layer(layer),
        None => app,
    })
}

/// The router of the front of an organisation `settings` describe: its
/// routes ([`crate::organisatie::router`]), its screens and the sessions in
/// memory.
///
/// # Errors
///
/// [`StartupError::StableNeedsLogin`] in stable mode, which the
/// configuration already refuses; [`StartupError::Front`] when the processes
/// or the key cannot be read.
fn build_front(
    config: &Config,
    settings: &FrontSettings,
    login: Login,
) -> Result<Router, StartupError> {
    if config.mode == Mode::Stable {
        return Err(StartupError::StableNeedsLogin);
    }
    let secure = login.secure_cookie() || config.https;
    let state = FrontState::build(config, settings, login)?;
    let frontend = config.frontend.join(FRONT_SCREENS);
    let app = with_frontend(crate::organisatie::router(state.clone()), &frontend).layer(
        middleware::from_fn_with_state(state, regelrecht_auth::refresh_session_token::<FrontState>),
    );
    Ok(with_sessions(
        app,
        MemoryStore::default(),
        config.surface,
        secure,
    ))
}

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
fn with_frontend(app: Router, dir: &Path) -> Router {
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

/// `app` with its sessions in `store`, under the cookie of `surface` and
/// marked with it.
fn with_sessions<St: SessionStore + Clone>(
    app: Router,
    store: St,
    surface: Surface,
    secure: bool,
) -> Router {
    let layer = SessionManagerLayer::new(SurfaceSessions::new(store, surface))
        .with_name(surface.session_cookie())
        .with_expiry(Expiry::OnInactivity(CookieDuration::hours(
            SESSION_INACTIVITY_HOURS,
        )))
        .with_same_site(tower_sessions::cookie::SameSite::Lax)
        .with_http_only(true)
        .with_secure(secure);
    app.layer(layer)
}

/// The session store in the table [`SESSION_TABLE`] of the schema
/// [`SCHEMA`], made if it is not there, with a task that removes expired
/// sessions. The table is made under the advisory lock of the schema's
/// migrations, so two instances that start at once on a new database do not
/// both make it.
///
/// # Errors
///
/// [`StartupError::Sessions`] when the table cannot be made.
async fn postgres_sessions(
    pool: PgPool,
) -> Result<tower_sessions_sqlx_store::PostgresStore, StartupError> {
    let store = tower_sessions_sqlx_store::PostgresStore::new(pool.clone())
        .with_schema_name(SCHEMA)
        .and_then(|s| s.with_table_name(SESSION_TABLE))
        .map_err(StartupError::Sessions)?;
    migrate_sessions(&pool, &store)
        .await
        .map_err(StartupError::Sessions)?;
    let cleaner = store.clone();
    tokio::spawn(async move {
        if let Err(e) = cleaner
            .continuously_delete_expired(SESSION_CLEANUP_INTERVAL)
            .await
        {
            tracing::error!(error = %e, "removing expired sessions stopped");
        }
    });
    Ok(store)
}

/// Make the sessions table of `store`, holding the migrations' advisory
/// lock on a connection of `pool` while it does.
async fn migrate_sessions(
    pool: &PgPool,
    store: &tower_sessions_sqlx_store::PostgresStore,
) -> Result<(), String> {
    let mut conn = pool.acquire().await.map_err(|e| e.to_string())?;
    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(MIGRATION_LOCK_KEY)
        .execute(&mut *conn)
        .await
        .map_err(|e| e.to_string())?;
    let migrated = store.migrate().await.map_err(|e| e.to_string());
    let unlocked = sqlx::query("SELECT pg_advisory_unlock($1)")
        .bind(MIGRATION_LOCK_KEY)
        .execute(&mut *conn)
        .await;
    if let Err(e) = unlocked {
        // A connection that may still hold the lock goes back to no pool:
        // closing it ends its session, and the lock with it.
        if let Err(close) = conn.close().await {
            tracing::warn!(error = %close, "closing the connection that held the migration lock");
        }
        return Err(e.to_string());
    }
    migrated
}

/// The stores a configuration opens: the chronicles, and the database the
/// sessions share with them when they live in Postgres.
#[derive(Debug)]
struct Stores {
    chronicles: Arc<dyn ChronicleStore>,
    sessions: Option<PgPool>,
}

/// The store `choice` names, opened; a connection to Postgres may take
/// `timeout`. A server in `stable` mode marks the database, so no reset of
/// test mode can empty it afterwards ([`PostgresStore::mark_stable`]).
///
/// # Errors
///
/// [`StartupError::Store`] when Postgres cannot be reached, migrated or
/// marked.
async fn open_store(
    choice: &StoreChoice,
    timeout: Duration,
    stable: bool,
) -> Result<Stores, StartupError> {
    match choice {
        StoreChoice::Memory => Ok(Stores {
            chronicles: Arc::new(InMemoryStore::new()),
            sessions: None,
        }),
        StoreChoice::Postgres {
            url,
            max_connections,
        } => match connect_postgres(url, timeout, *max_connections, stable).await {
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

/// [`PostgresStore::connect_within`], and in `stable` mode the database
/// marked as one that stable mode uses.
async fn connect_postgres(
    url: &str,
    timeout: Duration,
    size: PoolSize,
    stable: bool,
) -> Result<PostgresStore, StoreError> {
    let store = PostgresStore::connect_within(url, timeout, size).await?;
    if stable {
        store.mark_stable().await?;
    }
    Ok(store)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::path::PathBuf;

    use regelrecht_shared::postgres::test_utils::TestDatabase;

    use super::*;
    use crate::config::{DEFAULT_MANIFEST, DEFAULT_PORT, LoginChoice};

    fn config(mode: Mode) -> Config {
        Config {
            mode,
            surface: Surface::All,
            store: StoreChoice::Memory,
            manifest: PathBuf::from(DEFAULT_MANIFEST),
            case: None,
            frontend: PathBuf::from("/nonexistent/frontend"),
            port: DEFAULT_PORT,
            login: LoginChoice::TestLogin,
            subject_claim: None,
            fsc4b: Fsc4bChoice::Off,
            fsc4b_origins: Default::default(),
            accent: None,
            vlam: None,
            title: None,
            link: Default::default(),
            https: false,
            heavy: Default::default(),
            role: Role::Process(None),
        }
    }

    #[tokio::test]
    async fn stable_mode_refuses_the_test_login_and_the_store_in_memory() {
        let mut c = config(Mode::Stable);
        c.store = StoreChoice::postgres("postgres://nowhere.invalid/regelrecht");
        let e = build_with(&c, Login::TestLogin).await.unwrap_err();
        assert!(matches!(e, StartupError::StableNeedsLogin), "{e}");
        let c = config(Mode::Stable);
        let e = build_with(&c, crate::login::tests::offline_login())
            .await
            .unwrap_err();
        assert!(matches!(e, StartupError::StableNeedsLogin), "{e}");
    }

    #[tokio::test]
    async fn stable_mode_refuses_vlam() {
        let mut c = config(Mode::Stable);
        c.surface = Surface::Backoffice;
        c.store = StoreChoice::postgres("postgres://nowhere.invalid/regelrecht");
        c.vlam = Some(crate::vlam::VlamConfig {
            base_url: "https://vlam.example/v1".into(),
            api_key: "not-a-key".into(),
            model: crate::vlam::DEFAULT_MODEL.into(),
        });
        let e = build_with(&c, crate::login::tests::offline_login())
            .await
            .unwrap_err();
        assert!(matches!(e, StartupError::StableVlam), "{e}");
    }

    #[tokio::test]
    async fn stable_mode_refuses_to_serve_both_sides() {
        let database = TestDatabase::create().await;
        let mut c = config(Mode::Stable);
        c.store = StoreChoice::postgres(database.url().to_string());
        let e = build_with(&c, crate::login::tests::offline_login())
            .await
            .unwrap_err();
        assert!(matches!(e, StartupError::StableNeedsOneSurface), "{e}");
        for surface in [Surface::Citizen, Surface::Backoffice] {
            c.surface = surface;
            let _router = build_with(&c, crate::login::tests::offline_login())
                .await
                .unwrap();
        }
    }

    #[tokio::test]
    async fn the_back_office_refuses_fsc_voor_burgers() {
        let mut c = config(Mode::Test);
        c.surface = Surface::Backoffice;
        c.fsc4b = Fsc4bChoice::Demo {
            public_url: "http://localhost:7199".into(),
        };
        let e = build_with(&c, Login::TestLogin).await.unwrap_err();
        assert!(matches!(e, StartupError::Fsc4bOnBackoffice), "{e}");
    }

    #[tokio::test]
    async fn two_instances_starting_at_once_on_a_new_database_both_start() {
        let database = TestDatabase::create().await;
        let mut c = config(Mode::Test);
        // On the smallest pool: each runs the store's migration and the
        // sessions' migration, each holding a lock on one connection while
        // it migrates on the other.
        c.store = StoreChoice::Postgres {
            url: database.url().to_string(),
            max_connections: crate::store::postgres::PoolSize::try_from(
                crate::store::postgres::PoolSize::MIN,
            )
            .unwrap(),
        };
        let mut b = c.clone();
        c.surface = Surface::Citizen;
        b.surface = Surface::Backoffice;
        let (first, second) = tokio::join!(
            build_with(&c, Login::TestLogin),
            build_with(&b, Login::TestLogin)
        );
        let _citizens = first.unwrap();
        let _backoffice = second.unwrap();
    }

    #[tokio::test]
    async fn an_unreachable_postgres_does_not_fall_back_to_memory() {
        // Port 1 on the loopback: nothing listens.
        let choice = StoreChoice::postgres("postgres://regelhet@127.0.0.1:1/regelrecht");
        let e = open_store(&choice, Duration::from_millis(500), false)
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
    async fn test_mode_starts_on_postgres_with_its_sessions_beside_the_chronicles() {
        let database = TestDatabase::create().await;
        let mut c = config(Mode::Test);
        c.store = StoreChoice::postgres(database.url().to_string());
        let _router = build_with(&c, Login::TestLogin).await.unwrap();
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
    async fn stable_mode_starts_with_keycloak_postgres_and_the_real_clock() {
        let database = TestDatabase::create().await;
        let mut c = config(Mode::Stable);
        c.surface = Surface::Citizen;
        c.store = StoreChoice::postgres(database.url().to_string());
        let _router = build_with(&c, crate::login::tests::offline_login())
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn test_mode_starts_on_the_manifest() {
        let _router = build_with(&config(Mode::Test), Login::TestLogin)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn a_manifest_without_a_case_does_not_start() {
        let mut c = config(Mode::Test);
        c.manifest = PathBuf::from("/nonexistent/bron.yaml");
        let e = build_with(&c, Login::TestLogin).await.unwrap_err();
        assert!(matches!(e, StartupError::Case(_)), "{e}");
    }

    #[tokio::test]
    async fn a_case_the_manifest_does_not_make_does_not_start() {
        let mut c = config(Mode::Test);
        c.case = Some("zorgtoeslag".into());
        let e = build_with(&c, Login::TestLogin).await.unwrap_err();
        assert!(
            matches!(e, StartupError::Case(CaseError::UnknownCase { .. })),
            "{e}"
        );
    }
}
