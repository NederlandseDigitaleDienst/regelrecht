//! What the engine's BDD runner shares with the cell's (`packages/cel/tests/bdd`):
//! the parser for an explicit list of feature files and the cucumber run. The
//! cell's runner includes this module, like the world and the dispatch, by
//! `#[path]`, and gives it its own features.
//!
//! With `BDD_JUNIT` set to a path, a run also writes a JUnit report of every
//! scenario there, for a CI that reads the outcome rather than the log.

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use cucumber::feature::Ext as _;
use cucumber::{World as _, WriterExt as _, cli, parser, writer};
use futures::stream;

use crate::world::RegelrechtWorld;

/// Parser that consumes an explicit, pre-collected list of feature file paths
/// (the two buckets) instead of recursively walking a single root. This keeps
/// the runner from picking up unrelated `.feature` files and lets us combine
/// `corpus/regulation/**/scenarios` with `bdd/conformance` in one run.
struct ExplicitPaths;

impl parser::Parser<Vec<PathBuf>> for ExplicitPaths {
    type Cli = cli::Empty;
    type Output = stream::Iter<std::vec::IntoIter<Result<gherkin::Feature, parser::Error>>>;

    fn parse(self, input: Vec<PathBuf>, _cli: Self::Cli) -> Self::Output {
        let features: Vec<Result<gherkin::Feature, parser::Error>> = input
            .into_iter()
            .map(|path| {
                gherkin::Feature::parse_path(&path, gherkin::GherkinEnv::default())
                    .map_err(parser::Error::from)
                    .and_then(|f| f.expand_examples().map_err(parser::Error::from))
            })
            .collect();
        stream::iter(features)
    }
}

/// Run `features` under the world and the generated steps of the runner that
/// calls it.
pub async fn run(features: Vec<PathBuf>) {
    // Initialize tracing subscriber (respects RUST_LOG env var)
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_test_writer()
        .init();

    // `@wip` scenarios document genuine, NB-annotated engine gaps (they assert
    // the desired-but-not-yet-produced outcome) — skip them so they neither
    // run nor fail the suite. `filter_run_and_exit` exits non-zero on test
    // failures.
    //
    // `fail_on_skipped` covers the other way a scenario stops testing: cucumber
    // counts a step without a matching definition as *skipped*, and
    // `execution_has_failed()` only looks at failed steps. Without it a reworded
    // `Then` passes green while asserting nothing.
    //
    // The same run with one of two writers, which have different types.
    macro_rules! run_with {
        ($writer:expr) => {
            RegelrechtWorld::cucumber::<&Path>()
                .with_parser::<ExplicitPaths, Vec<PathBuf>>(ExplicitPaths)
                .with_writer($writer)
                .max_concurrent_scenarios(1) // Run scenarios sequentially for predictable state
                .fail_on_skipped()
                // The world starts empty: which regelwerken a scenario loads
                // depends on the feature it belongs to (`crate::extension::load`).
                .before(|feature, _rule, _scenario, world| {
                    Box::pin(async move { world.load_regelwerken(feature.path.as_deref()) })
                })
                .with_default_cli()
                .filter_run_and_exit(features, |feature, _rule, scenario| {
                    let is_wip = |tags: &[String]| tags.iter().any(|t| t == "wip");
                    !is_wip(&feature.tags) && !is_wip(&scenario.tags)
                })
                .await
        };
    }

    // The console output of the default writer, and beside it the JUnit report
    // only when `BDD_JUNIT` asks for one. The JUnit writer measures each
    // scenario on the wall clock and panics when that clock steps back during
    // a scenario, which a virtual machine that resyncs its clock does every few
    // seconds. Cucumber silences panics while it runs, so the run then stopped
    // with exit code 101 and no summary, also when the report went nowhere.
    match junit_output() {
        Some(out) => run_with!(
            writer::Basic::raw(io::stdout(), writer::Coloring::Auto, 0)
                .summarized()
                .tee::<RegelrechtWorld, _>(writer::JUnit::for_tee(out, 0))
                .normalized()
        ),
        None => run_with!(
            writer::Basic::raw(io::stdout(), writer::Coloring::Auto, 0)
                .summarized()
                .normalized()
        ),
    }
}

/// Where the JUnit report goes: the file `BDD_JUNIT` names, created or
/// truncated, or `None` when it is unset or blank. A path that cannot be
/// written fails the run before the first scenario, rather than after the
/// last one with no report.
fn junit_output() -> Option<File> {
    match std::env::var_os("BDD_JUNIT") {
        Some(path) if !path.is_empty() => Some(
            File::create(&path)
                .unwrap_or_else(|e| panic!("BDD_JUNIT={}: {e}", Path::new(&path).display())),
        ),
        _ => None,
    }
}
