//! Several instances of the server in one process, each under a path of
//! its own, from a list in a file that `REGELHET_INSTANTIES` names.
//!
//! An instance is what one server is on its own: a case, the cell it works
//! for, its own store and its own key. Instances that run the same case are
//! linked ([`crate::link`]): each leaves the cells of the others to them, and
//! asks them over HTTP on the loopback, at the port the process listens on,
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
use serde::Deserialize;

use crate::app::{self, StartupError};
use crate::base_path::{BadBasePath, BasePath};
use crate::config::{Config, StoreChoice};
use crate::link::jose::{JoseError, SigningKey};
use crate::link::settings::{KeySource, LinkSettings, PeerSetting};
use crate::theme::{BadTitle, Title};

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
    /// configuration `base` of the process; none when [`VARIABLE`] is not
    /// set, and the process is one server.
    ///
    /// # Errors
    ///
    /// When a variable of one server is set beside [`VARIABLE`], or the
    /// file cannot be read or holds no valid list
    /// ([`Instances::from_yaml`]).
    pub fn from_env(
        env: impl Fn(&str) -> Option<String>,
        base: &Config,
    ) -> Result<Option<Self>, InstancesError> {
        let set = |k: &str| env(k).filter(|v| !v.trim().is_empty());
        let Some(path) = set(VARIABLE) else {
            return Ok(None);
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
        Self::from_yaml(&text, dir, base)
            .map(Some)
            .map_err(|e| match e {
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
    /// no base path, two paths overlap, a title is no title, or several
    /// instances would share a database.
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
            if let Some(other) = configs.iter().find(|c| c.base_path.overlaps(&base_path)) {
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
        Ok(app::with_security_headers(BasePath::mount_all(apps)))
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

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
        assert!(Instances::from_env(|_| None, &base()).unwrap().is_none());
    }
}
