//! Holding a run to the entries it was given.
//!
//! A windowed run is told to "process ONLY these articles and leave every
//! other article completely untouched". Until this module that was an
//! instruction and nothing more: only a window split over several agents was
//! checked, by `merge_windows` in `enrich.rs`, and a single agent could
//! rewrite an entry three windows back without anybody noticing. The gates do
//! not see it either, because they judge the window.
//!
//! The answer here is to put back, not to refuse. A run that also touched a
//! neighbour has usually done the work it was asked for, and failing it throws
//! that work away together with what it cost. So an entry outside the scope is
//! restored to what it was, the restore is reported, and the gates then judge
//! the document that is actually delivered. That order is the point: a restore
//! after the gates hands on a law no gate has seen.
//!
//! What a scope covers is the content of the entries under `articles`. The
//! keys beside it (`name`, `bwb_id`, `$schema`) are not held, and neither is
//! the order of the entries. Comments and line endings are kept where the
//! restore can work on lines and lost where it cannot; see [`hold`].

use serde::{Deserialize, Serialize};
use serde_yaml_ng::Value;

use super::reconcile::entry_span;

/// The entries a run may change, by number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteScope {
    entries: Vec<String>,
}

impl WriteScope {
    #[must_use]
    pub fn new(entries: Vec<String>) -> Self {
        Self { entries }
    }

    /// The entry numbers in scope, in the order they were given.
    #[must_use]
    pub fn entries(&self) -> &[String] {
        &self.entries
    }

    #[must_use]
    pub fn allows(&self, number: &str) -> bool {
        self.entries.iter().any(|entry| entry == number)
    }

    /// This scope with `more` entries added, for a pass that follows a writer
    /// with a wider reach than the window.
    #[must_use]
    pub fn widened(&self, more: impl IntoIterator<Item = String>) -> Self {
        let mut entries = self.entries.clone();
        for number in more {
            if !entries.contains(&number) {
                entries.push(number);
            }
        }
        Self { entries }
    }
}

/// What happened to one entry between two versions of a law.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryChange {
    /// The entry is in both versions with different content.
    Changed,
    /// Only the later version has the entry.
    Added,
    /// Only the earlier version has the entry.
    Removed,
}

/// One entry that differs between two versions of a law.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntryDiff {
    /// The entry's `number`.
    pub entry: String,
    pub change: EntryChange,
}

/// Why a law could not be held to a scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unenforceable {
    /// The version to restore from is not a law this module can read.
    BaseUnreadable,
    /// The version the run left is not a law this module can read. The schema
    /// gate reads the same file and says why.
    ResultUnreadable,
    /// Two entries carry the same number, so "the entry with this number" does
    /// not name one of them.
    DuplicateNumbers,
    /// The entries could not be put back in a way that checks out afterwards.
    Unrestorable,
}

impl std::fmt::Display for Unenforceable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::BaseUnreadable => "the law as it was before the run cannot be read",
            Self::ResultUnreadable => "the law as the run left it cannot be read",
            Self::DuplicateNumbers => "two entries of the law carry the same number",
            Self::Unrestorable => "the entries outside the scope could not be put back",
        })
    }
}

/// A law held to its scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    /// The law text to deliver. The text the run left, byte for byte, when
    /// nothing was put back.
    pub text: String,
    /// The entries that were put back, in document order.
    pub reverted: Vec<EntryDiff>,
}

/// The entries of a law by number, in document order.
fn entries(raw: &str) -> Option<Vec<(String, Value)>> {
    let doc: Value = serde_yaml_ng::from_str(raw).ok()?;
    doc.get("articles")?
        .as_sequence()?
        .iter()
        .map(|article| {
            let number = match article.get("number")? {
                Value::String(s) => s.clone(),
                other => serde_yaml_ng::to_string(other).ok()?.trim().to_string(),
            };
            Some((number, article.clone()))
        })
        .collect()
}

