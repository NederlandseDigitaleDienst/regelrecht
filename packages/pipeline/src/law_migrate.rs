//! Move a regelwerk to schema v0.10.0.
//!
//! The migration edits the text of the file and does not write it anew:
//! comments, order, layout and statutory text stay, and a diff shows only
//! what the migration changes. It converts what has one meaning on v0.10.0,
//! and refuses to invent the rest. Three things can happen to a key of the
//! original:
//!
//! - it is kept or converted;
//! - it is left out on purpose, and listed under [`Migration::dropped`] with
//!   its content and the reason;
//! - it is a [`Blocker`]: it stays in the text where it stood, and a human
//!   decides. The result then does not validate there, and where the schema
//!   would accept what stands there a comment ([`OPEN_MARK`]) keeps it open.
//!
//! That nothing vanishes in silence is checked and not promised: `ledger`
//! reads the original and the result again and holds every key of both
//! against what the rules wrote down. When a key is unaccounted for, there is
//! no result.
//!
//! What v0.10.0 calls a kind of act another regelwerk may declare (RFC-062),
//! so a file is migrated within a set: [`Declared`] holds what the
//! regelwerken around it declare.
//!
//! A file on a newer version than the target comes back as it is.

mod acts;
mod fields;
mod hooks;
mod ledger;
mod names;
mod plan;
mod source;

use std::fmt;
use std::ops::Range;

use regelrecht_engine::article::{ArticleBasedLaw, LawLoad};
use regelrecht_engine::{load_refusals, schema, typecheck};
use regelrecht_shared::parse_schema_version;
use serde_yaml_ng::Value;

pub use ledger::Account;
pub use names::Declared;

use ledger::{Ledger, Path, Step};
use plan::{Plan, Section};
use source::Source;

/// `$schema` URL a migrated file declares.
///
/// Not [`regelrecht_shared::SCHEMA_URL`], the newest version: the rules here
/// are those of one version, and a next one needs rules of its own.
pub const SCHEMA_URL: &str = "https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json";

/// The schema version this module migrates to.
pub const TARGET_VERSION: &str = "v0.10.0";

/// Opens the comment above a place that a human has to settle and that the
/// schema accepts as it stands. A later run reports each one it finds, so the
/// place stays open until someone takes the comment out.
pub const OPEN_MARK: &str = "# OPEN (migrate-schema):";

/// Who can settle a [`Blocker`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Needs {
    /// Someone who reads the law: what the text says is not in the file.
    Legal,
    /// Someone who models: the meaning is clear, the new form is not.
    Modelling,
    /// Nobody yet: a regelwerk the names come from is not in the set, or not
    /// on schema v0.10.0.
    Set,
}

impl fmt::Display for Needs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Legal => "legal judgement",
            Self::Modelling => "modelling choice",
            Self::Set => "missing from the set",
        })
    }
}

/// A place the migration leaves to a human.
///
/// No error that ends the run: the point is to get the whole list in one
/// pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blocker {
    /// The `$id` of the regelwerk.
    pub regulation: String,
    /// The `number` of the article, `preamble`, or `-` for the document.
    pub article: String,
    /// The field, seen from the `machine_readable` of the article.
    pub field: String,
    pub needs: Needs,
    /// Whether the migration has to run again once this is settled, in the set
    /// or in the old form of the file. Written down with it open, the file
    /// would be on v0.10.0 and the rules would no longer run on it.
    pub rerun: bool,
    /// Why the migration cannot convert it.
    pub reason: String,
    /// What a human has to decide.
    pub decide: String,
}

/// A value left out on purpose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dropped {
    pub article: String,
    pub field: String,
    /// What stood there, on one line.
    pub value: String,
    pub reason: String,
}

/// A conversion that keeps what was written, where what was written deserves
/// a second look.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Review {
    pub article: String,
    pub field: String,
    pub note: String,
}

