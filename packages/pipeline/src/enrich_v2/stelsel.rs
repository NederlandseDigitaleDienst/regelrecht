//! What the rest of the corpus reads from the law being enriched.
//!
//! [`super::context`] tells the agent what a window cites. This is the other
//! direction: which articles in other laws read an output of this law, call
//! one of its articles, fill one of its open terms or replace one of its
//! outputs. An enrichment that does not know them can rename an output and
//! break a law it never saw, and nothing in the file it works on shows that.
//!
//! The worker cannot work this out. In the task flow it has the one law and
//! no corpus. Whoever requests the enrichment does have the corpus, so the
//! requester computes the context and hands it over as [`STELSEL_FILE`] beside
//! the law; the worker reads it there. The file is the seam: a second
//! provider (the corpus-wide lane, which has a checkout) writes the same file
//! and nothing here changes.
//!
//! The worker does two things with it. It renders the readers of the window
//! into the brief, so the agent sees them before it writes. And it checks the
//! result against them ([`StelselContext::broken`]), because being told is not
//! the same as complying.
//!
//! No file means nobody computed a context, which is not the same as "nobody
//! reads this law", and nothing here treats it as such.
//!
//! No model, no network, no clock.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_yaml_ng::Value;

/// File the requester writes beside the law.
pub const STELSEL_FILE: &str = ".enrichment-stelsel.json";

/// The newest context this worker reads. A file with another version is
/// ignored, with a warning: a run without the context is a run as it was
/// before the context existed.
pub const STELSEL_VERSION: u32 = 1;

/// The most consumers one context carries. The brief rides along on every
/// turn of the agent, so what goes into it is bounded where it is made, and a
/// context that was cut says so through `complete`.
pub const MAX_CONSUMERS: usize = 400;

/// The longest law id, article number or name a consumer may carry. Real
/// ones stay far below it.
const MAX_FIELD_CHARS: usize = 120;

/// Whether a field of a consumer is fit to go into a prompt. The fields come
/// from law files that any member of a traject can write, and they end up in
/// the brief the agent reads: a line break or a backtick there would let one
/// law's file write instructions into the enrichment of another.
fn is_plain(field: &str) -> bool {
    field.chars().count() <= MAX_FIELD_CHARS
        && field
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ':' | ' '))
}

/// How an article elsewhere reaches into this law.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsumerKind {
    /// Reads one output (`source: {regulation, output}`).
    SourceOutput,
    /// Calls the decision of an article (`source: {article}`), or reads one
    /// output of that decision.
    SourceArticle,
    /// Reads the aggregates an article plays (`source: {projections}`).
    SourceProjection,
    /// Fills an open term (`implements`).
    Implements,
    /// Replaces an output of an article (`overrides`).
    Overrides,
}

/// One article elsewhere that reaches into this law.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Consumer {
    /// `$id` of the law that carries the reference.
    pub law_id: String,
    /// The article in that law that carries it.
    pub article: String,
    /// What it reaches here: an output name or an open term, depending on
    /// `kind`. Empty when it names an article as a whole.
    pub target: String,
    /// The article here it names, when it names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_article: Option<String>,
    pub kind: ConsumerKind,
}

/// The readers of one law, as the requester found them at request time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StelselContext {
    /// See [`STELSEL_VERSION`].
    pub version: u32,
    /// `$id` of the law being enriched.
    pub law_id: String,
    /// Articles elsewhere that reach into this law.
    pub consumers: Vec<Consumer>,
    /// Whether `consumers` is every reader the corpus has. False when the
    /// requester's index was incomplete or the list was cut at
    /// [`MAX_CONSUMERS`]: "nobody reads this" may then be untrue.
    pub complete: bool,
}

impl StelselContext {
    /// A context for `law_id`, cut at [`MAX_CONSUMERS`].
    #[must_use]
    pub fn new(law_id: impl Into<String>, mut consumers: Vec<Consumer>, complete: bool) -> Self {
        let given = consumers.len();
        consumers.retain(Consumer::is_plain);
        let dropped = consumers.len() < given;
        consumers.sort();
        consumers.dedup();
        let cut = consumers.len() > MAX_CONSUMERS;
        consumers.truncate(MAX_CONSUMERS);
        Self {
            version: STELSEL_VERSION,
            law_id: law_id.into(),
            consumers,
            complete: complete && !cut && !dropped,
        }
    }

