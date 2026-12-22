//! Which annexes of its own law an article names.

use std::collections::HashSet;
use std::sync::LazyLock;

use regelrecht_harvester::is_annex_number;
use regex::Regex;

/// `[label][ref1]` and `[label](url)`, for their label.
#[allow(clippy::expect_used)] // Static regex that is guaranteed to be valid
static LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[([^\]]*)\](?:\[[^\]]*\]|\([^)]*\))").expect("valid regex"));

#[allow(clippy::expect_used)] // Static regex that is guaranteed to be valid
static ANNEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bbijlagen?\b").expect("valid regex"));

/// The number of an annex in running text: `2a`, `IIa`, `b`, `h1`.
#[allow(clippy::expect_used)] // Static regex that is guaranteed to be valid
static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^ (?:bijlagen? )?(\d+[a-z]*(?:[./-]\d*[a-z]?)*\d|\d+[a-z]*|[ivxlc]+[a-z]{0,2}|[a-z]\d*)\b")
        .expect("valid regex")
});

#[allow(clippy::expect_used)] // Static regex that is guaranteed to be valid
static NEXT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:,? (?:en/of|en|of|dan wel)|,)").expect("valid regex"));

/// The annex entries among `numbers` whose annex `text` names, in the order of
/// `numbers`.
///
/// Reads `bijlage A` and `bijlagen A, B en D`. A mention without a number
/// (`de bijlage`) is one of every annex that has none: the second of those is
/// numbered `Bijlage (2)`, which no text says.
pub(super) fn annexes_named<'a>(numbers: &[&'a str], text: &str) -> Vec<&'a str> {
    let annexes: Vec<(&str, String)> = numbers
        .iter()
        .filter(|number| is_annex_number(number))
        .map(|number| (*number, annex_id(number)))
        .collect();
    if annexes.is_empty() {
        return Vec::new();
    }
    let mut ids: Vec<&str> = annexes.iter().map(|(_, id)| id.as_str()).collect();
    ids.dedup();
    let text = LINK.replace_all(text, "$1").to_lowercase();
    // On one line: a mention can wrap, or hold a non-breaking space.
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let named = named_ids(&ids, &text);
    annexes
        .iter()
        .filter(|(_, id)| named.contains(id.as_str()))
        .map(|(number, _)| *number)
        .collect()
}

/// `Bijlage B, tabel 1` is a part of annex `b`, `Bijlage (2)` has no number.
fn annex_id(number: &str) -> String {
    number
        .split([',', '('])
        .next()
        .unwrap_or_default()
        .trim_start_matches("Bijlage")
        .trim()
        .to_lowercase()
}

fn named_ids<'a>(ids: &[&'a str], text: &str) -> HashSet<&'a str> {
    // An annex with a heading of its own, `Bijlage Lijst I`, goes by that. The space
    // tells it from a number: `via` is a word, and `hoofdstuk iii` no annex.
    let mut named: HashSet<&str> = ids
        .iter()
        .filter(|id| id.contains(' ') && contains(text, id))
        .copied()
        .collect();
    for mention in ANNEX.find_iter(text) {
        let mut rest = &text[mention.end()..];
        let mut is_first = true;
        while let Some(found) = NUMBER.captures(rest) {
            named.extend(ids.iter().find(|id| **id == &found[1]).copied());
            is_first = false;
            rest = &rest[found[0].len()..];
            let Some(next) = NEXT.find(rest) else {
                break;
            };
            rest = &rest[next.end()..];
        }
        if is_first {
            named.extend(ids.iter().find(|id| id.is_empty()).copied());
        }
    }
    named
}

/// Whether `text` holds `phrase` as whole words.
fn contains(text: &str, phrase: &str) -> bool {
    text.match_indices(phrase).any(|(at, _)| {
        !text[..at].ends_with(char::is_alphanumeric)
            && !text[at + phrase.len()..].starts_with(char::is_alphanumeric)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named<'a>(numbers: &[&'a str], text: &str) -> Vec<&'a str> {
        annexes_named(numbers, text)
    }

    #[test]
    fn a_mention_finds_every_part_of_the_annex() {
        let law = ["1", "Bijlage A", "Bijlage B, tabel 1", "Bijlage B, tabel 2"];
        assert_eq!(
            named(
                &law,
                "De punten staan in [bijlage B](https://example.org/x)."
            ),
            ["Bijlage B, tabel 1", "Bijlage B, tabel 2"]
        );
        assert_eq!(named(&law, "Zie bijlage\u{a0}A."), ["Bijlage A"]);
        assert_eq!(named(&law, "Zie bijlage\nA."), ["Bijlage A"]);
        assert!(named(&law, "Zie bijlage BB, artikel 1 en de bijlage.").is_empty());
    }

    #[test]
    fn a_list_names_each_annex_in_it() {
        let law = ["Bijlage I", "Bijlage II", "Bijlage III", "Bijlage IV"];
        assert_eq!(
            named(&law, "De bijlagen I, II, en [IV][ref2] gelden."),
            ["Bijlage I", "Bijlage II", "Bijlage IV"]
        );
        assert_eq!(
            named(&law, "bijlage I of bijlage III, en dat geldt ook"),
            ["Bijlage I", "Bijlage III"]
        );
    }

    #[test]
    fn a_roman_number_without_the_word_annex_names_none() {
        let law = ["Bijlage III", "Bijlage VIA"];
        assert!(named(&law, "Aanvragen via het loket, zie Hoofdstuk III.").is_empty());
        assert_eq!(named(&law, "Zie bijlage VIA."), ["Bijlage VIA"]);
    }

    #[test]
    fn a_mention_without_a_number_is_one_of_every_annex_without_one() {
        let law = ["1", "Bijlage", "Bijlage (2)"];
        assert_eq!(
            named(&law, "Zie de bijlage bij deze wet."),
            ["Bijlage", "Bijlage (2)"]
        );
        assert!(named(&law, "Zie bijlage 2 bij het besluit.").is_empty());
        assert!(named(&law, "Zie bijlage A.").is_empty());
    }

    #[test]
    fn an_annex_with_a_heading_of_its_own_goes_by_that() {
        let law = ["Bijlage Lijst I", "Bijlage Lijst Ia", "Bijlage Lijst II"];
        assert_eq!(
            named(&law, "Middelen op lijst I of lijst II."),
            ["Bijlage Lijst I", "Bijlage Lijst II"]
        );
        assert_eq!(named(&law, "Middelen op lijst Ia."), ["Bijlage Lijst Ia"]);
    }
}