/// Result of a migration run.
#[derive(Debug, Clone)]
pub struct Migration {
    /// The migrated YAML.
    pub yaml: String,
    /// The version the file declared before migration.
    pub from_version: String,
    /// The version the result declares: [`TARGET_VERSION`], or the file's own
    /// version when that is newer and the file was left alone.
    pub to_version: String,
    /// Whether anything beyond the `$schema` line changed.
    pub structural_changes: bool,
    pub blockers: Vec<Blocker>,
    pub dropped: Vec<Dropped>,
    pub reviews: Vec<Review>,
    /// What happened to the keys and values of the original, counted.
    pub account: Account,
    /// Schema errors of the result, against `to_version`.
    pub schema_errors: Vec<String>,
}

impl Migration {
    /// True when nothing is left to a human and the result validates.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.blockers.is_empty() && self.schema_errors.is_empty()
    }
}

/// Migrate one regelwerk to [`TARGET_VERSION`], within the set `declared`.
///
/// # Errors
///
/// When the file cannot be read or edited: no YAML, no known `$schema`, an
/// anchor or alias in the model. Also when a key of the original or the
/// result is not accounted for, which is a mistake in this module. What a
/// human has to decide is no error but a [`Blocker`].
pub fn migrate(yaml: &str, declared: &Declared) -> Result<Migration, String> {
    let original = read(yaml)?;
    let from_version = version_of(&original)
        .ok_or("the document has no `$schema` that names a known version")?
        .to_string();
    if is_newer_than_target(&from_version) {
        return Ok(Migration {
            yaml: yaml.to_string(),
            to_version: from_version.clone(),
            structural_changes: false,
            blockers: Vec::new(),
            dropped: Vec::new(),
            reviews: Vec::new(),
            account: Ledger::default()
                .check(&original, &original)
                .unwrap_or_default(),
            schema_errors: schema_errors(&from_version, &original),
            from_version,
        });
    }

    let law = original
        .get("$id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let schema_line = schema_url(yaml, &original)?;
    let mut outcome = if from_version != TARGET_VERSION && has_model(&original) {
        migrate_model(yaml, declared, &law, schema_line)?
    } else {
        // No reason to read a long text twice: only the `$schema` changes.
        let mut text = yaml.to_string();
        text.replace_range(schema_line, SCHEMA_URL);
        Outcome {
            yaml: text,
            ..Outcome::default()
        }
    };
    if outcome.yaml != yaml {
        outcome
            .ledger
            .rewritten(Path::default().key("$schema"), SCHEMA_URL);
    }

    let migrated = read(&outcome.yaml)?;
    let account = outcome
        .ledger
        .check(&original, &migrated)
        .map_err(|places| {
            format!(
                "the migration does not account for {} place(s), so there is no result: {}",
                places.len(),
                places.join("; ")
            )
        })?;
    let schema_errors = schema_errors(TARGET_VERSION, &migrated);
    outcome.block_refusals(&law, &migrated, &schema_errors);
    if from_version == TARGET_VERSION {
        outcome.blockers.extend(marked_open(&law, &outcome.yaml));
    }

    Ok(Migration {
        yaml: outcome.yaml,
        from_version,
        to_version: TARGET_VERSION.to_string(),
        structural_changes: outcome.structural_changes,
        blockers: outcome.blockers,
        dropped: outcome.dropped,
        reviews: outcome.reviews,
        account,
        schema_errors,
    })
}

/// What the rules made of a text, before it is held against the original.
#[derive(Default)]
struct Outcome {
    yaml: String,
    structural_changes: bool,
    ledger: Ledger,
    blockers: Vec<Blocker>,
    /// Where in the result each blocker is.
    blocked: Vec<Path>,
    dropped: Vec<Dropped>,
    reviews: Vec<Review>,
}

fn migrate_model(
    yaml: &str,
    declared: &Declared,
    law: &str,
    schema_line: Range<usize>,
) -> Result<Outcome, String> {
    let source = Source::parse(yaml)?;
    let mut plan = Plan::new(&source, declared, law);
    let root = Path::default();
    let document = Section {
        article: "-".to_string(),
        at: root.clone(),
        key: &source.root,
        node: &source.root,
    };
    acts::procedure(&mut plan, &document);
    let preamble = source.root.get("preamble").map(|node| {
        let number = Some("preamble".to_string());
        (number, root.key("preamble"), node)
    });
    let articles = source.root.get("articles").into_iter();
    let articles = articles
        .flat_map(|list| list.items())
        .enumerate()
        .map(|(index, node)| {
            let number = node.get_text("number").map(str::to_string);
            (number, root.key("articles").index(index), node)
        });
    let sections: Vec<Section<'_>> = preamble
        .into_iter()
        .chain(articles)
        .filter_map(|(number, at, node)| {
            let entry = node.entry("machine_readable")?;
            Some(Section {
                article: number.unwrap_or_else(|| "?".to_string()),
                at: at.key("machine_readable"),
                key: &entry.key,
                node: &entry.value,
            })
        })
        .collect();
    // A hook may name a variant that an act further down declares.
    for section in &sections {
        acts::produces(&mut plan, section);
    }
    for section in &sections {
        fields::gone(&mut plan, section);
        fields::money(&mut plan, section, section.node, &section.at);
        fields::markings(&mut plan, section);
        fields::norm_gaps(&mut plan, section);
        acts::requires(&mut plan, section);
        hooks::hooks(&mut plan, section);
        hooks::implements(&mut plan, section);
        hooks::records(&mut plan, section);
    }

    let mut edits = plan.edits;
    let structural_changes = !edits.is_empty();
    edits.replace(schema_line, SCHEMA_URL);
    let migrated = edits.apply(yaml)?;
    same_comments(&source, &migrated)?;
    let blocked = plan
        .blocked
        .iter()
        .map(|at| plan.ledger.destination(at))
        .collect();
    Ok(Outcome {
        yaml: migrated,
        structural_changes,
        ledger: plan.ledger,
        blockers: plan.blockers,
        blocked,
        dropped: plan.dropped,
        reviews: plan.reviews,
    })
}

/// Comments are no keys, so the ledger does not see them.
fn same_comments(source: &Source<'_>, migrated: &str) -> Result<(), String> {
    let after = Source::parse(migrated)?;
    let texts = |source: &Source<'_>| -> Vec<String> {
        let texts = source.comments.iter().map(|c| c.text.clone());
        texts.filter(|text| !text.starts_with(OPEN_MARK)).collect()
    };
    if texts(source) == texts(&after) {
        Ok(())
    } else {
        Err("the migration would lose or change a comment, so there is no result".to_string())
    }
}

