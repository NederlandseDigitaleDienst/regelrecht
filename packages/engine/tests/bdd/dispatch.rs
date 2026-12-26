//! Generic dispatch for the canonical BDD grammar.
//!
//! The code-generated cucumber steps (see `bdd/grammar.yaml` +
//! `packages/engine/build.rs`) parse their captures into a `Vec<ArgValue>` and
//! call [`RegelrechtWorld::dispatch`]. ALL semantics for the canonical vocabulary
//! live here — codegen carries no per-action knowledge. Bodies are ported from
//! the hand-written `steps/{given,when,then,notes}.rs`.

use std::collections::{BTreeMap, BTreeSet};

use regelrecht_engine::Number;
use regelrecht_engine::{
    Article, ArticleResult, OutputProvenance, SelectorHint, TextQuoteSelector, Value, annotation,
};

use crate::helpers::table::{Rows, rows_to_params, rows_to_records};
use crate::helpers::value_conversion::{convert_gherkin_value, values_equal_with_tolerance};
use crate::world::{PerformedAct, ReferredRecord, RegelrechtWorld};

/// One positional argument passed to [`RegelrechtWorld::dispatch`].
#[derive(Debug, Clone)]
pub enum ArgValue {
    Str(String),
    Num(f64),
    Bool(bool),
}

impl ArgValue {
    pub fn as_str(&self) -> &str {
        match self {
            ArgValue::Str(s) => s,
            _ => panic!("expected Str arg, got {self:?}"),
        }
    }

    pub fn as_num(&self) -> f64 {
        match self {
            ArgValue::Num(n) => *n,
            _ => panic!("expected Num arg, got {self:?}"),
        }
    }

    pub fn as_bool(&self) -> bool {
        match self {
            ArgValue::Bool(b) => *b,
            _ => panic!("expected Bool arg, got {self:?}"),
        }
    }
}

/// What a scenario performs an act of a procedure with.
struct ActInput {
    parameters: BTreeMap<String, Value>,
    findings: BTreeMap<String, Value>,
    /// The record it refers to, for an act under another article than that
    /// record.
    refers_to: Option<ReferredRecord>,
    /// The article of the submission a decision is taken on.
    taken_on: Option<String>,
    /// Whether the act concerns the decision taken before it under the same
    /// article, as an announcement does: only the hooks on it compute.
    about_decision: bool,
}

