//! Several instances of the server in one process, each under a path of
//! its own, from a list in a file that `REGELHET_INSTANTIES` names. This is
//! the host of the PoC, not part of the server: a real deployment runs one
//! server per cell, configured from its environment.
//!
//! An instance is what one server is on its own: a case, the cell it works
//! for, its own store and its own key. Instances that run the same case are
//! linked ([`regelrecht_regelhet::link`]): each leaves the cells of the
//! others to them, and asks them over HTTP on the loopback, at the port the process listens on,
//! signed as between two servers. Nothing between them is short-circuited in
//! the process, so what one instance asks another is what would cross
//! between two servers. Each instance makes its key at the start and gives
//! its public half to the others, so no key has to be configured; a restart
//! makes new keys for all of them at once.
//!
//! All instances share what the environment sets for the process (the
//! port, the surface, the store, the built screens), and each takes the
//! rest from its entry. A process with instances in memory starts each of
//! them empty, and together: after a restart no instance remembers what
//! another has forgotten.
//!
//! The file:
//!
//! ```yaml
//! instanties:
//!   - pad: /regelhet/gemeente/
//!   - pad: /regelhet/ggd/
//!     cel: ggd_wilgendaal
//!     klok_van: gemeente_wilgendaal
//! ```
//!
//! Per entry: `pad`, the path it serves itself under, required; `manifest`,
//! relative to the file; `casus`; `cel`, by default the case's own;
//! `klok_van`, a cell of another instance whose test clock it follows; and
//! `titel`. Without `manifest` or `casus` the entry takes
//! `REGELHET_MANIFEST` and `REGELHET_CASUS`.

use std::path::{Path, PathBuf};

use axum::Router;
use axum::response::Redirect;
use axum::routing::get;
use regelrecht_regelhet::app::{self, StartupError};
use regelrecht_regelhet::base_path::{BadBasePath, BasePath};
use regelrecht_regelhet::config::{Config, StoreChoice};
use regelrecht_regelhet::link::jose::{JoseError, SigningKey};
use regelrecht_regelhet::link::settings::{KeySource, LinkSettings, PeerSetting};
use regelrecht_regelhet::theme::{BadTitle, Title};
use serde::Deserialize;

/// The variable that names the file of instances.
pub const VARIABLE: &str = "REGELHET_INSTANTIES";

/// The variables that configure one server, which each instance sets for
/// itself; set beside [`VARIABLE`] they would say nothing clear.
const PER_INSTANCE: [&str; 6] = [
    "REGELHET_BASE_PATH",
    "REGELHET_CEL",
    "REGELHET_KLOK_VAN",
    "REGELHET_KOPPELING_PEERS",
    "REGELHET_KOPPELING_SLEUTEL",
    "REGELHET_KOPPELING_SLEUTEL_FILE",
];

/// Why the instances do not start.
#[derive(Debug, thiserror::Error)]
pub enum InstancesError {
    #[error("{VARIABLE} is not set; it names the file of instances")]
    Unset,
    #[error("{VARIABLE} is set, and so is {0}, which each instance sets for itself")]
    PerInstance(&'static str),
    #[error("{VARIABLE}: cannot read `{path}`: {reason}")]
    Read { path: String, reason: String },
    #[error("{VARIABLE}: `{path}` is no list of instances: {reason}")]
    Parse { path: String, reason: String },
    #[error("{VARIABLE}: the file lists no instance")]
    Empty,
    #[error("{VARIABLE}: {0}")]
    BasePath(#[from] BadBasePath),
    #[error(
        "{VARIABLE}: the path `{0}` is not one for an instance: the root and `/health` belong to the process"
    )]
    ReservedPath(String),
    #[error(
        "{VARIABLE}: the paths `{0}/` and `{1}/` overlap; each instance needs a path of its own"
    )]
    Overlap(String, String),
    #[error(
        "{VARIABLE}: several instances keep their chronicles in memory only; \
         in PostgreSQL they would share one schema"
    )]
    SharedDatabase,
    #[error("{VARIABLE}: two instances run the cell `{cell}` of the case `{case}`")]
    SameCell { cell: String, case: String },
    #[error("{VARIABLE}: the title of the instance at `{path}/`: {source}")]
    Title { path: String, source: BadTitle },
    #[error("the key of an instance: {0}")]
    Key(#[from] JoseError),
    #[error("the instance at `{path}/`: {source}")]
    Startup {
        path: String,
        source: Box<StartupError>,
    },
}