/// The most a kept proposal may hold. A model is a few kilobytes; past this the
/// text is something else, and it travels in a job result and a task payload.
pub const MAX_PROPOSAL_BYTES: usize = 32 * 1024;

/// The `machine_readable` each of `numbers` has in `after` and did not have in
/// `base`, as YAML, by number.
///
/// This is what a run proposed for an entry before the entry was put back. An
/// entry is left out when `after` cannot be read, when it has no
/// `machine_readable` there, when the model is the one `base` already had (the
/// run changed something else in the entry, and the model is not its work), or
/// when the model is larger than [`MAX_PROPOSAL_BYTES`].
#[must_use]
pub fn models_of(
    base: &str,
    after: &str,
    numbers: &[&str],
) -> std::collections::BTreeMap<String, String> {
    let was = entries(base).unwrap_or_default();
    entries(after)
        .unwrap_or_default()
        .into_iter()
        .filter(|(number, _)| numbers.contains(&number.as_str()))
        .filter_map(|(number, entry)| {
            let model = entry.get("machine_readable")?;
            let had = was
                .iter()
                .find(|(n, _)| n == &number)
                .and_then(|(_, entry)| entry.get("machine_readable"));
            if had == Some(model) {
                return None;
            }
            let model = serde_yaml_ng::to_string(model).ok()?;
            (model.len() <= MAX_PROPOSAL_BYTES).then_some((number, model))
        })
        .collect()
}

fn has_duplicates(entries: &[(String, Value)]) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    entries.iter().any(|(number, _)| !seen.insert(number))
}

fn diff(before: &[(String, Value)], after: &[(String, Value)]) -> Vec<EntryDiff> {
    let mut out = Vec::new();
    for (number, entry) in after {
        let change = match before.iter().find(|(was, _)| was == number) {
            None => EntryChange::Added,
            Some((_, was)) if was != entry => EntryChange::Changed,
            Some(_) => continue,
        };
        out.push(EntryDiff {
            entry: number.clone(),
            change,
        });
    }
    for (number, _) in before {
        if !after.iter().any(|(is, _)| is == number) {
            out.push(EntryDiff {
                entry: number.clone(),
                change: EntryChange::Removed,
            });
        }
    }
    out
}

/// The entries that differ between two versions of a law.
///
/// `None` when either version cannot be read as a law: the caller then learns
/// nothing it can narrow on.
#[must_use]
pub fn diff_entries(before: &str, after: &str) -> Option<Vec<EntryDiff>> {
    Some(diff(&entries(before)?, &entries(after)?))
}

/// Whether a difference is one the scope does not permit.
///
/// A changed entry is permitted inside the scope. An added or removed entry
/// never is: a run translates entries, it does not decide which ones the law
/// has.
fn out_of_scope(found: &EntryDiff, scope: &WriteScope) -> bool {
    match found.change {
        EntryChange::Changed => !scope.allows(&found.entry),
        EntryChange::Added | EntryChange::Removed => true,
    }
}