impl RegelrechtWorld {
    /// Execute one canonical grammar action. Panics (test assertion) on any
    /// mismatch — appropriate for BDD test code.
    pub async fn dispatch(&mut self, action: &str, args: Vec<ArgValue>, table: Option<Rows>) {
        match action {
            // ----- core: setup -----
            "set_calculation_date" => {
                self.calculation_date = args[0].as_str().to_string();
            }
            "load_law" => {
                // All corpus laws are preloaded in Self::new(); verify presence so
                // a typo'd law id fails loudly rather than silently later.
                let law = args[0].as_str();
                assert!(
                    self.service.has_law(law),
                    "law '{law}' is not loaded (preloaded corpus)"
                );
            }
            "set_parameter" => {
                let name = args[0].as_str().to_string();
                let value = match &args[1] {
                    ArgValue::Num(n) => bare_value(*n),
                    ArgValue::Str(s) => quoted_value(s),
                    ArgValue::Bool(b) => Value::Bool(*b),
                };
                self.parameters.insert(name, value);
            }
            "set_parameters_table" => {
                for (k, v) in rows_to_params(&table.expect("parameters table"), table_cell_value) {
                    self.parameters.insert(k, v);
                }
            }
            "set_findings_table" => {
                for (k, v) in rows_to_params(&table.expect("findings table"), table_cell_value) {
                    self.findings.insert(k, v);
                }
            }
            "set_data_source" => {
                let source = args[0].as_str().to_string();
                let key = args[1].as_str().to_string();
                let rows = rows_to_records(&table.expect("data source table"), table_cell_value);
                self.data_sources.insert(source, (key, rows));
            }
            "set_data_source_for_law" => {
                let source = args[0].as_str().to_string();
                let key = args[1].as_str().to_string();
                let law = args[2].as_str().to_string();
                let rows = rows_to_records(&table.expect("data source table"), table_cell_value);
                self.scoped_data_sources.push((law, source, key, rows));
            }
            "set_parameter_collection" => {
                let name = args[0].as_str().to_string();
                let records = rows_to_records(&table.expect("collection table"), table_cell_value);
                let items = records.into_iter().map(Value::Object).collect();
                self.parameters.insert(name, Value::Array(items));
            }

            // ----- core/provenance: execute -----
            "evaluate" => {
                let output = args[0].as_str().to_string();
                let law = args[1].as_str().to_string();
                self.run_evaluation(&law, &[output]);
            }
            "evaluate_outputs" => {
                let outputs: Vec<String> = args[0]
                    .as_str()
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .collect();
                let law = args[1].as_str().to_string();
                self.run_evaluation(&law, &outputs);
            }

            // ----- procedure: one act -----
            "perform_act" => {
                let act = args[0].as_str().to_string();
                let output = args[1].as_str().to_string();
                let law = args[2].as_str().to_string();
                self.run_act(&law, &output, &act);
            }
            "perform_next_act" => {
                let act = args[0].as_str().to_string();
                let output = args[1].as_str().to_string();
                let law = args[2].as_str().to_string();
                self.run_next_act(&law, &output, &act);
            }
            "perform_standalone_act" => {
                let act = args[0].as_str().to_string();
                let article = args[1].as_str().to_string();
                let law = args[2].as_str().to_string();
                self.run_standalone_act(&law, &article, &act);
            }

            // ----- core: asserts -----
            "assert_succeeds" => assert!(
                self.error.is_none(),
                "expected success, got {:?}",
                self.error_message()
            ),
            "assert_fails" => assert!(
                self.error.is_some(),
                "expected failure, but succeeded with result: {:?}",
                self.result
            ),
            "assert_fails_with" => {
                let needle = args[0].as_str().to_lowercase();
                let msg = self.error_message().unwrap_or_default().to_lowercase();
                assert!(
                    msg.contains(&needle),
                    "error {msg:?} does not contain {needle:?}"
                );
            }
            "assert_boolean" => {
                let actual = self.output_value(args[0].as_str());
                assert_eq!(
                    actual,
                    Value::Bool(args[1].as_bool()),
                    "output {}",
                    args[0].as_str()
                );
            }
            "assert_equals" => {
                let expected = match &args[1] {
                    ArgValue::Num(n) => bare_value(*n),
                    ArgValue::Str(s) => quoted_value(s),
                    ArgValue::Bool(b) => Value::Bool(*b),
                };
                let actual = self.output_value(args[0].as_str());
                assert!(
                    values_equal_with_tolerance(&actual, &expected),
                    "output {} = {actual:?}, expected {expected:?}",
                    args[0].as_str()
                );
            }
            "assert_null" => {
                let actual = self.output_value(args[0].as_str());
                assert_eq!(actual, Value::Null, "output {}", args[0].as_str());
            }
            "assert_unknown" => {
                let actual = self.output_value(args[0].as_str());
                assert!(
                    actual.is_unknown(),
                    "output {} = {actual:?}, expected unknown",
                    args[0].as_str()
                );
            }
            "assert_unknown_for" => {
                let actual = self.output_value(args[0].as_str());
                let name = args[1].as_str();
                assert!(
                    actual.is_unknown(),
                    "output {} = {actual:?}, expected unknown for lack of {name:?}",
                    args[0].as_str()
                );
                let missing: Vec<&str> = actual
                    .missing_facts()
                    .iter()
                    .map(|m| m.name.as_str())
                    .collect();
                assert!(
                    missing.contains(&name),
                    "output {} is unknown for lack of {missing:?}, not {name:?}",
                    args[0].as_str()
                );
            }
            "assert_contains" => {
                let actual = self.output_value(args[0].as_str());
                let needle = args[1].as_str();
                match actual {
                    Value::String(s) => assert!(
                        s.to_lowercase().contains(&needle.to_lowercase()),
                        "{s:?} !contains {needle:?}"
                    ),
                    other => panic!("output {} is {other:?}, not a string", args[0].as_str()),
                }
            }

            // ----- provenance tier -----
            "assert_exact_outputs" => {
                let expected: BTreeSet<String> = args[0]
                    .as_str()
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .collect();
                let actual = self.result_output_keys();
                assert_eq!(actual, expected, "output key set mismatch");
            }
            "assert_provenance" => {
                self.assert_provenance(args[0].as_str(), args[1].as_str());
            }

            // ----- untranslatable tier -----
            "set_untranslatable_mode" => {
                self.service
                    .set_untranslatable_mode(parse_untranslatable_mode(args[0].as_str()));
            }
            "assert_tainted" => {
                assert!(
                    self.output_is_untranslatable(args[0].as_str()),
                    "output {} not tainted untranslatable",
                    args[0].as_str()
                );
            }

            // ----- notes tier -----
            "set_note_articles" => self.note_set_articles(&table.expect("articles table")),
            "set_note_selector_exact" => self.note_selector_exact(args[0].as_str()),
            "set_note_selector_context" => {
                self.note_selector_context(args[0].as_str(), args[1].as_str(), args[2].as_str())
            }
            "set_note_hint_article" => self.note_hint_article(args[0].as_str()),
            "set_note_hint_position" => self.note_hint_position(
                args[0].as_str(),
                args[1].as_num() as usize,
                args[2].as_num() as usize,
            ),
            "resolve_note" => self.note_resolve(),
            "assert_note_resolves" => self.note_assert_resolves(args[0].as_str()),
            "assert_note_exact_match" => self.note_assert_exact(),
            "assert_note_fuzzy_match" => self.note_assert_fuzzy(),
            "assert_note_orphaned" => self.note_assert_orphaned(),
            "assert_note_ambiguous" => self.note_assert_ambiguous(),

            other => {
                if !crate::extension::dispatch(self, other, args, table) {
                    panic!("unknown action '{other}' — grammar/dispatch out of sync")
                }
            }
        }
    }