/// The file of instances.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    instanties: Vec<Entry>,
}

/// One instance, as the file lists it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    pad: String,
    #[serde(default)]
    manifest: Option<PathBuf>,
    #[serde(default)]
    casus: Option<String>,
    #[serde(default)]
    cel: Option<String>,
    #[serde(default)]
    klok_van: Option<String>,
    #[serde(default)]
    titel: Option<String>,
}

/// The instances of one process, each with the configuration it runs on.
#[derive(Debug)]
pub struct Instances {
    configs: Vec<Config>,
}

/// An entry with what it starts from: its path, its configuration before
/// the link, its case, and the cell it runs.
struct Planned {
    config: Config,
    corpus: regelrecht_poc_chronolexografie::kern::Corpus,
    cell: String,
    /// The case it runs, by manifest and id: instances with the same one
    /// are linked.
    case: (PathBuf, String),
    key: SigningKey,
}

impl Instances {
    /// The instances that the environment `env` names, on top of the
    /// configuration `base` of the process.
    ///
    /// # Errors
    ///
    /// When [`VARIABLE`] is not set, a variable of one server is set beside
    /// it, or the file cannot be read or holds no valid list
    /// ([`Instances::from_yaml`]).
    pub fn from_env(
        env: impl Fn(&str) -> Option<String>,
        base: &Config,
    ) -> Result<Self, InstancesError> {
        let set = |k: &str| env(k).filter(|v| !v.trim().is_empty());
        let Some(path) = set(VARIABLE) else {
            return Err(InstancesError::Unset);
        };
        if let Some(name) = PER_INSTANCE.into_iter().find(|n| set(n).is_some()) {
            return Err(InstancesError::PerInstance(name));
        }
        let path = PathBuf::from(path.trim());
        let text = std::fs::read_to_string(&path).map_err(|e| InstancesError::Read {
            path: path.display().to_string(),
            reason: e.to_string(),
        })?;
        let dir = path.parent().unwrap_or(Path::new("."));
        Self::from_yaml(&text, dir, base).map_err(|e| match e {
            InstancesError::Parse { reason, .. } => InstancesError::Parse {
                path: path.display().to_string(),
                reason,
            },
            other => other,
        })
    }

    /// The instances the YAML `text` lists, with a relative `manifest`
    /// taken from `dir`, on top of `base`.
    ///
    /// # Errors
    ///
    /// When the text is no list of instances, the list is empty, a path is
    /// no base path or is the root or `/health`, two paths overlap, a title
    /// is no title, or several instances would share a database.
    pub fn from_yaml(text: &str, dir: &Path, base: &Config) -> Result<Self, InstancesError> {
        let file: File = serde_yaml_ng::from_str(text).map_err(|e| InstancesError::Parse {
            path: String::new(),
            reason: e.to_string(),
        })?;
        if file.instanties.is_empty() {
            return Err(InstancesError::Empty);
        }
        if file.instanties.len() > 1 && !matches!(base.store, StoreChoice::Memory) {
            return Err(InstancesError::SharedDatabase);
        }
        let mut configs: Vec<Config> = Vec::with_capacity(file.instanties.len());
        for entry in file.instanties {
            let base_path: BasePath = entry.pad.parse()?;
            if matches!(base_path.prefix(), "" | "/health") {
                return Err(InstancesError::ReservedPath(entry.pad));
            }
            if let Some(other) = configs.iter().find(|c| overlaps(&c.base_path, &base_path)) {
                return Err(InstancesError::Overlap(
                    other.base_path.prefix().to_string(),
                    base_path.prefix().to_string(),
                ));
            }
            let title = entry
                .titel
                .map(|t| t.parse::<Title>())
                .transpose()
                .map_err(|source| InstancesError::Title {
                    path: base_path.prefix().to_string(),
                    source,
                })?;
            let mut config = base.clone();
            config.base_path = base_path;
            if let Some(manifest) = entry.manifest {
                config.manifest = dir.join(manifest);
            }
            if let Some(case) = entry.casus {
                config.case = Some(case.trim().to_string());
            }
            config.own_cell = entry.cel.map(|c| c.trim().to_string());
            config.clock_of = entry.klok_van.map(|c| c.trim().to_string());
            if title.is_some() {
                config.title = title;
            }
            config.link = LinkSettings::default();
            configs.push(config);
        }
        Ok(Self { configs })
    }

