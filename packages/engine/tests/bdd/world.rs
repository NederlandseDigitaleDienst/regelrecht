//! World struct for Cucumber BDD tests
//!
//! Contains the test state that persists across steps in a scenario.

#![allow(unused_imports)]

use cucumber::World;
use regelrecht_engine::{
    Article, ArticleResult, EngineError, LawExecutionService, MatchResult, TextQuoteSelector, Value,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Global scenario counter for unique trace file names.
static SCENARIO_COUNTER: AtomicUsize = AtomicUsize::new(0);

/// The record an act refers to, as a cell passes it
/// (`regelrecht_engine::Concerning`), owned by the scenario.
#[derive(Debug, Clone)]
pub struct ReferredRecord {
    /// The article it was made under, `<law>#<article>`.
    pub basis: String,
    pub outputs: BTreeMap<String, Value>,
    /// Everything it holds by name: its fields and its outputs, with those
    /// of its announcement.
    pub held: BTreeMap<String, Value>,
}

impl ReferredRecord {
    /// The record a scenario writes out as an object, with its `basis` and
    /// its `outputs` among the values.
    pub fn from_held(held: BTreeMap<String, Value>) -> Self {
        let basis = match held.get("basis") {
            Some(Value::String(basis)) => basis.clone(),
            _ => String::new(),
        };
        let outputs = match held.get("outputs") {
            Some(Value::Object(outputs)) => outputs.clone(),
            _ => BTreeMap::new(),
        };
        Self {
            basis,
            outputs,
            held,
        }
    }

    pub fn concerning(&self) -> regelrecht_engine::Concerning<'_> {
        regelrecht_engine::Concerning {
            basis: &self.basis,
            outputs: &self.outputs,
            held: &self.held,
        }
    }

    /// This record with what `announcement`, a record about it, holds
    /// besides. What both hold stays as this one has it.
    pub fn with_announcement(mut self, announcement: ReferredRecord) -> Self {
        for (name, value) in announcement.outputs {
            self.outputs.entry(name).or_insert(value);
        }
        for (name, value) in announcement.held {
            self.held.entry(name).or_insert(value);
        }
        self
    }
}

/// An act the scenario performed, for the act that follows it.
#[derive(Debug, Clone)]
pub struct PerformedAct {
    pub record: ReferredRecord,
    /// Whether it is a submission, such as an application: the next act may
    /// be the decision on it.
    pub submission: bool,
    /// The article of the submission it was taken on, if any.
    pub taken_on: Option<String>,
    /// What the hooks on a submission gave.
    pub given: BTreeMap<String, Value>,
    /// The names of the findings given for it, or for an act before it under
    /// the same article.
    pub findings: BTreeSet<String>,
}

/// Test world that holds state across steps in a Cucumber scenario.
#[derive(World)]
#[world(init = Self::new)]
pub struct RegelrechtWorld {
    /// Law execution service, with the regelwerken of the scenario loaded
    /// before its first step ([`Self::load_regelwerken`])
    pub service: LawExecutionService,
    /// Calculation date for the current scenario
    pub calculation_date: String,
    /// Parameters for law execution
    pub parameters: BTreeMap<String, Value>,
    /// What an authority found for this case, apart from the parameters
    /// (RFC-045 §5)
    pub findings: BTreeMap<String, Value>,
    /// Last execution result (if successful)
    pub result: Option<ArticleResult>,
    /// Last error (if execution failed)
    pub error: Option<EngineError>,
    /// Articles set up for note-resolution scenarios (RFC-005, RFC-018)
    pub note_articles: Vec<Article>,
    /// Selector built for the current note-resolution scenario
    pub note_selector: Option<TextQuoteSelector>,
    /// Result of the last note resolution
    pub note_result: Option<MatchResult>,
    /// Generic data sources for canonical steps: source name -> (key field, rows)
    pub data_sources: BTreeMap<String, (String, Vec<BTreeMap<String, Value>>)>,
    /// Data sources bound to one law: (law id, source name, key field, rows).
    /// Registered with `register_dict_source_for_law` at evaluation time.
    pub scoped_data_sources: Vec<(String, String, String, Vec<BTreeMap<String, Value>>)>,
    /// Outputs requested by the last canonical `evaluate`/`evaluate_outputs`
    pub requested_outputs: Vec<String>,
    /// The last act of a procedure the scenario performed, when it succeeded
    pub performed: Option<PerformedAct>,
    /// What the runner's own actions keep (`crate::extension`), such as a
    /// cell's chronicle. The engine's runner keeps nothing there and never
    /// reads it; the cell's runner (`packages/cel/tests/bdd`) does.
    #[allow(dead_code)]
    pub extension: crate::extension::State,
}