impl Outcome {
    /// Make a blocker of each reason the result does not load that no rule
    /// foresaw.
    fn block_refusals(&mut self, law: &str, migrated: &Value, schema_errors: &[String]) {
        let mut refusals: Vec<(String, String, String)> = Vec::new();
        for error in schema_errors {
            let at = path_of(error, migrated);
            if !self.blocked.iter().any(|b| b.is_in(&at) || at.is_in(b)) {
                let (article, field) = place(&at, migrated);
                refusals.push((
                    article,
                    field,
                    format!("schema v0.10.0 refuses it: {error}"),
                ));
            }
        }
        // The engine says the same things as the schema, in more ways.
        if schema_errors.is_empty() {
            let of_engine = engine_refusals(&self.yaml);
            refusals.extend(
                of_engine
                    .into_iter()
                    .map(|why| ("-".to_string(), String::new(), why)),
            );
        }
        for (article, field, reason) in refusals {
            self.blockers.push(Blocker {
                regulation: law.to_string(),
                article,
                field,
                needs: Needs::Modelling,
                rerun: false,
                reason,
                decide: "how the article says this on schema v0.10.0; an older version may not \
                         have checked it"
                    .to_string(),
            });
        }
    }
}

/// The places an earlier run left open in `yaml`.
fn marked_open<'t>(law: &'t str, yaml: &'t str) -> impl Iterator<Item = Blocker> + 't {
    yaml.lines().enumerate().filter_map(move |(index, line)| {
        let decide = line.trim_start().strip_prefix(OPEN_MARK)?;
        Some(Blocker {
            regulation: law.to_string(),
            article: "-".to_string(),
            field: format!("line {}", index + 1),
            needs: Needs::Modelling,
            rerun: false,
            reason: "an earlier run left this place open".to_string(),
            decide: format!("{}; then take the comment out", decide.trim()),
        })
    })
}