    /// The configuration of each instance, in the order of the file,
    /// before the link: [`Instances::build`] adds the peers and keys.
    pub fn configs(&self) -> &[Config] {
        &self.configs
    }

    /// All instances in one router, each under its path, linked with the
    /// instances of its case at `http://127.0.0.1:<port><path>`, and the
    /// security headers around everything.
    ///
    /// # Errors
    ///
    /// When a case does not load, two instances of one case run the same
    /// cell, a key cannot be made, or an instance does not start.
    pub async fn build(self) -> Result<Router, InstancesError> {
        let planned = self.plan()?;
        let links = links_of(&planned)?;
        let mut apps = Vec::with_capacity(planned.len());
        for (plan, link) in planned.into_iter().zip(links) {
            let mut config = plan.config;
            config.own_cell = Some(plan.cell);
            config.link = link;
            let path = config.base_path.prefix().to_string();
            tracing::info!(%path, cell = ?config.own_cell, "starting an instance");
            let app = app::build_unmounted(&config, plan.corpus)
                .await
                .map_err(|source| InstancesError::Startup {
                    path,
                    source: Box::new(source),
                })?;
            apps.push((config.base_path, app));
        }
        Ok(app::with_security_headers(mount_all(apps)))
    }

    /// Each instance with its case loaded, its cell and a fresh key.
    fn plan(self) -> Result<Vec<Planned>, InstancesError> {
        let mut planned: Vec<Planned> = Vec::with_capacity(self.configs.len());
        for config in self.configs {
            let corpus =
                app::load_case(&config.manifest, config.case.as_deref()).map_err(|source| {
                    InstancesError::Startup {
                        path: config.base_path.prefix().to_string(),
                        source: Box::new(source),
                    }
                })?;
            let cell = config
                .own_cell
                .clone()
                .unwrap_or_else(|| corpus.casus.cel.clone());
            // The same manifest by another spelling of its path is the
            // same case.
            let manifest =
                std::fs::canonicalize(&config.manifest).unwrap_or_else(|_| config.manifest.clone());
            let case = (manifest, corpus.casus.id.clone());
            if planned.iter().any(|p| p.case == case && p.cell == cell) {
                return Err(InstancesError::SameCell { cell, case: case.1 });
            }
            planned.push(Planned {
                config,
                corpus,
                cell,
                case,
                key: SigningKey::generate()?,
            });
        }
        Ok(planned)
    }
}

/// The link of each planned instance: its own key, and as peers the other
/// instances of its case, on the loopback with their public keys pinned,
/// their screens at their path. An instance without others of its case
/// has no peers, so no link.
fn links_of(planned: &[Planned]) -> Result<Vec<LinkSettings>, InstancesError> {
    planned
        .iter()
        .map(|plan| {
            let peers: Vec<PeerSetting> = planned
                .iter()
                .filter(|other| other.case == plan.case && other.cell != plan.cell)
                .map(|other| peer_setting(other, plan.config.port))
                .collect::<Result<_, _>>()?;
            let key = if peers.is_empty() {
                None
            } else {
                Some(KeySource::Pem(plan.key.to_pkcs8_pem()?))
            };
            Ok(LinkSettings { peers, key })
        })
        .collect()
}

