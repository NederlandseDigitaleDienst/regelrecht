//! The account of a migration: what happened to every key of the original.
//!
//! The rules write down here what they convert, drop and add. [`Ledger::check`]
//! then reads the original and the migrated text again, without the rules, and
//! holds the two against the account. A key that is gone without an entry, a
//! value that changed without one, or a key that came from nowhere is a
//! mistake in a rule, and the migration then gives no result at all.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::fmt;

use serde_yaml_ng::Value;

/// One step into a document.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Step {
    Key(String),
    Index(usize),
}

/// A place in a document, from the root.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Default)]
pub(super) struct Path(Vec<Step>);

impl Path {
    pub(super) fn key(&self, key: &str) -> Self {
        self.then(Step::Key(key.to_string()))
    }

    pub(super) fn index(&self, index: usize) -> Self {
        self.then(Step::Index(index))
    }

    fn then(&self, step: Step) -> Self {
        let mut steps = self.0.clone();
        steps.push(step);
        Self(steps)
    }

    pub(super) fn steps(&self) -> &[Step] {
        &self.0
    }

    /// Whether this place is `other` or lies in it.
    pub(super) fn is_in(&self, other: &Path) -> bool {
        self.0.starts_with(&other.0)
    }

    /// The place without its first `count` steps, for a report that already
    /// names the article.
    pub(super) fn without(&self, count: usize) -> Self {
        Self(self.0.iter().skip(count).cloned().collect())
    }
}

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (position, step) in self.0.iter().enumerate() {
            match step {
                Step::Key(key) if position == 0 => write!(f, "{key}")?,
                Step::Key(key) => write!(f, ".{key}")?,
                Step::Index(index) => write!(f, "[{index}]")?,
            }
        }
        Ok(())
    }
}

/// How many keys and values of the original met which fate. Together they are
/// the whole original.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Account {
    /// Still there, as it was written.
    pub kept: usize,
    /// There under another name, in another place or in another form.
    pub converted: usize,
    /// Left out on purpose, each under a [`Dropped`](super::Dropped).
    pub dropped: usize,
}

#[derive(Debug, Default)]
pub(super) struct Ledger {
    /// From where to where, for a key or item and everything in it.
    moved: Vec<(Path, Path)>,
    /// Values written differently, with the new value.
    rewritten: Vec<(Path, Value)>,
    /// Places in the original left out with everything in them.
    dropped: Vec<Path>,
    /// Places in the migrated document that have no origin, with their value.
    added: Vec<(Path, Value)>,
}

impl Ledger {
    pub(super) fn moved(&mut self, from: Path, to: Path) {
        self.moved.push((from, to));
    }

    pub(super) fn rewritten(&mut self, at: Path, value: impl Into<Value>) {
        self.rewritten.push((at, value.into()));
    }

    pub(super) fn dropped(&mut self, at: Path) {
        self.dropped.push(at);
    }

    pub(super) fn added(&mut self, at: Path, value: Value) {
        self.added.push((at, value));
    }

    /// Where `at` in the original stands in the migrated document.
    pub(super) fn destination(&self, at: &Path) -> Path {
        self.moved
            .iter()
            .filter(|(from, _)| at.is_in(from))
            .max_by_key(|(from, _)| from.0.len())
            .map_or_else(
                || at.clone(),
                |(from, to)| {
                    let rest = at.0.iter().skip(from.0.len()).cloned();
                    Path(to.0.iter().cloned().chain(rest).collect())
                },
            )
    }

    /// Hold `original` and `migrated` against this account.
    ///
    /// # Errors
    ///
    /// Every key and value the account does not explain.
    pub(super) fn check(&self, original: &Value, migrated: &Value) -> Result<Account, Vec<String>> {
        let mut check = Check {
            ledger: self,
            migrated,
            account: Account::default(),
            reached: BTreeSet::new(),
            rewritten: BTreeSet::new(),
            unexplained: Vec::new(),
        };
        check.original(&Path::default(), original);
        check.additions(&Path::default(), migrated);
        if check.unexplained.is_empty() {
            Ok(check.account)
        } else {
            Err(check.unexplained)
        }
    }
}

/// The value at `path` in `document`.
pub(super) fn value_at<'v>(document: &'v Value, path: &Path) -> Option<&'v Value> {
    path.0.iter().try_fold(document, |value, step| match step {
        Step::Key(key) => value
            .as_mapping()?
            .iter()
            .find_map(|(k, v)| (key_name(k) == *key).then_some(v)),
        Step::Index(index) => value.as_sequence()?.get(*index),
    })
}

/// What a key is called in a path. A regelwerk may have keys that are no
/// text, such as `2024: 5` among its definitions.
fn key_name(key: &Value) -> Cow<'_, str> {
    match key {
        Value::String(text) => Cow::Borrowed(text),
        Value::Number(number) => Cow::Owned(number.to_string()),
        Value::Bool(truth) => Cow::Owned(truth.to_string()),
        Value::Null => Cow::Borrowed("null"),
        other => Cow::Owned(format!("{other:?}")),
    }
}

struct Check<'a> {
    ledger: &'a Ledger,
    migrated: &'a Value,
    account: Account,
    /// Every place of the migrated document that a key of the original
    /// stands for, with the places above it.
    reached: BTreeSet<Path>,
    /// The places among those whose whole value was compared.
    rewritten: BTreeSet<Path>,
    unexplained: Vec<String>,
}

