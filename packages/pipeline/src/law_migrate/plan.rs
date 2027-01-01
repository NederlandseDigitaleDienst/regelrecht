//! What the rules of a migration work with: the regelwerk they read, and the
//! edits, the account and the findings they write down.

use std::ops::Range;

use serde_yaml_ng::Value;

use super::ledger::{Ledger, Path};
use super::names::Declared;
use super::source::{Edits, Node, Source};
use super::{Blocker, Dropped, Needs, OPEN_MARK, Review};

/// The `machine_readable` of one article, or of the preamble.
pub(super) struct Section<'a> {
    /// The number of the article, or `preamble`.
    pub(super) article: String,
    /// Where the section stands in the document.
    pub(super) at: Path,
    /// The key `machine_readable` itself.
    pub(super) key: &'a Node,
    pub(super) node: &'a Node,
}

impl Section<'_> {
    /// `at` as a report names it, seen from the section.
    fn field(&self, at: &Path) -> String {
        if at.is_in(&self.at) {
            at.without(self.at.steps().len()).to_string()
        } else {
            at.to_string()
        }
    }
}

pub(super) struct Plan<'a> {
    pub(super) source: &'a Source<'a>,
    pub(super) declared: &'a Declared,
    /// The `$id` of the regelwerk.
    pub(super) law: &'a str,
    pub(super) edits: Edits,
    pub(super) ledger: Ledger,
    pub(super) blockers: Vec<Blocker>,
    pub(super) dropped: Vec<Dropped>,
    pub(super) reviews: Vec<Review>,
    /// The places in the original the blockers are about: what the schema
    /// refuses there is no news.
    pub(super) blocked: Vec<Path>,
    /// The mappings an entry was taken out of, once per entry.
    removals: Vec<Range<usize>>,
    /// Variants this regelwerk now declares itself, with the full or own
    /// name of their kind.
    pub(super) own_variants: Vec<(String, String)>,
}

impl<'a> Plan<'a> {
    pub(super) fn new(source: &'a Source<'a>, declared: &'a Declared, law: &'a str) -> Self {
        Self {
            source,
            declared,
            law,
            edits: Edits::default(),
            ledger: Ledger::default(),
            blockers: Vec::new(),
            dropped: Vec::new(),
            reviews: Vec::new(),
            blocked: Vec::new(),
            removals: Vec::new(),
            own_variants: Vec::new(),
        }
    }

    /// Leave what stands at `at` to a human.
    pub(super) fn block(
        &mut self,
        section: &Section<'_>,
        at: &Path,
        needs: Needs,
        reason: impl Into<String>,
        decide: impl Into<String>,
    ) {
        self.blocked.push(at.clone());
        self.blockers.push(Blocker {
            regulation: self.law.to_string(),
            article: section.article.clone(),
            field: section.field(at),
            needs,
            // The set has to change, and then the rules have to run.
            rerun: needs == Needs::Set,
            reason: reason.into(),
            decide: decide.into(),
        });
    }

    /// Leave what stands at `at` to a human because it is written in flow
    /// style, in which the new form does not fit.
    pub(super) fn block_flow(&mut self, section: &Section<'_>, at: &Path) {
        self.block(
            section,
            at,
            Needs::Modelling,
            "it is written in flow style (`{...}` or `[...]`), which the tool does not rewrite",
            "write it in block style, each key on a line of its own, and run the migration again",
        );
        self.needs_rerun(self.blockers.len().saturating_sub(1));
    }

    /// Say of the blockers after the first `earlier` that the rules have to
    /// run again once they are settled.
    pub(super) fn needs_rerun(&mut self, earlier: usize) {
        for blocker in self.blockers.iter_mut().skip(earlier) {
            blocker.rerun = true;
        }
    }

    /// Leave `node`, at `at`, to a human where the schema accepts what stands
    /// there. A comment above it keeps the place open: see [`OPEN_MARK`].
    pub(super) fn block_marked(
        &mut self,
        section: &Section<'_>,
        node: &Node,
        at: &Path,
        reason: impl Into<String>,
        decide: &str,
    ) {
        let line = self.source.line_start(node.span.start);
        let text = self.source.text.get(line..).unwrap_or_default();
        let indent = text.len() - text.trim_start_matches(' ').len();
        self.edits.insert(
            line,
            format!(
                "{}{OPEN_MARK} {decide}{}",
                " ".repeat(indent),
                self.source.newline()
            ),
        );
        self.block(section, at, Needs::Modelling, reason, decide);
    }