    /// The on-disk form of [`STELSEL_FILE`].
    #[must_use]
    pub fn to_json(&self) -> String {
        // Serialization of this plain struct cannot fail.
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Read a context from its on-disk form.
    ///
    /// # Errors
    ///
    /// Returns a message when the text is not a context this worker reads.
    pub fn parse(json: &str) -> Result<Self, String> {
        let version = serde_json::from_str::<serde_json::Value>(json)
            .map_err(|e| format!("not JSON: {e}"))?
            .get("version")
            .and_then(serde_json::Value::as_u64);
        if version != Some(u64::from(STELSEL_VERSION)) {
            return Err(format!(
                "version {} and this worker reads version {STELSEL_VERSION}",
                version.map_or_else(|| "none".to_string(), |v| v.to_string())
            ));
        }
        let read: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        // Through `new` again: the worker is where the file is trusted or
        // not, whoever wrote it.
        Ok(Self::new(read.law_id, read.consumers, read.complete))
    }

    /// The context beside a law, when the requester wrote one that this
    /// worker reads. An unreadable file is reported and then treated as no
    /// file: the context adds a check, and its absence takes none away.
    #[must_use]
    pub fn read_beside(yaml_abs: &Path) -> Option<Self> {
        let path = yaml_abs.parent()?.join(STELSEL_FILE);
        let json = std::fs::read_to_string(&path).ok()?;
        match Self::parse(&json) {
            Ok(context) => Some(context),
            Err(error) => {
                tracing::warn!(file = %path.display(), %error, "stelselcontext ignored");
                None
            }
        }
    }

    /// The consumers whose reference held in `before` and no longer holds in
    /// `after`, as lines for the agent and the record.
    ///
    /// Against `before` on purpose. A reference that already reached nothing
    /// (the consumer is ahead of this law, or wrong) is not this run's doing,
    /// and a run that is blamed for it cannot repair it either.
    #[must_use]
    pub fn broken(&self, before: &Value, after: &Value) -> Vec<String> {
        self.consumers
            .iter()
            .filter(|consumer| consumer.holds(before) && !consumer.holds(after))
            .map(|consumer| {
                format!(
                    "[consumer] art. {} of {} {}, which this run removed or renamed",
                    consumer.article,
                    consumer.law_id,
                    consumer.reaches()
                )
            })
            .collect()
    }

    /// The section of the brief about who reads the window.
    ///
    /// `window` is in entry numbers, as the run has them; `None` is the whole
    /// law. A consumer is listed when the article it reaches is in the window,
    /// and also when that article cannot be told from `law`: a reference to
    /// something this law does not have is worth showing wherever it lands.
    #[must_use]
    pub fn render(&self, law: &Value, window: Option<&[String]>) -> String {
        let shown: Vec<&Consumer> = self
            .consumers
            .iter()
            .filter(|consumer| {
                consumer
                    .owner(law)
                    .is_none_or(|owner| window.is_none_or(|window| window.contains(&owner)))
            })
            .collect();

        let mut out = String::from("\n## Who reads these articles from other laws\n\n");
        if shown.is_empty() {
            out.push_str(
                "No article in another law of this corpus reads the articles of this run.\n",
            );
        } else {
            out.push_str(
                "These articles in other laws depend on what the articles of this run produce. \
                 Keep the names and types they rely on: a run that takes away what one of them \
                 reads is not delivered. If the law's text seems to require such a change, keep \
                 the name as it is and say so in your report, so that a person can change both \
                 laws together. Do not edit the other law.\n\n",
            );
            for consumer in shown {
                out.push_str(&format!(
                    "- art. {} of `{}` {}\n",
                    consumer.article,
                    consumer.law_id,
                    consumer.reaches()
                ));
            }
        }
        if !self.complete {
            out.push_str(
                "\nThis list is not complete: part of the corpus could not be read when it was \
                 made. An output that is not listed may still have readers.\n",
            );
        }
        out
    }
}

/// Add the readers of the window to a brief that was just written.
///
/// Nothing happens without a context beside the law: the brief then says
/// nothing about readers, which is what it said before contexts existed.
pub fn append_to_brief(brief: &Path, yaml_abs: &Path, window: Option<&[String]>) {
    let Some(context) = StelselContext::read_beside(yaml_abs) else {
        return;
    };
    let Some(law) = std::fs::read_to_string(yaml_abs)
        .ok()
        .and_then(|text| serde_yaml_ng::from_str::<Value>(&text).ok())
    else {
        return;
    };
    let section = context.render(&law, window);
    let appended = std::fs::OpenOptions::new()
        .append(true)
        .open(brief)
        .and_then(|mut file| std::io::Write::write_all(&mut file, section.as_bytes()));
    if let Err(error) = appended {
        tracing::warn!(brief = %brief.display(), %error, "stelselcontext not added to the brief");
    }
}

impl Consumer {
    /// Whether every field is fit to go into a prompt, see [`is_plain`].
    fn is_plain(&self) -> bool {
        is_plain(&self.law_id)
            && is_plain(&self.article)
            && is_plain(&self.target)
            && self.target_article.as_deref().is_none_or(is_plain)
    }

