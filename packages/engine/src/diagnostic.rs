//! What is wrong with a law, as a record instead of a sentence.
//!
//! A law that will not load used to reach its caller as one string. An editor
//! can show that string, but it cannot open the article the problem is in or
//! mark the output it is about. A [`Diagnostic`] says the same thing in parts:
//! which law, which article, which place in it, which rule, and the message.
//!
//! The records are factual. They carry the engine's own message and no
//! wording for an end user; whoever shows them decides how to say it.
//!
//! [`EngineError::diagnostics`](crate::error::EngineError::diagnostics) turns
//! a load error into its records. The type check's findings come out one
//! record each. An error the engine still builds as a sentence comes out as
//! one record that holds that sentence and no place.

use crate::typecheck::Finding;
use regelrecht_law_model::MarkingResolution;
use serde::Serialize;
use std::fmt;

/// Whether the problem stops the law from loading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// The law is refused.
    Error,
    /// The law loads; something in it cannot work as written.
    Warning,
}

/// Which check found the problem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticKind {
    /// The text could not be read as a law: invalid YAML, or YAML that does
    /// not have the shape of the law format.
    Structure,
    /// A rule the loader holds a law to before the type check.
    LoadCheck,
    /// A finding of the type check on the law itself (RFC-036, RFC-037).
    TypeCheck,
    /// A finding of the type check on another loaded law that reads this
    /// one: loading this law would leave that one ill-typed.
    CrossLaw,
    /// An article flags a construct it cannot express and nobody accepted
    /// that yet, so the engine does not run it (RFC-012).
    Marking,
}

/// The place within an article that a problem is about.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Place {
    /// The article as a whole.
    Article,
    /// The action that assigns this output.
    Output { name: String },
    /// An action without an output, by its position in the article (from 1).
    Action { index: usize },
    /// The declaration of this input.
    Input { name: String },
    /// The declaration of this definition.
    Definition { name: String },
    /// The declaration of this parameter.
    Parameter { name: String },
    /// The declaration of this open term.
    OpenTerm { name: String },
}

impl Place {
    /// The place of an action in an article's list of actions: the output it
    /// assigns, or its position in that list when it assigns none.
    /// `position` counts from zero, as the list is walked; the place counts
    /// from one, as a reader does.
    pub(crate) fn of_action(position: usize, output: Option<&str>) -> Self {
        match output {
            Some(name) => Place::Output {
                name: name.to_string(),
            },
            None => Place::Action {
                index: position + 1,
            },
        }
    }
}

impl fmt::Display for Place {
    /// The place as the type check has always printed it: `output 'x'`,
    /// `action 3`, `input 'x'`, `definition 'X'`, `open term 'x'`, and nothing
    /// for the article as a whole.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Place::Article => Ok(()),
            Place::Output { name } => write!(f, "output '{name}'"),
            Place::Action { index } => write!(f, "action {index}"),
            Place::Input { name } => write!(f, "input '{name}'"),
            Place::Definition { name } => write!(f, "definition '{name}'"),
            Place::Parameter { name } => write!(f, "parameter '{name}'"),
            Place::OpenTerm { name } => write!(f, "open term '{name}'"),
        }
    }
}

/// A position in the text of the law, counted from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SourcePosition {
    pub line: usize,
    pub column: usize,
}

/// What an article says about a construct it cannot express, in the fields
/// it was written in. An `untranslatables` entry of schema v0.5.x has only
/// the first two.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FlaggedFacts {
    /// The construct, in the article's own words.
    pub about: String,
    /// Why it does not fit the format.
    pub reason: String,
    /// What has to be built: an operation, or a new shape in the format.
    pub resolution: Option<MarkingResolution>,
    /// The change that would resolve it.
    pub resolved_by: Option<String>,
}

/// One problem with a law.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    pub severity: Severity,
    pub kind: DiagnosticKind,
    /// The law the problem is in, when the check knows it. For
    /// [`DiagnosticKind::CrossLaw`] this is the other law, not the one being
    /// loaded.
    pub law_id: Option<String>,
    /// The number of the article the problem is in.
    pub article: Option<String>,
    /// The place within that article.
    pub place: Option<Place>,
    /// Where in the text the problem is, for a text that could not be read.
    pub position: Option<SourcePosition>,
    /// The code of the rule that is broken, such as `N1`.
    pub rule: Option<String>,
    /// The flagged construct, for [`DiagnosticKind::Marking`].
    pub flagged: Option<FlaggedFacts>,
    /// What is wrong, in the engine's words.
    pub message: String,
}

impl Diagnostic {
    /// A finding of the type check as a record, where `loaded` is the law
    /// that was being loaded or checked: a finding in another law is one
    /// about a law that reads it ([`DiagnosticKind::CrossLaw`]).
    pub fn of_finding(finding: &Finding, loaded: &str) -> Self {
        Self {
            severity: finding.severity,
            kind: if finding.law_id == loaded {
                DiagnosticKind::TypeCheck
            } else {
                DiagnosticKind::CrossLaw
            },
            law_id: Some(finding.law_id.clone()),
            article: Some(finding.article.clone()),
            place: Some(finding.location.clone()),
            position: None,
            rule: Some(finding.rule.code().to_string()),
            flagged: None,
            message: finding.message.clone(),
        }
    }