    /// Ask a human to read a conversion again that keeps what was written.
    pub(super) fn review(&mut self, section: &Section<'_>, at: &Path, note: impl Into<String>) {
        self.reviews.push(Review {
            article: section.article.clone(),
            field: section.field(at),
            note: note.into(),
        });
    }

    /// Leave entry `key` of `mapping`, which stands at `at`, out on purpose.
    pub(super) fn drop_entry(
        &mut self,
        section: &Section<'_>,
        mapping: &Node,
        at: &Path,
        key: &str,
        reason: &str,
    ) {
        let Some(index) = mapping.entries().iter().position(|e| e.name() == key) else {
            return;
        };
        let Some(entry) = mapping.entries().get(index) else {
            return;
        };
        let place = at.key(key);
        // Without its last entry a mapping would become null, and two edits
        // in one mapping in flow style may touch.
        let earlier = self.removals.iter().filter(|m| **m == mapping.span).count();
        let room = mapping.entries().len() > earlier + 1 && !(mapping.is_flow() && earlier > 0);
        let removed = room && self.edits.remove_entry(self.source, mapping, index);
        if removed {
            self.removals.push(mapping.span.clone());
            self.record_drop(section, &place, entry.key.span.start..entry.end(), reason);
        } else {
            self.block(
                section,
                &place,
                Needs::Modelling,
                format!("schema v0.10.0 has no `{key}` here: {reason}"),
                if mapping.is_flow() {
                    "take the key out by hand; it stands in a mapping in flow style (`{...}`)"
                } else {
                    "take the key out by hand; it is the last one of its mapping, or shares its \
                     line with the dash of its item"
                },
            );
        }
    }

    /// Write down that what stands at `at`, the text in `range`, is left out.
    pub(super) fn record_drop(
        &mut self,
        section: &Section<'_>,
        at: &Path,
        range: Range<usize>,
        reason: &str,
    ) {
        let text = self.source.text.get(range).unwrap_or_default();
        self.dropped.push(Dropped {
            article: section.article.clone(),
            field: section.field(at),
            value: text.split_whitespace().collect::<Vec<_>>().join(" "),
            reason: reason.to_string(),
        });
        self.ledger.dropped(at.clone());
    }

    /// Write `new` for the scalar `node`, which stands at `at`.
    pub(super) fn rewrite(&mut self, node: &Node, at: &Path, new: &str) {
        self.edits.replace(node.span.clone(), new);
        self.ledger.rewritten(at.clone(), new);
    }

    /// Write `lines` for the value of `key: value`, each on a line of its own
    /// with `indent` spaces before it. Comments in the old value go above.
    pub(super) fn replace_value(
        &mut self,
        key: &Node,
        value: &Node,
        indent: usize,
        lines: &[String],
    ) {
        let range = key.span.end..self.source.line_end(value.span.end);
        let comments = self
            .source
            .comments_in(range.clone())
            .map(|c| c.text.clone());
        let text = comments
            .chain(lines.iter().cloned())
            .map(|line| self.line(indent, &line))
            .collect::<String>();
        self.edits.replace(range, format!(":{text}"));
    }

    /// A line break followed by `text` at `indent`.
    pub(super) fn line(&self, indent: usize, text: &str) -> String {
        format!("{}{}{text}", self.source.newline(), " ".repeat(indent))
    }

    /// Write down that `value` at `at` in the result has no origin.
    pub(super) fn add(&mut self, at: Path, value: impl Into<Value>) {
        self.ledger.added(at, value.into());
    }
}

/// A plain scalar, quoted where YAML would not read it back as text.
pub(super) fn quoted(value: &str) -> String {
    match serde_yaml_ng::from_str::<Value>(value) {
        Ok(Value::String(read)) if read == value && !value.contains(':') => value.to_string(),
        _ => format!("'{}'", value.replace('\'', "''")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_quoted_where_yaml_would_read_something_else() {
        for (value, written) in [
            ("verleend", "verleend"),
            ("null", "'null'"),
            ("13", "'13'"),
            ("7:11", "'7:11'"),
            ("a # b", "'a # b'"),
        ] {
            assert_eq!(quoted(value), written);
        }
    }
}