    /// Register every generic data source onto the service, then evaluate the
    /// law for the requested outputs (storing `result`/`error`). Mirrors
    /// `when.rs::register_if_present` + `world.execute_law_multi`.
    pub(crate) fn run_evaluation(&mut self, law: &str, outputs: &[String]) {
        for (name, (key, records)) in &self.data_sources {
            if !records.is_empty() {
                self.service
                    .register_dict_source(name, key, records.clone())
                    .expect("Failed to register data source");
            }
        }
        for (law, name, key, records) in &self.scoped_data_sources {
            if !records.is_empty() {
                self.service
                    .register_dict_source_for_law(law, name, key, records.clone(), 10)
                    .expect("Failed to register scoped data source");
            }
        }
        self.requested_outputs = outputs.to_vec();
        let output_refs: Vec<&str> = outputs.iter().map(|s| s.as_str()).collect();
        self.execute_law_multi(law, &output_refs);
    }

    /// Run the article of `law` that gives `output` at the stage of its
    /// procedure that performs an act of kind `act` (RFC-062), with the
    /// parameters and findings of the scenario. A parameter `act` with a
    /// `refers_to` object names the record the act refers to, as a cell
    /// passes it (`Call::refers_to`): a hook reads its values as
    /// `$act.refers_to.<name>`, its `basis` and its `outputs`.
    pub(crate) fn run_act(&mut self, law: &str, output: &str, act: &str) {
        let article = self.article_giving(law, output);
        let (parameters, refers_to) = self.act_parameters();
        self.performed = None;
        let findings = std::mem::take(&mut self.findings);
        self.perform(
            law,
            &article,
            act,
            ActInput {
                parameters,
                findings,
                refers_to,
                taken_on: None,
                about_decision: false,
            },
        );
    }