    /// An error the check reports as a sentence only, with no law, article
    /// or place to go with it.
    pub fn unplaced(kind: DiagnosticKind, message: String) -> Self {
        Self {
            severity: Severity::Error,
            kind,
            law_id: None,
            article: None,
            place: None,
            position: None,
            rule: None,
            flagged: None,
            message,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::EngineError;
    use crate::resolver::RuleResolver;

    /// A law whose only fault is a type error in one output.
    const ILL_TYPED: &str = r#"
$id: t
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: 'B 1'
    text: tekst
    machine_readable:
      execution:
        parameters:
          - name: huur
            type: number
        output:
          - name: geen_huur
            type: boolean
        actions:
          - output: geen_huur
            value:
              operation: EQUALS
              subject: $huur
              value: null
"#;

    #[test]
    fn a_type_check_finding_keeps_its_article_place_and_rule() {
        let err = RuleResolver::new().load_from_yaml(ILL_TYPED).unwrap_err();
        let diagnostics = err.diagnostics();
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        let diagnostic = &diagnostics[0];
        assert_eq!(diagnostic.severity, Severity::Error);
        assert_eq!(diagnostic.kind, DiagnosticKind::TypeCheck);
        assert_eq!(diagnostic.law_id.as_deref(), Some("t"));
        assert_eq!(diagnostic.article.as_deref(), Some("B 1"));
        assert_eq!(
            diagnostic.place,
            Some(Place::Output {
                name: "geen_huur".to_string()
            })
        );
        assert_eq!(diagnostic.rule.as_deref(), Some("N1"));
        // The sentence stays what it was, and holds the finding's message.
        let sentence = err.to_string();
        assert!(
            sentence.starts_with("Failed to load law: law 't' fails the type check (1 finding):"),
            "{sentence}"
        );
        assert!(sentence.contains(&diagnostic.message), "{sentence}");
    }

    #[test]
    fn a_text_that_cannot_be_read_comes_with_its_position() {
        let err = RuleResolver::new()
            .load_from_yaml("$id: t\narticles: [unclosed")
            .unwrap_err();
        assert!(matches!(err, EngineError::YamlError(_)), "{err:?}");
        let diagnostics = err.diagnostics();
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert_eq!(diagnostics[0].kind, DiagnosticKind::Structure);
        assert!(diagnostics[0].position.is_some(), "{diagnostics:?}");
        assert_eq!(diagnostics[0].article, None);
    }

    #[test]
    fn an_error_built_as_a_sentence_is_one_record_without_a_place() {
        let err = EngineError::LoadError("law 't': article 2 does something".to_string());
        let diagnostics = err.diagnostics();
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].kind, DiagnosticKind::LoadCheck);
        assert_eq!(diagnostics[0].message, "law 't': article 2 does something");
        assert_eq!(diagnostics[0].place, None);
    }

    /// A law whose only fault is a comparison without its `value`.
    const UNREADABLE_OPERATION: &str = r#"
$id: t
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '2'
    text: tekst
    machine_readable:
      execution:
        parameters:
          - name: huur
            type: number
        output:
          - name: geen_huur
            type: boolean
        actions:
          - output: geen_huur
            value:
              operation: EQUALS
              subject: $huur
"#;

    #[test]
    fn a_load_check_refusal_keeps_its_article_and_place() {
        let err = RuleResolver::new()
            .load_from_yaml(UNREADABLE_OPERATION)
            .unwrap_err();
        let diagnostics = err.diagnostics();
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        let diagnostic = &diagnostics[0];
        assert_eq!(diagnostic.kind, DiagnosticKind::LoadCheck);
        assert_eq!(diagnostic.article.as_deref(), Some("2"));
        assert_eq!(
            diagnostic.place,
            Some(Place::Output {
                name: "geen_huur".to_string()
            })
        );
        assert_eq!(diagnostic.rule, None);
        // The sentence is the one a load error has always given.
        assert_eq!(
            err.to_string(),
            format!("Failed to load law: {}", diagnostic.message)
        );
        assert!(
            diagnostic
                .message
                .starts_with("article 2, output geen_huur: operation EQUALS could not be read"),
            "{}",
            diagnostic.message
        );
    }

    #[test]
    fn an_action_without_an_output_is_placed_by_its_position_from_one() {
        assert_eq!(Place::of_action(0, None), Place::Action { index: 1 });
        assert_eq!(Place::of_action(2, None), Place::Action { index: 3 });
        assert_eq!(
            Place::of_action(2, Some("huur")),
            Place::Output {
                name: "huur".to_string()
            }
        );
    }

    /// The editor reads the place by these names
    /// (`frontend/src/lib/engineDiagnostics.ts`).
    #[test]
    fn an_open_term_is_a_place_of_its_own() {
        let place = Place::OpenTerm {
            name: "tarief".to_string(),
        };
        assert_eq!(place.to_string(), "open term 'tarief'");
        assert_eq!(
            serde_json::to_value(&place).unwrap(),
            serde_json::json!({"kind": "open_term", "name": "tarief"})
        );
    }

    #[test]
    fn a_record_serializes_to_plain_fields() {
        let err = RuleResolver::new().load_from_yaml(ILL_TYPED).unwrap_err();
        let json = serde_json::to_value(err.diagnostics()).unwrap();
        assert_eq!(json[0]["severity"], "error");
        assert_eq!(json[0]["kind"], "type_check");
        assert_eq!(json[0]["article"], "B 1");
        assert_eq!(json[0]["place"]["kind"], "output");
        assert_eq!(json[0]["place"]["name"], "geen_huur");
        assert_eq!(json[0]["rule"], "N1");
    }
}
