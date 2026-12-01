//! The actions a runner adds to the shared dispatch, and the state they keep
//! in the world. The engine's runner adds none. The cell's runner
//! (`packages/cel/tests/bdd/extension.rs`) brings its own version of this
//! module, with the steps of `packages/cel/bdd/grammar.yaml`. The shared world
//! and dispatch name only `crate::extension`, so each runner decides what it
//! holds.

use std::path::Path;

use regelrecht_engine::LawExecutionService;

use crate::common::regulation_base_paths;
use crate::dispatch::ArgValue;
use crate::helpers::regulation_loader::load_regulations_from;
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

/// The engine conformance features (bucket B), under the repository root.
const CONFORMANCE: &str = "bdd/conformance";

/// The fictional regelwerken only the conformance features load, under
/// [`CONFORMANCE`]: a construct test runs on a fixture of its own suite, not
/// on the corpus of real law (`docs/src/content/docs/guide/testing.md`).
const CONFORMANCE_FIXTURES: &str = "bdd/conformance/fixtures/regulation";

/// Load the regelwerken a scenario runs against: the corpus
/// (`REGULATION_PATH`, or `corpus/regulation`), and for a conformance
/// feature also the fixtures beside it ([`CONFORMANCE_FIXTURES`]).
pub fn load(service: &mut LawExecutionService, feature: Option<&Path>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut bases = regulation_base_paths();
    if feature.is_some_and(|f| is_conformance(&root, f)) {
        bases.push(root.join(CONFORMANCE_FIXTURES));
    }
    if let Err(e) = load_regulations_from(service, &bases) {
        panic!("Failed to load regulations: {e}");
    }
}

/// Whether `feature` is one of the conformance features under `root`.
fn is_conformance(root: &Path, feature: &Path) -> bool {
    let canonical = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    canonical(feature).starts_with(canonical(&root.join(CONFORMANCE)))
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