/// `other` as a peer of an instance in the process that listens on `port`.
fn peer_setting(other: &Planned, port: u16) -> Result<PeerSetting, InstancesError> {
    let path = other.config.base_path.prefix();
    // A JWK is a map of strings, which always serializes; the error is
    // mapped only so that no panic is left on the path.
    let jwk = serde_json::to_string(other.key.public_jwk())
        .map_err(|_| InstancesError::Key(JoseError::Crypto))?;
    Ok(PeerSetting {
        cell: other.cell.clone(),
        url: format!("http://127.0.0.1:{port}{path}"),
        grant_hash: None,
        key: Some(jwk),
        screens: Some(format!("{path}/")),
    })
}

/// `apps`, each under its own path, in one router. Each path is mounted as
/// [`BasePath::mount`] mounts one server, but with a temporary redirect from
/// the path with its closing slash, since a path may move to another
/// instance; `/health` answers once, outside them all. The paths above the first, such as `/regelhet` above
/// `/regelhet/gemeente`, lead to it, so an address that names no instance
/// opens the first. The paths must not overlap ([`overlaps`]), and none may
/// be the root or `/health`: axum refuses a second route there
/// ([`Instances::from_yaml`] checks both).
fn mount_all(apps: Vec<(BasePath, Router)>) -> Router {
    let mut router = Router::new().route("/health", get(|| async { "ok" }));
    if let Some((first, _)) = apps.first() {
        let first = first.prefix().to_string();
        let segments: Vec<&str> = segments(&first).collect();
        for n in 1..segments.len() {
            let above = format!("/{}", segments[..n].join("/"));
            let to = first.clone();
            let redirect = move || async move { Redirect::temporary(&to) };
            router = router
                .route(&above, get(redirect.clone()))
                .route(&format!("{above}/"), get(redirect));
        }
        router = router.route("/", get(move || async move { Redirect::temporary(&first) }));
    }
    for (base, app) in apps {
        let path = base.prefix().to_string();
        let to = path.clone();
        router = router
            .route(
                &format!("{path}/"),
                get(move || async move { Redirect::temporary(&to) }),
            )
            .nest(&path, app);
    }
    router
}

/// Whether the paths `a` and `b` share an address: the one is the other, or
/// lies above it, segment by segment. `/regelhet` lies above
/// `/regelhet/ggd`, not above `/regelhet-ggd`. The root lies above every
/// path.
fn overlaps(a: &BasePath, b: &BasePath) -> bool {
    let (mut a, mut b) = (segments(a.prefix()), segments(b.prefix()));
    loop {
        match (a.next(), b.next()) {
            (Some(x), Some(y)) if x == y => {}
            (Some(_), Some(_)) => return false,
            _ => return true,
        }
    }
}