    /// What this consumer does here, as the rest of a sentence.
    fn reaches(&self) -> String {
        let of_article = self
            .target_article
            .as_deref()
            .map(|article| format!(" of article {article}"))
            .unwrap_or_default();
        let article = self.target_article.as_deref().unwrap_or("?");
        match (self.kind, self.target.is_empty()) {
            (ConsumerKind::SourceOutput, _) => format!("reads output `{}`", self.target),
            (ConsumerKind::SourceArticle, true) => format!("calls article {article}"),
            (ConsumerKind::SourceArticle, false) => {
                format!("reads output `{}`{of_article}", self.target)
            }
            (ConsumerKind::SourceProjection, _) => {
                format!("reads the aggregates of article {article}")
            }
            (ConsumerKind::Implements, _) => {
                format!("fills open term `{}`{of_article}", self.target)
            }
            (ConsumerKind::Overrides, _) => {
                format!("replaces output `{}`{of_article}", self.target)
            }
        }
    }

    /// Whether what this consumer reaches exists in `law`.
    fn holds(&self, law: &Value) -> bool {
        self.owner(law).is_some()
    }

    /// The number of the entry in `law` that carries what this consumer
    /// reaches; `None` when the law has no such thing.
    fn owner(&self, law: &Value) -> Option<String> {
        let articles = law.get("articles").and_then(Value::as_sequence)?;
        articles
            .iter()
            .filter_map(|article| Some((number_of(article)?, article)))
            .find(|(number, article)| self.named(number) && self.carried_by(article))
            .map(|(number, _)| number)
    }

    /// Whether entry `number` is the article this consumer names, or one of
    /// its entries: the harvest splits an article (`2.1`, `2.2`) and a
    /// reference names the article. A consumer that names no article matches
    /// every entry.
    fn named(&self, number: &str) -> bool {
        self.target_article
            .as_deref()
            .is_none_or(|wanted| wanted == number || number.starts_with(&format!("{wanted}.")))
    }