impl fmt::Debug for RegelrechtWorld {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RegelrechtWorld")
            .field("calculation_date", &self.calculation_date)
            .field("parameters", &self.parameters)
            .field("result", &self.result)
            .field("error", &self.error.as_ref().map(|e| e.to_string()))
            .field(
                "service",
                &format!("<{} laws loaded>", self.service.law_count()),
            )
            .finish()
    }
}

impl Default for RegelrechtWorld {
    fn default() -> Self {
        Self::new()
    }
}

impl RegelrechtWorld {
    /// Create a new world with no regelwerk loaded yet: the runner loads them
    /// before the first step, once it knows the feature
    /// ([`Self::load_regelwerken`]).
    pub fn new() -> Self {
        Self {
            service: LawExecutionService::new(),
            calculation_date: "2024-01-01".to_string(),
            parameters: BTreeMap::new(),
            findings: BTreeMap::new(),
            result: None,
            error: None,
            note_articles: Vec::new(),
            note_selector: None,
            note_result: None,
            data_sources: BTreeMap::new(),
            scoped_data_sources: Vec::new(),
            requested_outputs: Vec::new(),
            performed: None,
            extension: crate::extension::State::new(),
        }
    }

    /// Load the regelwerken a scenario of the feature at `feature` runs
    /// against. Which ones is the runner's choice (`crate::extension::load`):
    /// the engine's runner loads the conformance fixtures for a feature of
    /// bucket B and the corpus for any other, the cell's runner the
    /// regelwerken of a scenario set for a feature in one.
    pub fn load_regelwerken(&mut self, feature: Option<&Path>) {
        crate::extension::load(&mut self.service, feature);
    }

    /// Returns true if trace output is enabled via the `TRACE` env var.
    fn trace_enabled() -> bool {
        std::env::var("TRACE").is_ok_and(|v| !v.is_empty() && v != "0")
    }

    /// Execute a law for multiple specific outputs.
    pub fn execute_law_multi(&mut self, law_id: &str, output_names: &[&str]) {
        let trace = Self::trace_enabled();

        let outcome = if trace {
            self.service.evaluate_law_with_trace_and_findings(
                law_id,
                output_names,
                self.parameters.clone(),
                self.findings.clone(),
                &self.calculation_date,
            )
        } else {
            self.service.evaluate_law_with_findings(
                law_id,
                output_names,
                self.parameters.clone(),
                self.findings.clone(),
                &self.calculation_date,
            )
        };

        match outcome {
            Ok(result) => {
                if trace {
                    let output_label = output_names.first().copied().unwrap_or("multi");
                    self.write_trace(&result, law_id, output_label);
                }
                self.result = Some(result);
                self.error = None;
            }
            Err(e) => {
                self.result = None;
                self.error = Some(e);
            }
        }
    }

    /// Write the box-drawing trace for a successful traced execution.
    fn write_trace(&self, result: &ArticleResult, law_id: &str, output_name: &str) {
        let trace = match &result.trace {
            Some(t) => t,
            None => return,
        };

        let dir = trace_output_dir();
        std::fs::create_dir_all(&dir).expect("Failed to create trace output directory");

        let seq = SCENARIO_COUNTER.fetch_add(1, Ordering::SeqCst);
        let safe_law_id = law_id.replace('/', "_");
        let safe_output = output_name.replace('/', "_");
        let filename = format!(
            "{:03}_{}_{}_{}.txt",
            seq, safe_law_id, safe_output, self.calculation_date
        );
        let path = dir.join(&filename);

        std::fs::write(&path, trace.render_box_drawing()).expect("Failed to write trace file");

        eprintln!("  trace → {}", path.display());
    }

    /// Get an output value from the last result
    pub fn get_output(&self, name: &str) -> Option<&Value> {
        self.result.as_ref()?.outputs.get(name)
    }

    /// Check if the last execution was successful
    pub fn is_success(&self) -> bool {
        self.result.is_some()
    }

    /// Get error message if execution failed
    pub fn error_message(&self) -> Option<String> {
        self.error.as_ref().map(|e| e.to_string())
    }
}

/// Directory where trace files are written.
fn trace_output_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("trace_output")
}