/// Put back every entry of `after` that the scope does not permit to differ
/// from `base`.
///
/// Three ways, tried in this order, and each result is checked with
/// [`is_held`] before it is used:
///
/// 1. The lines of the restored entries go into the text the run left. Every
///    other line stays as the run wrote it. Only when entries were changed,
///    not added or removed.
/// 2. The lines of the entries the run was allowed to change go into the base
///    text. The file then keeps the base's own formatting, and a run that
///    changed nothing inside its scope gets the base back byte for byte.
/// 3. The parsed document is put together and written out again. That loses
///    comments and rewraps text, which is why it comes last.
///
/// # Errors
///
/// Returns [`Unenforceable`] when either text cannot be read as a law, the
/// numbers do not identify the entries, or none of the three ways produced a
/// law that checks out. Nothing is put back then; the caller decides what a
/// run is worth whose scope could not be checked.
pub fn hold(base: &str, after: &str, scope: &WriteScope) -> Result<Held, Unenforceable> {
    let was = entries(base).ok_or(Unenforceable::BaseUnreadable)?;
    let is = entries(after).ok_or(Unenforceable::ResultUnreadable)?;
    if has_duplicates(&was) || has_duplicates(&is) {
        return Err(Unenforceable::DuplicateNumbers);
    }
    let found = diff(&was, &is);
    let (reverted, kept): (Vec<EntryDiff>, Vec<EntryDiff>) = found
        .into_iter()
        .partition(|found| out_of_scope(found, scope));
    if reverted.is_empty() {
        return Ok(Held {
            text: after.to_string(),
            reverted,
        });
    }
    let only_changed = reverted
        .iter()
        .all(|found| found.change == EntryChange::Changed);
    let text = only_changed
        .then(|| transplant(after, base, &reverted))
        .flatten()
        .filter(|candidate| is_held(candidate, after, &was, &is, scope))
        .or_else(|| {
            transplant(base, after, &kept)
                .filter(|candidate| is_held(candidate, after, &was, &is, scope))
        })
        .or_else(|| {
            rebuild(after, &was, &is, scope)
                .filter(|candidate| is_held(candidate, after, &was, &is, scope))
        })
        .ok_or(Unenforceable::Unrestorable)?;
    Ok(Held { text, reverted })
}

/// `onto` with the lines of each of `entries` replaced by that entry's lines
/// in `from`. Every other line of `onto` stays as it is.
///
/// `None` when the line range of an entry cannot be found in either text or
/// when two ranges overlap. A line range is found by its `- number:` line, and
/// a law text may hold such a line of its own; the caller checks the result
/// and falls back when this returns `None` or a text that does not check out.
///
/// The result ends its lines on `\n`, also when a text came with carriage
/// returns.
///
/// A comment between two entries belongs to the range of the entry above it.
fn transplant(onto: &str, from: &str, entries: &[EntryDiff]) -> Option<String> {
    let from_lines: Vec<String> = from.lines().map(str::to_string).collect();
    let mut lines: Vec<String> = onto.lines().map(str::to_string).collect();
    let mut spans = entries
        .iter()
        .map(|found| {
            let theirs = entry_span(&lines, &found.entry)?;
            let ours = entry_span(&from_lines, &found.entry)?;
            Some((theirs, ours))
        })
        .collect::<Option<Vec<_>>>()?;
    // Bottom up, so a replacement does not move the ranges still to come.
    spans.sort_by_key(|(theirs, _)| std::cmp::Reverse(theirs.0));
    let overlap = spans.windows(2).any(|pair| pair[1].0.1 > pair[0].0.0);
    if overlap {
        return None;
    }
    for ((start, end), (from_start, from_end)) in spans {
        let replacement = from_lines.get(from_start..from_end)?.iter().cloned();
        if end > lines.len() {
            return None;
        }
        lines.splice(start..end, replacement);
    }
    let mut out = lines.join("\n");
    if onto.ends_with('\n') {
        out.push('\n');
    }
    Some(out)
}

/// Whether `candidate` is `after` with exactly the out-of-scope entries put
/// back: nothing outside the scope differs from the base, everything inside
/// it is what the run wrote, and the keys beside `articles` are the run's.
///
/// [`transplant`] works on lines and this is what makes that safe. A file
/// whose indentation differs from the other's takes the lines badly, and the
/// result is then either not YAML or a different document; both fail here.
fn is_held(
    candidate: &str,
    after: &str,
    was: &[(String, Value)],
    is: &[(String, Value)],
    scope: &WriteScope,
) -> bool {
    let Some(now) = entries(candidate) else {
        return false;
    };
    let outside_restored = !diff(was, &now)
        .iter()
        .any(|found| out_of_scope(found, scope));
    let inside_kept = is
        .iter()
        .filter(|(number, _)| scope.allows(number))
        .all(|(number, entry)| now.iter().any(|(n, e)| n == number && e == entry));
    outside_restored
        && inside_kept
        && now.len() == was.len()
        && beside_articles(candidate) == beside_articles(after)
}