    /// [`Self::run_act`] for the act that follows the acts the scenario
    /// performed before: it gets those as a cell gives them from its
    /// chronicle. A decision is taken on the submission before it, and so is
    /// the announcement of that decision. An act under another article refers
    /// to the record of the acts under the one before. What the hooks on a
    /// submission gave is a parameter of the decision that declares it.
    pub(crate) fn run_next_act(&mut self, law: &str, output: &str, act: &str) {
        let article = self.article_giving(law, output);
        let before = self
            .performed
            .take()
            .expect("an act performed before this one, without an error");
        let mut parameters = self.parameters.clone();
        let declared = self
            .service
            .resolver()
            .get_article_by_output(law, output, self.reference_date())
            .into_iter()
            .flat_map(|article| article.get_parameters());
        for parameter in declared {
            if let Some(value) = before.given.get(&parameter.name) {
                parameters
                    .entry(parameter.name.clone())
                    .or_insert_with(|| value.clone());
            }
        }
        let same_article = before.record.basis == format!("{law}#{article}");
        let taken_on = if before.submission {
            Some(before.record.basis.clone())
        } else {
            before.taken_on.clone().filter(|_| same_article)
        };
        let refers_to = (!same_article).then(|| before.record.clone());
        let about_decision = same_article && !before.submission;
        // A finding is given for one act: the acts after it read it from the
        // record.
        let findings = std::mem::take(&mut self.findings);
        self.perform(
            law,
            &article,
            act,
            ActInput {
                parameters,
                findings,
                refers_to,
                taken_on,
                about_decision,
            },
        );
        if about_decision && let Some(announced) = self.performed.take() {
            self.performed = Some(PerformedAct {
                record: before.record.with_announcement(announced.record),
                ..announced
            });
        }
    }

    /// Perform the act of kind `act` that article `article` of `law` names
    /// and no transition places in a procedure (RFC-062): the hooks on the
    /// kind run, and the article computes nothing. A parameter `act` with a
    /// `refers_to` object names the record it refers to, as in
    /// [`Self::run_act`].
    pub(crate) fn run_standalone_act(&mut self, law: &str, article: &str, act: &str) {
        self.requested_outputs = Vec::new();
        self.performed = None;
        let (parameters, refers_to) = self.act_parameters();
        let outcome = self.service.execute_fact_act_in(
            law,
            article,
            regelrecht_engine::FactAct {
                fact: act,
                refers_to: refers_to.as_ref().map(ReferredRecord::concerning),
            },
            parameters,
            regelrecht_engine::Call::with_findings(std::mem::take(&mut self.findings)),
            &self.calculation_date,
        );
        self.keep_outcome(outcome.map(|(_, result)| result));
    }

    /// Perform `act` under `article` of `law` and keep its outcome, and when
    /// it succeeds the act itself for the one that follows it.
    fn perform(
        &mut self,
        law: &str,
        article: &str,
        act: &str,
        ActInput {
            parameters,
            findings,
            refers_to,
            taken_on,
            about_decision,
        }: ActInput,
    ) {
        self.requested_outputs = Vec::new();
        let mut call = regelrecht_engine::Call::with_findings(findings.clone());
        call.refers_to = refers_to.as_ref().map(ReferredRecord::concerning);
        call.taken_on.clone_from(&taken_on);
        let outcome = self.service.execute_act_in(
            law,
            article,
            act,
            about_decision.then_some(&[] as &[&str]),
            parameters.clone(),
            call,
            &self.calculation_date,
        );
        if let Ok(result) = &outcome {
            let submission = self.is_submission(law, article, act);
            let outputs = result.outputs.clone();
            // What the hooks on a submission give is computed again when it
            // is asked, and is no part of its record.
            let (outputs, given) = if submission {
                (BTreeMap::new(), outputs)
            } else {
                (outputs, BTreeMap::new())
            };
            let mut held = self.held_by_act(law, article, act, parameters);
            held.extend(findings);
            held.extend(outputs.clone());
            self.performed = Some(PerformedAct {
                record: ReferredRecord {
                    basis: format!("{law}#{article}"),
                    outputs,
                    held,
                },
                submission,
                taken_on,
                given,
            });
        }
        self.keep_outcome(outcome);
    }