/// The segments of `path`, none for the root.
fn segments(path: &str) -> impl Iterator<Item = &str> {
    path.split('/').filter(|s| !s.is_empty())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use tower::ServiceExt;

    use super::*;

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

    fn base() -> Config {
        Config::from_env(|_| None).unwrap()
    }

    fn error(text: &str) -> InstancesError {
        Instances::from_yaml(text, Path::new("/"), &base()).unwrap_err()
    }

    #[test]
    fn each_entry_sets_its_own_path_cell_and_clock() {
        let text = "instanties:\n  - pad: /regelhet/gemeente/\n  - pad: /regelhet/ggd/\n    cel: ggd\n    klok_van: gemeente\n    manifest: ander/bron.yaml\n    titel: GGD\n";
        let instances = Instances::from_yaml(text, Path::new("/conf"), &base()).unwrap();
        let configs = instances.configs();
        assert_eq!(configs.len(), 2);
        let (gemeente, ggd) = (&configs[0], &configs[1]);
        assert_eq!(gemeente.base_path.prefix(), "/regelhet/gemeente");
        assert_eq!(gemeente.own_cell, None);
        assert_eq!(gemeente.manifest, base().manifest);
        assert_eq!(ggd.base_path.prefix(), "/regelhet/ggd");
        assert_eq!(ggd.own_cell.as_deref(), Some("ggd"));
        assert_eq!(ggd.clock_of.as_deref(), Some("gemeente"));
        assert_eq!(ggd.manifest, PathBuf::from("/conf/ander/bron.yaml"));
        assert_eq!(ggd.title.as_ref().map(Title::as_str), Some("GGD"));
    }

    #[test]
    fn paths_that_overlap_or_belong_to_the_process_are_refused() {
        assert!(matches!(
            error("instanties:\n  - pad: /regelhet/\n  - pad: /regelhet/ggd/\n"),
            InstancesError::Overlap(a, b) if a == "/regelhet" && b == "/regelhet/ggd"
        ));
        for pad in ["/", "/health"] {
            assert!(
                matches!(
                    error(&format!("instanties:\n  - pad: {pad}\n")),
                    InstancesError::ReservedPath(_)
                ),
                "{pad}"
            );
        }
    }

    #[test]
    fn a_list_without_instances_or_with_an_unknown_field_is_refused() {
        assert!(matches!(error("instanties: []\n"), InstancesError::Empty));
        assert!(matches!(
            error("instanties:\n  - pad: /a/\n    poort: 8001\n"),
            InstancesError::Parse { .. }
        ));
    }

    #[test]
    fn several_instances_do_not_share_a_database() {
        let mut base = base();
        base.store = StoreChoice::postgres("postgres://example.invalid/db");
        let text = "instanties:\n  - pad: /a/\n  - pad: /b/\n";
        assert!(matches!(
            Instances::from_yaml(text, Path::new("/"), &base).unwrap_err(),
            InstancesError::SharedDatabase
        ));
        let one = "instanties:\n  - pad: /a/\n";
        assert!(Instances::from_yaml(one, Path::new("/"), &base).is_ok());
    }

    #[test]
    fn a_variable_of_one_server_beside_the_list_is_refused() {
        let env = |k: &str| match k {
            VARIABLE => Some("/nonexistent/instanties.yaml".to_string()),
            "REGELHET_CEL" => Some("ggd".to_string()),
            _ => None,
        };
        assert!(matches!(
            Instances::from_env(env, &base()).unwrap_err(),
            InstancesError::PerInstance("REGELHET_CEL")
        ));
        assert!(matches!(
            Instances::from_env(|_| None, &base()).unwrap_err(),
            InstancesError::Unset
        ));
    }

    #[test]
    fn paths_overlap_when_one_lies_above_the_other() {
        let p = |raw: &str| raw.parse::<BasePath>().unwrap();
        assert!(overlaps(&p("/regelhet/"), &p("/regelhet/ggd/")));
        assert!(overlaps(&p("/regelhet/ggd/"), &p("/regelhet/")));
        assert!(overlaps(&p("/a/"), &p("/a/")));
        assert!(overlaps(&BasePath::default(), &p("/a/")));
        assert!(!overlaps(&p("/regelhet/"), &p("/regelhet-ggd/")));
        assert!(!overlaps(&p("/regelhet/gemeente/"), &p("/regelhet/ggd/")));
    }

    #[tokio::test]
    async fn several_apps_each_answer_under_their_own_path() {
        let app =
            |name: &'static str| Router::new().route("/naam", get(move || async move { name }));
        let gemeente: BasePath = "/regelhet/gemeente/".parse().unwrap();
        let ggd: BasePath = "/regelhet/ggd/".parse().unwrap();
        let mounted = mount_all(vec![(gemeente, app("gemeente")), (ggd, app("ggd"))]);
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
            (StatusCode::TEMPORARY_REDIRECT, Some("/regelhet/ggd".into()))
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
