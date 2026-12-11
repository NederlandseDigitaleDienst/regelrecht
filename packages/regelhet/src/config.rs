//! The configuration of the server, from the environment.
//!
//! The server runs in test mode: a clock the API sets, and the test login
//! ([`crate::login`]), which lets anyone log in as any account.
//!
//! - `REGELHET_MODE`: `test`, or not set. Any other value stops the
//!   server, so a deployment that asks for another mode does not run on a
//!   clock anyone can set.
//! - `REGELHET_SURFACE`: which side the instance serves
//!   ([`crate::surface::Surface`]): `burger`, `backoffice` or `all`, by
//!   default `all`, so one command runs the whole process on a machine.
//! - `REGELHET_STORE`: where the chronicles live, `memory` (the default)
//!   or `postgres`. Any other value stops the server.
//! - `DATABASE_URL`, or else `DATABASE_SERVER_FULL` as ZAD sets it: the
//!   database of the `postgres` store, required with it. An instance for
//!   citizens and one for the back office given the same database share
//!   the chronicles, the test clock and the sessions' table.
//! - `REGELHET_DB_MAX_CONNECTIONS`: how many connections the instance
//!   holds to that database at most, in its one pool; by default 5, at
//!   least 2 ([`PoolSize`]). Read only for the `postgres` store.
//! - `REGELHET_MANIFEST`: the source manifest to run, by default
//!   `packages/regelhet/bron.yaml` of this checkout.
//! - `REGELHET_PORT`: the port, by default 8000.
//! - `REGELHET_BASE_PATH`: the path the server serves itself under
//!   ([`crate::base_path::BasePath`]), by default `/`. Behind the poc portal
//!   it is `/regelhet/`, the prefix the screens are built with.
//! - `REGELHET_FRONTEND`: the directory of the built screens, one
//!   build per surface in a directory of its name (`burger`, `backoffice`,
//!   `all`), by default `frontend-regelhet/dist` of this checkout. The
//!   server serves the build of its own surface beside the API, and the API
//!   alone when that build has no `index.html` or the directory is missing.
//! - `REGELHET_ACCENT_COLOR`: the accent colour of the screens, a theme
//!   of the NLDD design system such as `paars` ([`crate::theme`]). Without
//!   it the screens wear `donkerblauw`; a name that is no theme does not
//!   start.
//! - `REGELHET_CASUS`: the case to run, by the name of its case file, for
//!   a manifest that makes several ([`crate::case`]). Without it the
//!   manifest must make exactly one; a name it does not make does not start.
//! - `REGELHET_HEAVY_LIMIT`: how many heavy evaluations (a preview,
//!   "Waarom", a decision, the outcomes and tables beside a submission) the
//!   instance runs at once, by default 2 ([`crate::service::HeavyWork`]).
//!   Each holds a whole decision in memory, so this and the memory limit of
//!   the container go together.
//! - `REGELHET_HEAVY_WAIT_SECONDS`: how long such a request waits for its
//!   turn before the server answers 503, by default 30.
//! - `REGELHET_TITLE`: the title in the bar of the screens
//!   ([`crate::theme::Title`]), at most 80 characters on one line. Without
//!   it the screens carry the case's own `titel`.
//! - `REGELHET_LOGIN`: `testlogin`, or not set; the test login is the only
//!   one. The OIDC variables (`OIDC_CLIENT_ID` and the others that
//!   `regelrecht_auth` reads) stop the server: a deployment that sets them
//!   expects a login through Keycloak, and would get the test login, open
//!   to anyone, instead.
//! - `REGELHET_SUBJECT_CLAIM`: the claim of an applicant's account that
//!   identifies them. Without it the case decides: the key of its login
//!   (`inloggen.sleutel`, such as `kvk_nummer`), or else `bsn`. The login
//!   keeps it in the session.
//! - `REGELHET_CEL`: the cell of the case this server works for, whose
//!   employees log in to its back office. Without it, the cell the case
//!   names (`cel`); a cell the case does not have does not start.
//! - `REGELHET_KOPPELING_PEERS` and `REGELHET_KOPPELING_SLEUTEL` (or
//!   `…_SLEUTEL_FILE`): the cells of the case that run on a server of their
//!   own, and this server's key ([`crate::link::settings`]). Without peers
//!   every cell of the case runs here.
//! - `REGELHET_KLOK_VAN`: a linked cell whose server's test clock this one
//!   follows ([`crate::link::clock`]), so one admin sets the day for both.
//! - `REGELHET_INSTANTIES`: a file of instances that one process runs,
//!   each under its own path, linked over the loopback
//!   ([`crate::instances`]); read in `main`, beside this configuration.