    /// Of `parameters`, what the record of `act` under `article` of `law`
    /// holds: what the article declares and the fields of the kind of act. A
    /// scenario keeps the parameters of earlier acts, a record does not. What
    /// only a hook on the act asks is left out, though a cell records it: a
    /// later act does not find it in `$act.refers_to` here.
    fn held_by_act(
        &self,
        law: &str,
        article: &str,
        act: &str,
        mut parameters: BTreeMap<String, Value>,
    ) -> BTreeMap<String, Value> {
        let date = self.reference_date();
        // Below schema v0.10.0 no law declares the kinds of act, so there an
        // act has no fields of its kind.
        let fields = self
            .service
            .resolver()
            .kind_field_declarations(act, Some(law), date)
            .unwrap_or_else(|e| panic!("{e}"));
        let declared = self.article(law, article).get_parameters();
        parameters.retain(|name, _| {
            declared.iter().any(|p| &p.name == name) || fields.iter().any(|(_, f)| &f.name == name)
        });
        parameters
    }

    fn article(&self, law: &str, article: &str) -> &Article {
        self.service
            .resolver()
            .get_law_for_date(law, self.reference_date())
            .and_then(|law| law.find_article_by_number(article))
            .unwrap_or_else(|| panic!("'{law}' has no article {article}"))
    }

    /// Whether `act` is the submission that `article` of `law` establishes,
    /// such as an application or an objection.
    fn is_submission(&self, law: &str, article: &str, act: &str) -> bool {
        self.service
            .article_roles(law, self.article(law, article), self.reference_date())
            .unwrap_or_else(|e| panic!("{e}"))
            .submission_kind_of_article()
            .is_some_and(|kind| kind.rsplit('#').next() == act.rsplit('#').next())
    }

    /// The number of the article of `law` that gives `output`.
    fn article_giving(&self, law: &str, output: &str) -> String {
        self.service
            .resolver()
            .get_article_by_output(law, output, self.reference_date())
            .map(|article| article.number.clone())
            .unwrap_or_else(|| panic!("no article of '{law}' gives '{output}'"))
    }

    fn reference_date(&self) -> Option<chrono::NaiveDate> {
        chrono::NaiveDate::parse_from_str(&self.calculation_date, "%Y-%m-%d").ok()
    }

    /// The parameters of the scenario without `act`, and the record that
    /// parameter says the act refers to.
    fn act_parameters(&self) -> (BTreeMap<String, Value>, Option<ReferredRecord>) {
        let mut parameters = self.parameters.clone();
        let refers_to = match parameters.remove("act") {
            Some(Value::Object(mut fields)) => match fields.remove("refers_to") {
                Some(Value::Object(held)) => Some(ReferredRecord::from_held(held)),
                _ => None,
            },
            _ => None,
        };
        (parameters, refers_to)
    }

    fn keep_outcome(&mut self, outcome: regelrecht_engine::Result<ArticleResult>) {
        match outcome {
            Ok(result) => {
                self.result = Some(result);
                self.error = None;
            }
            Err(e) => {
                self.result = None;
                self.error = Some(e);
            }
        }
    }

    /// Read a named output from the last result, panicking with a clear message
    /// when there is no result or the output is missing. Mirrors
    /// `then.rs::assert_output_value`.
    pub(crate) fn output_value(&self, name: &str) -> Value {
        assert!(
            self.is_success(),
            "expected successful execution, got error: {:?}",
            self.error_message()
        );
        match self.get_output(name) {
            Some(value) => value.clone(),
            None => {
                let available: Vec<&String> = self
                    .result
                    .as_ref()
                    .map(|r| r.outputs.keys().collect())
                    .unwrap_or_default();
                panic!("output '{name}' not found. Available outputs: {available:?}");
            }
        }
    }

