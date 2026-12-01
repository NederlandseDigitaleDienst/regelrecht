//! The actions a runner adds to the shared dispatch, and the state they keep
//! in the world. The engine's runner adds none. The cell's runner
//! (`packages/cel/tests/bdd/extension.rs`) brings its own version of this
//! module, with the steps of `packages/cel/bdd/grammar.yaml`. The shared world
//! and dispatch name only `crate::extension`, so each runner decides what it
//! holds.

use std::path::{Path, PathBuf};

use regelrecht_engine::LawExecutionService;

use crate::dispatch::ArgValue;
use crate::helpers::regulation_loader::{load_all_regulations, load_regulations_from};
use crate::helpers::table::Rows;
use crate::world::RegelrechtWorld;

/// What the extra actions keep in the world: nothing here.
pub struct State;

impl State {
    /// Set up before the first step; keeps nothing.
    pub fn new() -> Self {
        Self
    }
}

/// Load the regelwerken a scenario runs against. A feature of bucket B
/// (`bdd/conformance`) runs against the fictional regelwerken in
/// `bdd/conformance/fixtures/regulation` alone, whatever `REGULATION_PATH`
/// says; any other feature against the corpus (`REGULATION_PATH`, or
/// `corpus/regulation`).
pub fn load(service: &mut LawExecutionService, feature: Option<&Path>) {
    let conformance = conformance_dir();
    let loaded = if feature.is_some_and(|f| is_under(f, &conformance)) {
        load_regulations_from(service, &[conformance.join("fixtures/regulation")])
    } else {
        load_all_regulations(service)
    };
    if let Err(e) = loaded {
        panic!("Failed to load regulations: {e}");
    }
}

/// The directory of bucket B, where `discovery::collect_feature_paths` finds
/// its features.
fn conformance_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(crate::discovery::CONFORMANCE_DIR)
}

/// Whether `path` lies under `dir`, compared after resolving both, since the
/// runner and this module spell the repository root differently. A path that
/// does not resolve is under nothing.
fn is_under(path: &Path, dir: &Path) -> bool {
    match (path.canonicalize(), dir.canonicalize()) {
        (Ok(path), Ok(dir)) => path.starts_with(dir),
        _ => false,
    }
}

/// Run `action` if it is one of this runner's own; `false` when it is not.
pub fn dispatch(
    _world: &mut RegelrechtWorld,
    _action: &str,
    _args: Vec<ArgValue>,
    _table: Option<Rows>,
) -> bool {
    false
}