use std::path::PathBuf;

use crate::base_path::{BadBasePath, BasePath};
use crate::link::settings::{LinkSettings, LinkSettingsError};
use crate::service::HeavyWork;
use crate::store::postgres::PoolSize;
use crate::surface::Surface;
use crate::theme::{AccentColor, Title};

/// The variables of a login through Keycloak, as `regelrecht_auth` reads
/// them: one of them set asks for a login this build does not have.
const OIDC_VARIABLES: [&str; 6] = [
    "OIDC_CLIENT_ID",
    "OIDC_CLIENT_SECRET",
    "OIDC_DISCOVERY_URL",
    "KEYCLOAK_BASE_URL",
    "KEYCLOAK_REALM",
    "OIDC_REQUIRED_ROLE",
];

/// Where the chronicles live.
#[derive(Clone, PartialEq, Eq)]
pub enum StoreChoice {
    /// In memory, empty at every start.
    Memory,
    /// In PostgreSQL at `url`, in the schema of the store, with at most
    /// `max_connections` connections.
    Postgres {
        url: String,
        max_connections: PoolSize,
    },
}

impl StoreChoice {
    /// The postgres store at `url` with the default pool.
    pub fn postgres(url: impl Into<String>) -> Self {
        Self::Postgres {
            url: url.into(),
            max_connections: PoolSize::default(),
        }
    }

    /// How many connections the store holds at most; none in memory.
    pub fn max_connections(&self) -> Option<u32> {
        match self {
            Self::Memory => None,
            Self::Postgres {
                max_connections, ..
            } => Some(max_connections.get()),
        }
    }

    /// Its name, as `REGELHET_STORE` takes it.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Memory => "memory",
            Self::Postgres { .. } => "postgres",
        }
    }
}

impl std::fmt::Debug for StoreChoice {
    // The URL holds the database password.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Memory => f.write_str("Memory"),
            Self::Postgres {
                max_connections, ..
            } => write!(
                f,
                "Postgres {{ url: <redacted>, max_connections: {} }}",
                max_connections.get()
            ),
        }
    }
}

/// The claim that identifies a citizen when `REGELHET_SUBJECT_CLAIM` is
/// not set.
pub const DEFAULT_SUBJECT_CLAIM: &str = "bsn";

/// The port the server listens on when `REGELHET_PORT` is not set.
pub const DEFAULT_PORT: u16 = 8000;

/// The manifest when `REGELHET_MANIFEST` is not set: the one in this
/// crate, for a run from the checkout.
pub const DEFAULT_MANIFEST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/bron.yaml");

/// The built frontend when `REGELHET_FRONTEND` is not set: the one of this
/// checkout, after `npm run build -w frontend-regelhet`.
pub const DEFAULT_FRONTEND: &str =
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../frontend-regelhet/dist");

#[derive(Debug, Clone)]
pub struct Config {
    /// The side of the process this instance serves.
    pub surface: Surface,
    /// Where the chronicles live.
    pub store: StoreChoice,
    pub manifest: PathBuf,
    /// The case of the manifest to run, by its id; none runs its only case.
    pub case: Option<String>,
    /// The directory of the built screens, one build per surface in a
    /// directory of its name; the server serves its own surface's.
    pub frontend: PathBuf,
    pub port: u16,
    /// The path the server serves itself under.
    pub base_path: BasePath,
    /// The claim of an applicant's account that identifies them, when
    /// `REGELHET_SUBJECT_CLAIM` names one; without, the case decides
    /// ([`Config::subject_claim_for`]).
    pub subject_claim: Option<String>,
    /// The accent colour of the screens; none leaves them `donkerblauw`.
    pub accent: Option<AccentColor>,
    /// The title in the bar of the screens; none carries the case's own.
    pub title: Option<Title>,
    /// How many heavy evaluations run at once, and how long one waits.
    pub heavy: HeavyWork,
    /// The cell this server works for, when `REGELHET_CEL` names one;
    /// without, the case's own cell.
    pub own_cell: Option<String>,
    /// The cells that run on servers of their own, and this server's key.
    pub link: LinkSettings,
    /// The linked cell whose server's clock this one follows, when
    /// `REGELHET_KLOK_VAN` names one.
    pub clock_of: Option<String>,
}