    /// Set of output keys present on the last result. From
    /// `then.rs::assert_exact_outputs`.
    fn result_output_keys(&self) -> BTreeSet<String> {
        assert!(
            self.is_success(),
            "expected successful execution, got error: {:?}",
            self.error_message()
        );
        self.result
            .as_ref()
            .expect("result")
            .outputs
            .keys()
            .cloned()
            .collect()
    }

    /// Assert the provenance kind of an output. From `then.rs`.
    fn assert_provenance(&self, output: &str, kind: &str) {
        assert!(self.is_success(), "expected successful execution");
        let result = self.result.as_ref().expect("result");
        let prov = result.output_provenance.get(output);
        let matches = match kind {
            "direct" => matches!(prov, Some(OutputProvenance::Direct { .. })),
            "reactive" => matches!(prov, Some(OutputProvenance::Reactive { .. })),
            "override" => matches!(prov, Some(OutputProvenance::Override { .. })),
            // A voided output is absent from `outputs` and present here with
            // its ground, so a scenario can assert the exclusion rather than
            // only the missing value.
            "voided" => matches!(prov, Some(OutputProvenance::Voided { .. })),
            other => panic!("unknown provenance kind '{other}'"),
        };
        assert!(
            matches,
            "expected '{output}' to have {kind} provenance, got {prov:?}"
        );
    }

    /// True when the named output is tainted untranslatable. From
    /// `then.rs::assert_output_untranslatable`.
    fn output_is_untranslatable(&self, output: &str) -> bool {
        self.output_value(output).is_untranslatable()
    }

    // ----- note helpers (ported verbatim from notes.rs) -----

    /// Reads the article table by header name, like `rows_to_records` does for
    /// data-source tables. It used to read `row[0]`/`row[1]` positionally while
    /// carrying a `number | text` header that nothing checked, so swapping the
    /// two columns (header included) silently changed what the scenario meant.
    /// One convention for every table in this language: the header is the
    /// contract.
    fn note_set_articles(&mut self, table: &Rows) {
        self.note_articles.clear();
        let headers: Vec<String> = table
            .first()
            .map(|row| row.iter().map(|s| s.trim().to_string()).collect())
            .unwrap_or_default();
        let column = |name: &str| -> usize {
            headers.iter().position(|h| h == name).unwrap_or_else(|| {
                panic!("article table needs a '{name}' column; header is {headers:?}")
            })
        };
        let (number_at, text_at) = (column("number"), column("text"));
        for row in table.iter().skip(1) {
            self.note_articles.push(Article {
                number: row[number_at].trim().to_string(),
                text: row[text_at].trim().to_string(),
                url: None,
                placement: None,
                machine_readable: None,
                references: None,
            });
        }
    }

    fn note_selector_exact(&mut self, exact: &str) {
        self.note_selector = Some(TextQuoteSelector {
            exact: exact.to_string(),
            prefix: String::new(),
            suffix: String::new(),
            hint: None,
        });
    }

    fn note_selector_context(&mut self, exact: &str, prefix: &str, suffix: &str) {
        self.note_selector = Some(TextQuoteSelector {
            exact: exact.to_string(),
            prefix: prefix.to_string(),
            suffix: suffix.to_string(),
            hint: None,
        });
    }

    fn note_hint_article(&mut self, article: &str) {
        let selector = self
            .note_selector
            .as_mut()
            .expect("selector must be set before adding a hint");
        selector.hint = Some(SelectorHint {
            article_number: article.to_string(),
            start: None,
            end: None,
        });
    }

    fn note_hint_position(&mut self, article: &str, start: usize, end: usize) {
        let selector = self
            .note_selector
            .as_mut()
            .expect("selector must be set before adding a hint");
        selector.hint = Some(SelectorHint {
            article_number: article.to_string(),
            start: Some(start),
            end: Some(end),
        });
    }