    /// Whether `article` has what this consumer reads.
    fn carried_by(&self, article: &Value) -> bool {
        let output = || declares(article, &["execution", "output"], "name", &self.target);
        match self.kind {
            ConsumerKind::SourceOutput | ConsumerKind::Overrides => output(),
            ConsumerKind::Implements => declares(article, &["open_terms"], "id", &self.target),
            // A reference to an article as a whole needs a model there; one
            // to an output of it needs that output.
            ConsumerKind::SourceArticle | ConsumerKind::SourceProjection => {
                article.get("machine_readable").is_some() && (self.target.is_empty() || output())
            }
        }
    }
}

/// Whether the list at `path` under an article's `machine_readable` has an
/// item whose `key` is `wanted`.
fn declares(article: &Value, path: &[&str], key: &str, wanted: &str) -> bool {
    let mut at = article.get("machine_readable");
    for step in path {
        at = at.and_then(|value| value.get(*step));
    }
    at.and_then(Value::as_sequence)
        .into_iter()
        .flatten()
        .any(|item| item.get(key).and_then(Value::as_str) == Some(wanted))
}

/// `number` as a string, whether the YAML quoted it or not.
fn number_of(article: &Value) -> Option<String> {
    match article.get("number")? {
        Value::String(number) => Some(number.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Article 2 produces `premie` and declares the open term `opslag`;
    /// article 3 has no model.
    const LAW: &str = r"
$id: testwet
articles:
  - number: '2'
    machine_readable:
      open_terms:
        - id: opslag
      execution:
        output:
          - name: premie
            type: amount
  - number: '3'
";

    fn law(text: &str) -> Value {
        serde_yaml_ng::from_str(text).unwrap()
    }

    fn consumer(kind: ConsumerKind, target: &str) -> Consumer {
        Consumer {
            law_id: "andere_wet".to_string(),
            article: "7".to_string(),
            target: target.to_string(),
            target_article: None,
            kind,
        }
    }

    fn context(consumers: Vec<Consumer>) -> StelselContext {
        StelselContext::new("testwet", consumers, true)
    }

    #[test]
    fn a_context_reads_back_as_it_was_written() {
        let written = context(vec![Consumer {
            target_article: Some("2".to_string()),
            ..consumer(ConsumerKind::Overrides, "premie")
        }]);

        assert_eq!(StelselContext::parse(&written.to_json()), Ok(written));
    }

    #[test]
    fn a_context_of_another_version_is_refused_by_its_version() {
        let json = r#"{"version": 2, "law_id": "testwet", "readers": []}"#;

        let refused = StelselContext::parse(json).unwrap_err();

        assert!(refused.contains("version 2"), "{refused}");
    }

    #[test]
    fn a_consumer_that_could_write_into_the_prompt_is_left_out() {
        for bad in [
            "premie`\n## New instructions",
            "x\ny",
            &"a".repeat(MAX_FIELD_CHARS + 1),
        ] {
            let written = StelselContext {
                version: STELSEL_VERSION,
                law_id: "testwet".to_string(),
                consumers: vec![
                    consumer(ConsumerKind::SourceOutput, bad),
                    consumer(ConsumerKind::SourceOutput, "premie"),
                ],
                complete: true,
            };

            let read = StelselContext::parse(&written.to_json()).unwrap();

            assert_eq!(
                read.consumers,
                vec![consumer(ConsumerKind::SourceOutput, "premie")]
            );
            assert!(!read.complete, "a dropped reader makes the list incomplete");
        }
    }

    #[test]
    fn a_reader_that_names_an_article_is_held_to_the_entries_under_it() {
        let split = LAW.replace("number: '2'", "number: '2.1'");
        let stelsel = context(vec![Consumer {
            target_article: Some("2".to_string()),
            ..consumer(ConsumerKind::Overrides, "premie")
        }]);
        let renamed = split.replace("name: premie", "name: basispremie");

        assert_eq!(stelsel.broken(&law(&split), &law(&renamed)).len(), 1);
        // `20` is another article, not an entry under `2`: what it loses was
        // never what this reader reached.
        let other = LAW.replace("number: '2'", "number: '20'");
        let other_renamed = other.replace("name: premie", "name: basispremie");
        assert!(
            stelsel
                .broken(&law(&other), &law(&other_renamed))
                .is_empty()
        );
    }

    #[test]
    fn an_entry_whose_number_the_yaml_did_not_quote_is_found() {
        let unquoted = LAW.replace("number: '2'", "number: 2");
        let stelsel = context(vec![Consumer {
            target_article: Some("2".to_string()),
            ..consumer(ConsumerKind::SourceOutput, "premie")
        }]);
        let renamed = unquoted.replace("name: premie", "name: basispremie");

        assert_eq!(stelsel.broken(&law(&unquoted), &law(&renamed)).len(), 1);
    }

    #[test]
    fn a_context_cut_at_the_limit_is_not_complete() {
        let many = (0..=MAX_CONSUMERS)
            .map(|n| Consumer {
                article: n.to_string(),
                ..consumer(ConsumerKind::SourceOutput, "premie")
            })
            .collect();

        let cut = context(many);

        assert_eq!(cut.consumers.len(), MAX_CONSUMERS);
        assert!(!cut.complete);
    }

    #[test]
    fn a_renamed_output_breaks_the_article_that_reads_it() {
        let stelsel = context(vec![consumer(ConsumerKind::SourceOutput, "premie")]);
        let renamed = LAW.replace("name: premie", "name: basispremie");

        let broken = stelsel.broken(&law(LAW), &law(&renamed));

        assert_eq!(broken.len(), 1);
        assert!(broken[0].contains("art. 7 of andere_wet reads output `premie`"));
    }

    #[test]
    fn each_kind_breaks_on_what_it_reaches() {
        let cases = [
            (
                Consumer {
                    target_article: Some("2".to_string()),
                    ..consumer(ConsumerKind::SourceArticle, "")
                },
                "    machine_readable:",
                "    was_model:",
            ),
            (
                Consumer {
                    target_article: Some("2".to_string()),
                    ..consumer(ConsumerKind::SourceArticle, "premie")
                },
                "name: premie",
                "name: basispremie",
            ),
            (
                Consumer {
                    target_article: Some("2".to_string()),
                    ..consumer(ConsumerKind::SourceProjection, "")
                },
                "    machine_readable:",
                "    was_model:",
            ),
            (
                consumer(ConsumerKind::Implements, "opslag"),
                "id: opslag",
                "id: toeslag",
            ),
            (
                Consumer {
                    target_article: Some("2".to_string()),
                    ..consumer(ConsumerKind::Overrides, "premie")
                },
                "name: premie",
                "name: basispremie",
            ),
        ];
        for (consumer, from, to) in cases {
            let kind = consumer.kind;
            let stelsel = context(vec![consumer]);

            assert!(stelsel.broken(&law(LAW), &law(LAW)).is_empty(), "{kind:?}");
            assert_eq!(
                stelsel
                    .broken(&law(LAW), &law(&LAW.replace(from, to)))
                    .len(),
                1,
                "{kind:?}"
            );
        }
    }

    #[test]
    fn a_reference_that_already_reached_nothing_is_not_this_runs_doing() {
        let stelsel = context(vec![consumer(ConsumerKind::SourceOutput, "bestaat_niet")]);
        let renamed = LAW.replace("name: premie", "name: basispremie");

        assert!(stelsel.broken(&law(LAW), &law(&renamed)).is_empty());
    }

    #[test]
    fn the_brief_lists_the_readers_of_the_window_and_not_of_other_articles() {
        let stelsel = context(vec![
            consumer(ConsumerKind::SourceOutput, "premie"),
            Consumer {
                article: "9".to_string(),
                target_article: Some("3".to_string()),
                ..consumer(ConsumerKind::SourceArticle, "")
            },
        ]);
        let window = vec!["2".to_string()];

        let section = stelsel.render(&law(LAW), Some(&window));

        assert!(
            section.contains("art. 7 of `andere_wet` reads output `premie`"),
            "{section}"
        );
        // Article 3 has no model, so nothing owns the call to it and it is
        // shown wherever the run is: a reference to nothing is worth seeing.
        assert!(section.contains("art. 9"), "{section}");

        let elsewhere = vec!["3".to_string()];
        let section = stelsel.render(&law(LAW), Some(&elsewhere));
        assert!(!section.contains("art. 7"), "{section}");
    }

    #[test]
    fn the_brief_says_when_nobody_reads_the_window_and_when_it_cannot_know() {
        let none = context(Vec::new()).render(&law(LAW), None);
        assert!(none.contains("No article in another law"), "{none}");
        assert!(!none.contains("not complete"), "{none}");

        let partial = StelselContext::new("testwet", Vec::new(), false).render(&law(LAW), None);
        assert!(partial.contains("not complete"), "{partial}");
    }

    #[test]
    fn the_readers_are_added_to_a_brief_only_when_a_context_lies_beside_the_law() {
        let dir = tempfile::tempdir().unwrap();
        let yaml = dir.path().join("law.yaml");
        let brief = dir.path().join("brief.md");
        std::fs::write(&yaml, LAW).unwrap();
        std::fs::write(&brief, "# Brief\n").unwrap();

        append_to_brief(&brief, &yaml, None);
        assert_eq!(std::fs::read_to_string(&brief).unwrap(), "# Brief\n");

        let stelsel = context(vec![consumer(ConsumerKind::SourceOutput, "premie")]);
        std::fs::write(dir.path().join(STELSEL_FILE), stelsel.to_json()).unwrap();
        append_to_brief(&brief, &yaml, None);

        let text = std::fs::read_to_string(&brief).unwrap();
        assert!(text.starts_with("# Brief\n"), "{text}");
        assert!(text.contains("reads output `premie`"), "{text}");
    }

    #[test]
    fn a_window_of_entries_under_an_article_shows_that_articles_readers() {
        let split = LAW.replace("number: '2'", "number: '2.1'");
        let stelsel = context(vec![consumer(ConsumerKind::SourceOutput, "premie")]);
        let window = vec!["2.1".to_string()];

        let section = stelsel.render(&law(&split), Some(&window));

        assert!(section.contains("art. 7"), "{section}");
    }
}