/// Why the engine would not load `yaml` on schema v0.10.0, seen on its own.
fn engine_refusals(yaml: &str) -> Vec<String> {
    let law = match ArticleBasedLaw::from_yaml_str(yaml) {
        Ok(law) => law,
        Err(e) => return vec![format!("the engine refuses it: {e}")],
    };
    let refusals = load_refusals(&law);
    let findings = typecheck::check_law_alone(&law);
    refusals
        .iter()
        .map(|e| format!("the engine refuses it: {e}"))
        .chain(
            findings
                .iter()
                .filter(|f| f.refuses())
                .map(|f| format!("the type check refuses it: {f}")),
        )
        .collect()
}

/// The place a schema error is about: it opens with a JSON pointer.
fn path_of(error: &str, document: &Value) -> Path {
    let pointer = error.split(": ").next().unwrap_or_default();
    let mut at = Path::default();
    for segment in pointer.split('/').filter(|s| !s.is_empty()) {
        let list = ledger::value_at(document, &at).is_some_and(Value::is_sequence);
        at = match segment.parse() {
            Ok(index) if list => at.index(index),
            _ => at.key(&segment.replace("~1", "/").replace("~0", "~")),
        };
    }
    at
}

/// The article and the field of `at`, for a report.
fn place(at: &Path, document: &Value) -> (String, String) {
    if let [Step::Key(articles), Step::Index(index), ..] = at.steps()
        && articles == "articles"
    {
        let number = document
            .get("articles")
            .and_then(|a| a.get(*index))
            .and_then(|a| a.get("number"))
            .and_then(Value::as_str)
            .unwrap_or("?");
        let model = matches!(at.steps().get(2), Some(Step::Key(k)) if k == "machine_readable");
        let field = at.without(if model { 3 } else { 2 });
        return (number.to_string(), field.to_string());
    }
    ("-".to_string(), at.to_string())
}

fn read(yaml: &str) -> Result<Value, String> {
    let document: Value =
        serde_yaml_ng::from_str(yaml).map_err(|e| format!("cannot parse YAML: {e}"))?;
    if document.is_mapping() {
        Ok(document)
    } else {
        Err("top level of the document is not a mapping".to_string())
    }
}

/// Whether `document` holds more than text: a model in one of its articles, or
/// a procedure.
fn has_model(document: &Value) -> bool {
    let articles = document.get("articles").and_then(Value::as_sequence);
    document.get("procedure").is_some()
        || articles
            .into_iter()
            .flatten()
            .chain(document.get("preamble"))
            .any(|part| part.get("machine_readable").is_some())
}

/// The schema version `document` declares, when it is one of this repository.
fn version_of(document: &Value) -> Option<&'static str> {
    let url = document.get("$schema")?.as_str()?;
    schema::detect_version(&serde_json::json!({ "$schema": url }))
}

fn schema_errors(version: &str, document: &Value) -> Vec<String> {
    match serde_json::to_value(document) {
        Ok(json) => schema::validation_errors_for(version, &json)
            .unwrap_or_else(|e| vec![format!("schema validation failed: {e}")]),
        Err(e) => vec![format!("the document cannot be read as JSON: {e}")],
    }
}

/// Whether `version` (`vX.Y.Z`) is newer than [`TARGET_VERSION`].
fn is_newer_than_target(version: &str) -> bool {
    match (
        parse_schema_version(version),
        parse_schema_version(TARGET_VERSION),
    ) {
        (Some(v), Some(t)) => v > t,
        _ => false,
    }
}

/// Where the URL under `$schema` stands in the text, without the quotes or
/// the block marker around it, so the entry keeps its form.
fn schema_url(yaml: &str, document: &Value) -> Result<Range<usize>, String> {
    let url = document
        .get("$schema")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default();
    let key = yaml
        .match_indices("$schema")
        .map(|(at, _)| at)
        .find(|at| {
            let before = yaml.get(..*at).unwrap_or_default();
            before.trim_end_matches(['"', '\'']).is_empty()
                || before.trim_end_matches(['"', '\'']).ends_with('\n')
        })
        .ok_or("no `$schema` at the start of a line")?;
    let start = yaml
        .get(key..)
        .and_then(|rest| rest.find(url))
        .map(|found| key + found)
        .ok_or("the URL under `$schema` is not written on one line")?;
    Ok(start..start + url.len())
}

#[cfg(test)]
mod tests;