    fn note_resolve(&mut self) {
        let selector = self
            .note_selector
            .as_ref()
            .expect("selector must be set before resolving");
        self.note_result = Some(annotation::resolve(selector, &self.note_articles));
    }

    fn note_assert_resolves(&self, article: &str) {
        let result = self.note_result.as_ref().expect("note must be resolved");
        assert!(
            result.is_found(),
            "expected Found, got {:?} ({} matches)",
            result.status,
            result.matches.len()
        );
        assert_eq!(
            result.single().expect("single match").article_number,
            article
        );
    }

    fn note_assert_exact(&self) {
        let result = self.note_result.as_ref().expect("note must be resolved");
        let m = result.single().expect("expected a single match");
        assert_eq!(m.confidence, 1.0, "expected exact (confidence 1.0)");
    }

    fn note_assert_fuzzy(&self) {
        let result = self.note_result.as_ref().expect("note must be resolved");
        let m = result.single().expect("expected a single match");
        assert!(
            m.confidence < 1.0,
            "expected fuzzy (confidence < 1.0), got {}",
            m.confidence
        );
    }

    fn note_assert_orphaned(&self) {
        let result = self.note_result.as_ref().expect("note must be resolved");
        assert!(
            result.is_orphaned(),
            "expected Orphaned, got {:?}",
            result.status
        );
    }

    fn note_assert_ambiguous(&self) {
        let result = self.note_result.as_ref().expect("note must be resolved");
        assert!(
            result.is_ambiguous(),
            "expected Ambiguous, got {:?}",
            result.status
        );
    }
}

/// Convert a captured number to an engine `Value` (Int if integral, else exact
/// `Decimal`). The engine uses `Decimal` for non-integer numbers (RFC-024), so
/// we never produce a float. Non-integral literals are routed through the
/// shortest round-trip string repr and parsed as `Decimal`, so a literal like
/// `0.5` or `3.14` becomes the exact decimal it reads as — not its f64
/// approximation.
fn num_to_value(n: f64) -> Value {
    if n.fract() == 0.0 && n.is_finite() {
        Value::Int(n as i64)
    } else {
        Value::Decimal(
            format!("{n}")
                .parse::<Number>()
                .expect("numeric literal parses as Decimal"),
        )
    }
}

/// Type a quoted capture. The rule lives in `bdd/grammar.yaml`
/// (`value_typing.quoted`) and reaches both dispatchers through codegen, so
/// neither engine can hold its own opinion about what quotes mean.
fn quoted_value(raw: &str) -> Value {
    match crate::generated_steps::QUOTED_VALUE_TYPING {
        "literal" => Value::String(raw.to_string()),
        "inferred" => convert_gherkin_value(raw),
        other => panic!("bdd/grammar.yaml: unknown value_typing.quoted '{other}'"),
    }
}

/// Type a bare (unquoted) capture; see [`quoted_value`] for where the rule lives.
fn bare_value(n: f64) -> Value {
    match crate::generated_steps::BARE_VALUE_TYPING {
        "number" => num_to_value(n),
        other => panic!("bdd/grammar.yaml: unknown value_typing.bare '{other}'"),
    }
}

/// Type a data-table cell; see [`quoted_value`] for where the rule lives.
pub(crate) fn table_cell_value(raw: &str) -> Value {
    match crate::generated_steps::TABLE_CELL_VALUE_TYPING {
        "inferred" => convert_gherkin_value(raw),
        "literal" => Value::String(raw.trim().to_string()),
        other => panic!("bdd/grammar.yaml: unknown value_typing.table_cell '{other}'"),
    }
}

/// Parse the untranslatable mode string into the engine enum. From `given.rs`.
fn parse_untranslatable_mode(mode: &str) -> regelrecht_engine::UntranslatableMode {
    mode.parse()
        .unwrap_or_else(|e| panic!("Invalid untranslatable mode: {e}"))
}