impl Check<'_> {
    fn original(&mut self, at: &Path, value: &Value) {
        if self.ledger.dropped.contains(at) {
            self.account.dropped += count(value);
            return;
        }
        let to = self.ledger.destination(at);
        let rewritten = self
            .ledger
            .rewritten
            .iter()
            .find(|(from, _)| from == at)
            .map(|(_, new)| new);
        let found = value_at(self.migrated, &to);
        let explained = match (found, rewritten) {
            (Some(found), Some(new)) => found == new,
            (Some(found), None) => same_node(value, found),
            _ => false,
        };
        if !explained {
            self.unexplained.push(format!("{at} is not at {to}"));
            return;
        }
        if rewritten.is_some() || to != *at {
            self.account.converted += 1;
        } else {
            self.account.kept += 1;
        }
        for length in 0..=to.0.len() {
            self.reached
                .insert(Path(to.0.iter().take(length).cloned().collect()));
        }
        if rewritten.is_some() {
            self.rewritten.insert(to);
        }
        for (step, child) in children(value) {
            self.original(&at.then(step), child);
        }
    }

    /// Every place of the migrated document is reached from the original or
    /// among the additions, with the value written down for it.
    fn additions(&mut self, at: &Path, value: &Value) {
        if let Some((_, added)) = self.ledger.added.iter().find(|(path, _)| path == at) {
            if added != value {
                self.unexplained
                    .push(format!("{at} was added with another value"));
            }
            return;
        }
        if !self.reached.contains(at) {
            self.unexplained.push(format!("{at} came from nowhere"));
            return;
        }
        if self.rewritten.contains(at) {
            return;
        }
        for (step, child) in children(value) {
            self.additions(&at.then(step), child);
        }
    }
}

/// Whether `new` is `old`, leaving what is in a collection to its own places.
/// A `produces` object becomes a list of acts, so a mapping may become a list.
fn same_node(old: &Value, new: &Value) -> bool {
    match (old, new) {
        (Value::Mapping(_), Value::Mapping(_) | Value::Sequence(_)) => true,
        (Value::Sequence(_), Value::Sequence(_)) => true,
        _ => old == new,
    }
}

fn children(value: &Value) -> Vec<(Step, &Value)> {
    match value {
        Value::Mapping(entries) => entries
            .iter()
            .map(|(key, value)| (Step::Key(key_name(key).into_owned()), value))
            .collect(),
        Value::Sequence(items) => items
            .iter()
            .enumerate()
            .map(|(index, value)| (Step::Index(index), value))
            .collect(),
        _ => Vec::new(),
    }
}

fn count(value: &Value) -> usize {
    1 + children(value)
        .into_iter()
        .map(|(_, child)| count(child))
        .sum::<usize>()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn yaml(text: &str) -> Value {
        serde_yaml_ng::from_str(text).expect("the text is YAML")
    }

    fn root() -> Path {
        Path::default()
    }

    #[test]
    fn a_key_that_is_gone_without_an_entry_is_unexplained() {
        let problems = Ledger::default()
            .check(&yaml("{a: 1, b: 2}"), &yaml("{a: 1}"))
            .expect_err("b is gone");
        assert_eq!(problems, ["b is not at b"]);
    }

    #[test]
    fn a_changed_value_and_an_unannounced_key_are_unexplained() {
        let problems = Ledger::default()
            .check(&yaml("{a: 1}"), &yaml("{a: 2, c: 3}"))
            .expect_err("a changed and c is new");
        assert_eq!(problems.len(), 3, "{problems:?}");
    }

    #[test]
    fn a_dropped_or_added_place_covers_only_itself() {
        let mut ledger = Ledger::default();
        ledger.dropped(root().key("a").key("b"));
        ledger.added(root().key("d"), yaml("4"));
        let account = ledger
            .check(&yaml("{a: {b: [1, 2], c: 3}}"), &yaml("{a: {c: 3}, d: 4}"))
            .expect("all explained");
        assert_eq!(
            account,
            Account {
                kept: 3,
                converted: 0,
                dropped: 3
            }
        );
        let problems = ledger
            .check(&yaml("{a: {b: 1, c: 3}}"), &yaml("{a: {}, d: 4}"))
            .expect_err("c is gone too");
        assert_eq!(problems, ["a.c is not at a.c"]);
    }

    #[test]
    fn a_moved_place_takes_what_is_in_it_along() {
        let mut ledger = Ledger::default();
        let old = root().key("produces");
        let new = root().key("acts").index(0);
        ledger.moved(old.clone(), new.clone());
        ledger.moved(old.key("type"), new.key("kind"));
        ledger.rewritten(old.key("type"), "BESLUIT");
        let original = yaml("{produces: {type: BESCHIKKING, outputs: [x]}}");
        let account = ledger
            .check(&original, &yaml("{acts: [{kind: BESLUIT, outputs: [x]}]}"))
            .expect("all explained");
        assert_eq!(account.converted, 4);
        assert!(
            ledger
                .check(&original, &yaml("{acts: [{kind: BESLUIT, outputs: [y]}]}"))
                .is_err()
        );
    }
}