/// The document without its entries, to compare what stands beside them.
fn beside_articles(raw: &str) -> Option<Value> {
    let mut doc: Value = serde_yaml_ng::from_str(raw).ok()?;
    doc.as_mapping_mut()?.remove("articles");
    Some(doc)
}

/// Put the entries back in the parsed document and write it out again.
///
/// Correct for every difference, at the price of the file's own formatting:
/// the serialiser drops comments and rewraps text.
fn rebuild(
    after: &str,
    was: &[(String, Value)],
    is: &[(String, Value)],
    scope: &WriteScope,
) -> Option<String> {
    let mut doc: Value = serde_yaml_ng::from_str(after).ok()?;
    let held: Vec<Value> = was
        .iter()
        .map(|(number, before)| {
            is.iter()
                .find(|(n, _)| n == number && scope.allows(number))
                .map_or_else(|| before.clone(), |(_, entry)| entry.clone())
        })
        .collect();
    *doc.get_mut("articles")? = Value::Sequence(held);
    serde_yaml_ng::to_string(&doc).ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_models_of_the_named_entries_are_kept_as_yaml() {
        let law = "articles:\n  - number: '1'\n    text: Een.\n    machine_readable:\n      execution:\n        output:\n          - name: premie\n            type: amount\n  - number: '2'\n    text: Twee.\n  - number: '3'\n    text: Drie.\n    machine_readable: {}\n";

        let kept = models_of("", law, &["1", "2"]);

        // Entry 2 has no model and entry 3 was not asked for.
        assert_eq!(kept.keys().collect::<Vec<_>>(), ["1"]);
        assert_eq!(
            kept["1"],
            "execution:\n  output:\n  - name: premie\n    type: amount\n"
        );
        assert!(models_of("", "\tnot: [yaml", &["1"]).is_empty());
        // A model the entry already had is not something the run proposed.
        let retexted = law.replace("text: Een.", "text: Een, gewijzigd.");
        assert!(models_of(law, &retexted, &["1"]).is_empty());
    }

    #[test]
    fn a_model_too_large_to_keep_is_left_out() {
        let big = "x".repeat(MAX_PROPOSAL_BYTES);
        let law = format!(
            "articles:\n  - number: '1'\n    text: Een.\n    machine_readable:\n      note: {big}\n"
        );

        assert!(models_of("", &law, &["1"]).is_empty());
    }

    /// Three entries with a comment between them, so a restore that rewrites
    /// the whole file shows.
    const LAW: &str = "bwb_id: BWBR0000001
# Fictional rulework for the scope tests.
articles:
  - number: '1'
    text: De toeslag bedraagt de premie.
  # The second entry is the one the run is asked for.
  - number: '2'
    text: >-
      De premie wordt jaarlijks
      vastgesteld.
  - number: '3'
    text: Deze wet treedt in werking.
";

    fn scope(entries: &[&str]) -> WriteScope {
        WriteScope::new(entries.iter().map(|e| (*e).to_string()).collect())
    }

    fn with_machine_readable(law: &str, number: &str) -> String {
        let needle = format!("  - number: '{number}'\n");
        law.replace(
            &needle,
            &format!("{needle}    machine_readable:\n      execution: {{}}\n"),
        )
    }

    #[test]
    fn a_run_that_stayed_in_scope_keeps_its_text_byte_for_byte() {
        let after = with_machine_readable(LAW, "2");

        let held = hold(LAW, &after, &scope(&["2"])).unwrap();

        assert_eq!(held.text, after);
        assert_eq!(held.reverted, vec![]);
    }

    #[test]
    fn an_entry_changed_outside_the_scope_is_put_back_and_reported() {
        let after = with_machine_readable(&with_machine_readable(LAW, "2"), "3");

        let held = hold(LAW, &after, &scope(&["2"])).unwrap();

        assert_eq!(held.text, with_machine_readable(LAW, "2"));
        assert_eq!(
            held.reverted,
            vec![EntryDiff {
                entry: "3".to_string(),
                change: EntryChange::Changed,
            }]
        );
    }

    #[test]
    fn putting_an_entry_back_leaves_the_comments_of_the_file_alone() {
        let after = with_machine_readable(LAW, "1");

        let held = hold(LAW, &after, &scope(&["2"])).unwrap();

        assert_eq!(held.text, LAW);
    }

    #[test]
    fn an_added_entry_is_taken_out_again() {
        let after = format!("{LAW}  - number: '4'\n    text: Een verzonnen artikel.\n");

        let held = hold(LAW, &after, &scope(&["2"])).unwrap();

        assert_eq!(
            held.text, LAW,
            "a run that changed nothing in scope gets the base back, comments included"
        );
        assert_eq!(
            held.reverted,
            vec![EntryDiff {
                entry: "4".to_string(),
                change: EntryChange::Added,
            }]
        );
    }

    #[test]
    fn a_removed_entry_comes_back_even_inside_the_scope() {
        let after = LAW.replace(
            "  - number: '2'\n    text: >-\n      De premie wordt jaarlijks\n      vastgesteld.\n",
            "",
        );

        let held = hold(LAW, &after, &scope(&["2"])).unwrap();

        assert_eq!(diff_entries(LAW, &held.text), Some(vec![]));
        assert_eq!(
            held.reverted,
            vec![EntryDiff {
                entry: "2".to_string(),
                change: EntryChange::Removed,
            }]
        );
    }

    #[test]
    fn a_restore_keeps_what_the_run_wrote_inside_the_scope() {
        let after = format!(
            "{}  - number: '4'\n    text: Een verzonnen artikel.\n",
            with_machine_readable(LAW, "2")
        );

        let held = hold(LAW, &after, &scope(&["2"])).unwrap();

        assert_eq!(held.text, with_machine_readable(LAW, "2"));
    }

    #[test]
    fn a_number_line_inside_a_law_text_does_not_break_the_restore() {
        // The first line that looks like the start of entry 3 sits in the text
        // of entry 1, so the two line ranges overlap.
        let base = "articles:
  - number: '1'
    text: |-
      Zie de opsomming:
      - number: '3'
      einde.
  - number: '2'
    text: Tweede.
  - number: '3'
    text: Derde.
";
        let after = base
            .replace("einde.", "einde, herschreven.")
            .replace("Derde.", "Derde, herschreven.");

        let held = hold(base, &after, &scope(&["2"])).unwrap();

        assert_eq!(diff_entries(base, &held.text), Some(vec![]));
        assert_eq!(held.reverted.len(), 2);
    }

    #[test]
    fn a_file_with_carriage_returns_is_held_and_keeps_its_comments() {
        let base = LAW.replace('\n', "\r\n");
        let after = with_machine_readable(LAW, "3").replace('\n', "\r\n");

        let held = hold(&base, &after, &scope(&["2"])).unwrap();

        assert_eq!(held.text, LAW, "the lines end on a line feed afterwards");
    }

    /// The law as a run left it that also rewrote the comment at the top and
    /// gave each of `modelled` a model.
    fn rewritten(modelled: &[&str]) -> String {
        modelled.iter().fold(
            LAW.replace("# Fictional rulework", "# Rewritten rulework"),
            |law, number| with_machine_readable(&law, number),
        )
    }

    #[test]
    fn a_restore_leaves_every_other_line_as_the_run_wrote_it() {
        // The last entry, two entries next to each other, and two entries
        // with one between them.
        for (touched, allowed, kept) in [
            (["2", "3"], "2", vec!["2"]),
            (["2", "3"], "1", vec![]),
            (["1", "3"], "2", vec![]),
        ] {
            let held = hold(LAW, &rewritten(&touched), &scope(&[allowed])).unwrap();

            assert_eq!(held.text, rewritten(&kept), "{touched:?} under {allowed}");
            assert_eq!(held.reverted.len(), touched.len() - kept.len());
        }
    }

    #[test]
    fn a_restore_keeps_what_the_run_wrote_beside_the_entries() {
        let after =
            format!("name: Testwet\n{LAW}  - number: '4'\n    text: Een verzonnen artikel.\n");

        let held = hold(LAW, &after, &scope(&["2"])).unwrap();

        let doc: Value = serde_yaml_ng::from_str(&held.text).unwrap();
        assert_eq!(doc["name"], "Testwet");
        assert_eq!(diff_entries(LAW, &held.text), Some(vec![]));
    }

    #[test]
    fn a_candidate_checks_out_only_when_it_restores_outside_and_keeps_inside() {
        let after = with_machine_readable(&with_machine_readable(LAW, "2"), "3");
        let (was, is) = (entries(LAW).unwrap(), entries(&after).unwrap());
        let checks_out = |candidate: &str| is_held(candidate, &after, &was, &is, &scope(&["2"]));

        assert!(checks_out(&with_machine_readable(LAW, "2")));
        assert!(!checks_out(&after), "entry 3 is still the run's");
        assert!(!checks_out(LAW), "the model the run wrote for 2 is gone");
    }

    #[test]
    fn an_entry_whose_lines_cannot_be_found_is_still_put_back() {
        // `text` before `number`: the line range of the entry does not start
        // where the splice looks for it.
        let base =
            "articles:\n  - text: Eerste.\n    number: '1'\n  - text: Tweede.\n    number: '2'\n";
        let after = base.replace("Eerste.", "Herschreven.");

        let held = hold(base, &after, &scope(&["2"])).unwrap();

        assert_eq!(diff_entries(base, &held.text), Some(vec![]));
        assert_eq!(held.reverted.len(), 1);
    }

    #[test]
    fn a_file_the_run_reformatted_is_still_held() {
        // The run wrote the whole file back through a serialiser, so its
        // sequence sits at another indent than the base's and the base's
        // lines do not fit into it.
        let mut doc: Value = serde_yaml_ng::from_str(LAW).unwrap();
        for number in [0, 1] {
            doc["articles"][number]["machine_readable"] = Value::Mapping(Default::default());
        }
        let after = serde_yaml_ng::to_string(&doc).unwrap();

        let held = hold(LAW, &after, &scope(&["2"])).unwrap();

        assert_eq!(
            diff_entries(LAW, &held.text),
            Some(vec![EntryDiff {
                entry: "2".to_string(),
                change: EntryChange::Changed,
            }])
        );
        assert_eq!(beside_articles(&held.text), beside_articles(LAW));
    }

    #[test]
    fn a_law_the_run_left_unreadable_cannot_be_held() {
        let held = hold(LAW, "articles: [unclosed", &scope(&["2"]));

        assert_eq!(held, Err(Unenforceable::ResultUnreadable));
    }

    #[test]
    fn duplicate_numbers_cannot_be_held() {
        let twice = LAW.replace("number: '3'", "number: '1'");

        for (base, after) in [(LAW, twice.as_str()), (twice.as_str(), LAW)] {
            let held = hold(base, after, &scope(&["2"]));

            assert_eq!(held, Err(Unenforceable::DuplicateNumbers));
        }
    }

    #[test]
    fn a_widened_scope_allows_the_entries_added_to_it() {
        let wide = scope(&["2"]).widened(["3".to_string(), "2".to_string()]);

        assert_eq!(wide.entries(), ["2".to_string(), "3".to_string()]);
    }
}