/// Why the environment gives no configuration.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConfigError {
    #[error(
        "REGELHET_MODE is `{0}`: this build runs in test mode only; set it to `test` or leave it out"
    )]
    NotTestMode(String),
    #[error("REGELHET_SURFACE is `{0}`: it is `burger`, `backoffice` or `all`")]
    UnknownSurface(String),
    #[error(
        "REGELHET_LOGIN is `{0}`: this build has the test login only; set it to `testlogin` or leave it out"
    )]
    UnknownLogin(String),
    #[error(
        "{0} is set, but this build has no login through Keycloak: it offers the test login, \
         which lets anyone log in as any account; unset the OIDC variables"
    )]
    OidcConfigured(&'static str),
    #[error("REGELHET_ACCENT_COLOR: {0}")]
    UnknownAccentColor(#[from] crate::theme::UnknownAccentColor),
    #[error("REGELHET_TITLE is no title: {0}")]
    BadTitle(#[from] crate::theme::BadTitle),
    #[error("REGELHET_BASE_PATH: {0}")]
    BadBasePath(#[from] BadBasePath),
    #[error("REGELHET_PORT is `{0}`, which is no port")]
    BadPort(String),
    #[error("REGELHET_HEAVY_LIMIT is `{0}`: it is a whole number of at least 1")]
    BadHeavyLimit(String),
    #[error("REGELHET_HEAVY_WAIT_SECONDS is `{0}`: it is a whole number of seconds")]
    BadHeavyWait(String),
    #[error("REGELHET_STORE is `{0}`: it is `memory` or `postgres`")]
    UnknownStore(String),
    #[error("the postgres store needs DATABASE_URL or DATABASE_SERVER_FULL, and neither is set")]
    NoDatabase,
    #[error("REGELHET_DB_MAX_CONNECTIONS: {0}")]
    BadPoolSize(String),
    #[error("{0}")]
    Link(#[from] LinkSettingsError),
}

/// The turns for heavy evaluations, from `REGELHET_HEAVY_LIMIT` and
/// `REGELHET_HEAVY_WAIT_SECONDS`, each part [`HeavyWork::default`] when not
/// set.
fn heavy_work(set: &impl Fn(&str) -> Option<String>) -> Result<HeavyWork, ConfigError> {
    let mut work = HeavyWork::default();
    if let Some(limit) = set("REGELHET_HEAVY_LIMIT") {
        work.limit = limit
            .trim()
            .parse()
            .map_err(|_| ConfigError::BadHeavyLimit(limit))?;
    }
    if let Some(wait) = set("REGELHET_HEAVY_WAIT_SECONDS") {
        let seconds: u64 = wait
            .trim()
            .parse()
            .map_err(|_| ConfigError::BadHeavyWait(wait))?;
        work.wait = std::time::Duration::from_secs(seconds);
    }
    Ok(work)
}

impl Config {
    /// The configuration in the environment `env`, a lookup by name such as
    /// `|k| std::env::var(k).ok()`. An empty variable counts as not set.
    ///
    /// # Errors
    ///
    /// When the mode is not test mode, the base path is no path, the login
    /// is not the test login or an OIDC variable is set, the port is no
    /// number, the store is unknown, the postgres store has no database or
    /// a pool too small to migrate, or the accent colour is no theme of the
    /// design system.
    pub fn from_env(env: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let set = |k: &str| env(k).filter(|v| !v.trim().is_empty());
        if let Some(mode) = set("REGELHET_MODE").filter(|m| m.trim() != "test") {
            return Err(ConfigError::NotTestMode(mode.trim().to_string()));
        }
        if let Some(login) = set("REGELHET_LOGIN").filter(|l| l.trim() != "testlogin") {
            return Err(ConfigError::UnknownLogin(login.trim().to_string()));
        }
        if let Some(name) = OIDC_VARIABLES.into_iter().find(|n| set(n).is_some()) {
            return Err(ConfigError::OidcConfigured(name));
        }
        let surface = match set("REGELHET_SURFACE") {
            Some(name) => name.parse().map_err(ConfigError::UnknownSurface)?,
            None => Surface::All,
        };
        let store = store_choice(
            set("REGELHET_STORE").as_deref(),
            || regelrecht_shared::postgres::database_url(&env),
            set("REGELHET_DB_MAX_CONNECTIONS").as_deref(),
        )?;
        let manifest =
            set("REGELHET_MANIFEST").map_or_else(|| PathBuf::from(DEFAULT_MANIFEST), PathBuf::from);
        let case = set("REGELHET_CASUS").map(|c| c.trim().to_string());
        let frontend =
            set("REGELHET_FRONTEND").map_or_else(|| PathBuf::from(DEFAULT_FRONTEND), PathBuf::from);
        let port = match set("REGELHET_PORT") {
            Some(p) => p.trim().parse().map_err(|_| ConfigError::BadPort(p))?,
            None => DEFAULT_PORT,
        };
        let base_path = set("REGELHET_BASE_PATH")
            .map(|b| b.parse())
            .transpose()?
            .unwrap_or_default();
        let subject_claim = set("REGELHET_SUBJECT_CLAIM").map(|c| c.trim().to_string());
        let accent = set("REGELHET_ACCENT_COLOR")
            .map(|c| c.parse())
            .transpose()?;
        let title = set("REGELHET_TITLE").map(|t| t.parse()).transpose()?;
        let heavy = heavy_work(&set)?;
        let own_cell = set("REGELHET_CEL").map(|c| c.trim().to_string());
        let link = LinkSettings::from_env(&set)?;
        let clock_of = set("REGELHET_KLOK_VAN").map(|c| c.trim().to_string());
        Ok(Self {
            clock_of,
            own_cell,
            link,
            heavy,
            surface,
            store,
            manifest,
            case,
            frontend,
            port,
            base_path,
            subject_claim,
            accent,
            title,
        })
    }

    /// The claim that identifies an applicant of the case `login_key`
    /// names (`inloggen.sleutel`): `REGELHET_SUBJECT_CLAIM` when set, else
    /// that key, else [`DEFAULT_SUBJECT_CLAIM`].
    pub fn subject_claim_for(&self, login_key: Option<&str>) -> String {
        self.subject_claim
            .as_deref()
            .or(login_key)
            .unwrap_or(DEFAULT_SUBJECT_CLAIM)
            .to_owned()
    }
}

/// The store `REGELHET_STORE` names, or the store in memory when it names
/// none; `database_url` and the pool size `max_connections` count only for
/// the postgres store.
fn store_choice(
    named: Option<&str>,
    database_url: impl FnOnce() -> Option<String>,
    max_connections: Option<&str>,
) -> Result<StoreChoice, ConfigError> {
    match named.map(str::trim) {
        None | Some("memory") => return Ok(StoreChoice::Memory),
        Some("postgres") => {}
        Some(other) => return Err(ConfigError::UnknownStore(other.to_string())),
    }
    let url = database_url().ok_or(ConfigError::NoDatabase)?;
    let max_connections = max_connections
        .map(str::parse)
        .transpose()
        .map_err(ConfigError::BadPoolSize)?
        .unwrap_or_default();
    Ok(StoreChoice::Postgres {
        url,
        max_connections,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    type Pairs = &'static [(&'static str, &'static str)];

    /// The environment of `pairs`, the later ones over the earlier.
    fn env(pairs: &[Pairs]) -> impl Fn(&str) -> Option<String> + use<> {
        let pairs: Vec<(&str, &str)> = pairs.iter().flat_map(|p| p.iter().copied()).collect();
        move |k| {
            pairs
                .iter()
                .rev()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| v.to_string())
        }
    }

    fn error(pairs: &[Pairs]) -> ConfigError {
        Config::from_env(env(pairs)).unwrap_err()
    }

    #[test]
    fn without_a_cell_or_peers_the_server_runs_the_case_s_own_cell_alone() {
        let c = Config::from_env(env(&[])).unwrap();
        assert_eq!(c.own_cell, None);
        assert_eq!(c.link, LinkSettings::default());
        let c = Config::from_env(env(&[&[
            ("REGELHET_CEL", " keuringsdienst "),
            (
                "REGELHET_KOPPELING_PEERS",
                r#"[{"cel": "gemeente", "url": "http://127.0.0.1:7101"}]"#,
            ),
        ]]))
        .unwrap();
        assert_eq!(c.own_cell.as_deref(), Some("keuringsdienst"));
        assert_eq!(c.link.peers[0].cell, "gemeente");
        assert_eq!(c.clock_of, None);
        let c = Config::from_env(env(&[&[("REGELHET_KLOK_VAN", " gemeente ")]])).unwrap();
        assert_eq!(c.clock_of.as_deref(), Some("gemeente"));
        assert!(matches!(
            error(&[&[("REGELHET_KOPPELING_PEERS", "geen lijst")]]),
            ConfigError::Link(_)
        ));
    }

    #[test]
    fn the_defaults_run_both_sides() {
        let c = Config::from_env(env(&[])).unwrap();
        assert_eq!(c.surface, Surface::All);
        assert_eq!(c.manifest, PathBuf::from(DEFAULT_MANIFEST));
        assert_eq!(c.port, DEFAULT_PORT);
        assert_eq!(c.case, None);
        let c = Config::from_env(env(&[&[
            ("REGELHET_MODE", "test"),
            ("REGELHET_LOGIN", "testlogin"),
        ]]))
        .unwrap();
        assert_eq!(c.surface, Surface::All);
    }

    #[test]
    fn another_mode_or_login_does_not_start() {
        assert_eq!(
            error(&[&[("REGELHET_MODE", "productie")]]),
            ConfigError::NotTestMode("productie".into())
        );
        assert_eq!(
            error(&[&[("REGELHET_LOGIN", "oidc")]]),
            ConfigError::UnknownLogin("oidc".into())
        );
    }

    #[test]
    fn an_oidc_variable_does_not_start_the_test_login() {
        for name in OIDC_VARIABLES {
            let base = env(&[]);
            let with = |k: &str| if k == name { Some("x".into()) } else { base(k) };
            assert_eq!(
                Config::from_env(with).unwrap_err(),
                ConfigError::OidcConfigured(name)
            );
        }
    }

    #[test]
    fn the_surface_is_one_of_three() {
        let c = Config::from_env(env(&[&[("REGELHET_SURFACE", "backoffice")]])).unwrap();
        assert_eq!(c.surface, Surface::Backoffice);
        assert_eq!(
            error(&[&[("REGELHET_SURFACE", "beide")]]),
            ConfigError::UnknownSurface("beide".into())
        );
    }

    #[test]
    fn the_manifest_and_port_come_from_the_environment() {
        let c = Config::from_env(env(&[&[
            ("REGELHET_MANIFEST", "/app/bron.yaml"),
            ("REGELHET_PORT", "7180"),
        ]]))
        .unwrap();
        assert_eq!(c.manifest, PathBuf::from("/app/bron.yaml"));
        assert_eq!(c.port, 7180);
        assert_eq!(
            error(&[&[("REGELHET_PORT", "x")]]),
            ConfigError::BadPort("x".into())
        );
    }

    #[test]
    fn the_base_path_is_the_root_or_a_prefix() {
        assert_eq!(
            Config::from_env(env(&[])).unwrap().base_path,
            BasePath::default()
        );
        let c = Config::from_env(env(&[&[("REGELHET_BASE_PATH", "/regelhet/")]])).unwrap();
        assert_eq!(c.base_path.prefix(), "/regelhet");
        assert!(matches!(
            error(&[&[("REGELHET_BASE_PATH", "/a b/")]]),
            ConfigError::BadBasePath(_)
        ));
    }

    #[test]
    fn the_turns_for_heavy_work_come_from_the_environment() {
        assert_eq!(
            Config::from_env(env(&[])).unwrap().heavy,
            HeavyWork::default()
        );
        let c = Config::from_env(env(&[&[
            ("REGELHET_HEAVY_LIMIT", "1"),
            ("REGELHET_HEAVY_WAIT_SECONDS", "5"),
        ]]))
        .unwrap();
        assert_eq!(c.heavy.limit.get(), 1);
        assert_eq!(c.heavy.wait, std::time::Duration::from_secs(5));
        assert_eq!(
            error(&[&[("REGELHET_HEAVY_LIMIT", "0")]]),
            ConfigError::BadHeavyLimit("0".into())
        );
        assert_eq!(
            error(&[&[("REGELHET_HEAVY_WAIT_SECONDS", "lang")]]),
            ConfigError::BadHeavyWait("lang".into())
        );
    }

    #[test]
    fn the_accent_colour_is_a_theme_of_the_design_system_or_nothing() {
        assert_eq!(Config::from_env(env(&[])).unwrap().accent, None);
        let c = Config::from_env(env(&[&[("REGELHET_ACCENT_COLOR", "paars")]])).unwrap();
        assert_eq!(c.accent.map(AccentColor::name), Some("paars"));
        assert!(matches!(
            error(&[&[("REGELHET_ACCENT_COLOR", "#7d3f98")]]),
            ConfigError::UnknownAccentColor(_)
        ));
    }

    #[test]
    fn the_case_is_chosen_by_its_id_or_not_at_all() {
        let c = Config::from_env(env(&[&[("REGELHET_CASUS", " voorbeeld ")]])).unwrap();
        assert_eq!(c.case.as_deref(), Some("voorbeeld"));
    }

    #[test]
    fn the_title_is_one_short_line_or_the_case_s_own() {
        assert_eq!(Config::from_env(env(&[])).unwrap().title, None);
        let c = Config::from_env(env(&[&[("REGELHET_TITLE", " Voorbeeldkaart ")]])).unwrap();
        assert_eq!(c.title.as_ref().map(Title::as_str), Some("Voorbeeldkaart"));
        assert!(matches!(
            error(&[&[("REGELHET_TITLE", "een\ntwee")]]),
            ConfigError::BadTitle(crate::theme::BadTitle::Control)
        ));
    }

    #[test]
    fn the_store_is_memory_or_postgres_with_a_database() {
        assert_eq!(
            Config::from_env(env(&[])).unwrap().store,
            StoreChoice::Memory
        );
        let c = Config::from_env(env(&[&[("REGELHET_STORE", "memory")]])).unwrap();
        assert_eq!(c.store, StoreChoice::Memory);
        let c = Config::from_env(env(&[&[
            ("REGELHET_STORE", "postgres"),
            ("DATABASE_SERVER_FULL", "postgres://zad/regelrecht"),
        ]]))
        .unwrap();
        assert_eq!(c.store, StoreChoice::postgres("postgres://zad/regelrecht"));
        // DATABASE_URL comes first, for a local run.
        let c = Config::from_env(env(&[&[
            ("REGELHET_STORE", "postgres"),
            ("DATABASE_URL", "postgres://localhost/regelhet"),
            ("DATABASE_SERVER_FULL", "postgres://zad/regelrecht"),
        ]]))
        .unwrap();
        assert_eq!(
            c.store,
            StoreChoice::postgres("postgres://localhost/regelhet")
        );
        assert_eq!(
            error(&[&[("REGELHET_STORE", "file")]]),
            ConfigError::UnknownStore("file".into())
        );
        assert_eq!(
            error(&[&[("REGELHET_STORE", "postgres")]]),
            ConfigError::NoDatabase
        );
    }

    #[test]
    fn the_database_url_stays_out_of_the_debug_output() {
        let choice = StoreChoice::postgres("postgres://user:geheim@db/regelhet");
        let shown = format!("{choice:?}");
        assert!(!shown.contains("geheim"), "{shown}");
    }

    #[test]
    fn the_pool_size_comes_from_the_environment_with_a_low_default() {
        let postgres: Pairs = &[
            ("REGELHET_STORE", "postgres"),
            ("DATABASE_URL", "postgres://db/regelrecht"),
        ];
        let c = Config::from_env(env(&[postgres])).unwrap();
        assert_eq!(c.store.max_connections(), Some(PoolSize::default().get()));
        let c =
            Config::from_env(env(&[postgres, &[("REGELHET_DB_MAX_CONNECTIONS", "8")]])).unwrap();
        assert_eq!(c.store.max_connections(), Some(8));
        assert!(matches!(
            error(&[postgres, &[("REGELHET_DB_MAX_CONNECTIONS", "1")]]),
            ConfigError::BadPoolSize(_)
        ));
        // Without the postgres store the variable is not read.
        let c = Config::from_env(env(&[&[("REGELHET_DB_MAX_CONNECTIONS", "1")]])).unwrap();
        assert_eq!(c.store.max_connections(), None);
    }

    #[test]
    fn the_subject_claim_is_the_setting_the_case_s_key_or_bsn() {
        let c = Config::from_env(env(&[])).unwrap();
        assert_eq!(c.subject_claim_for(None), DEFAULT_SUBJECT_CLAIM);
        assert_eq!(c.subject_claim_for(Some("kvk_nummer")), "kvk_nummer");
        let c = Config::from_env(env(&[&[("REGELHET_SUBJECT_CLAIM", "kvk_nummer")]])).unwrap();
        assert_eq!(c.subject_claim_for(Some("bsn")), "kvk_nummer");
    }
}
