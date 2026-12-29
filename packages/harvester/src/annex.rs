//! Annexes (`<bijlage>`) as entries beside the articles.
//!
//! An annex whose content is articles needs nothing here: its articles are
//! harvested like any other, numbered `B2:9`. Every other annex becomes one
//! entry named after its own heading, and one more per part it is divided in.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use roxmltree::Node;

use crate::config::{sanitize_fragment, wetten_url};
use crate::fulltext::{Renderer, is_line_markup, plain_text};
use crate::registry::ReferenceCollector;
use crate::types::{Article, format_reference_definitions};
use crate::xml::{find_child, get_tag_name};

/// How many levels of headings become entries of their own.
///
/// Where an annex is split follows from its headings and never from its size:
/// otherwise a number would stand for a whole part in one version of the law
/// and for its introduction in the next.
const MAX_LEVELS: usize = 2;

/// The longest part of a heading used as a name.
const MAX_NAME_CHARS: usize = 60;

/// Attribute with the path of an element in the document, `/BijlageB/Divisie1`.
const PATH_ATTRIBUTE: &str = "bwb-ng-variabel-deel";

/// Number a heading opens with: `1. Algemeen`, `IV: Overschrijding`.
#[allow(clippy::expect_used)] // Static regex that is guaranteed to be valid
static ENUMERATOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\d+(?:\.\d+)*[a-z]?|[IVXLC]+|[A-Z])[.:)]+\s").expect("valid regex")
});

/// Kind and number a heading opens with: `Tabel 3a. Kwaliteitseisen`.
#[allow(clippy::expect_used)] // Static regex that is guaranteed to be valid
static NUMBERED_KIND: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(tabel|hoofdstuk|deel|afdeling|paragraaf|onderdeel|artikel|stap)\s+(\d+(?:\.\d+)*[a-z]?|[IVXLC]+|[A-Z])\b")
        .expect("valid regex")
});

/// The annexes of one version of a law, turned into entries.
pub(crate) struct AnnexHarvest<'a> {
    bwb_id: &'a str,
    date: &'a str,
    /// Every number in the law so far, so that none is given out twice.
    used: HashSet<String>,
    /// What did not fit the output.
    pub(crate) warnings: Vec<String>,
}

/// Part of the content of an annex.
#[derive(Clone, Copy)]
enum Item<'a, 'input> {
    /// What a part opens with, or the `<kop>` of a division that was opened up:
    /// not a place to split again.
    Opening(Node<'a, 'input>),
    Content(Node<'a, 'input>),
}

/// A stretch of an annex that becomes one entry, or is split further.
#[derive(Clone)]
struct Section<'a, 'input> {
    number: String,
    url: String,
    /// Children of the heading to print, after the ones already in `number`.
    heading: Vec<Node<'a, 'input>>,
    heading_level: &'static str,
    items: Vec<Item<'a, 'input>>,
}

impl<'a> AnnexHarvest<'a> {
    /// `articles` are the articles of the same law, whose numbers are taken.
    pub(crate) fn new<'b>(
        bwb_id: &'a str,
        date: &'a str,
        articles: impl Iterator<Item = &'b Article>,
    ) -> Self {
        Self {
            bwb_id,
            date,
            used: articles.map(|a| a.number.clone()).collect(),
            warnings: Vec::new(),
        }
    }

    /// The entries for the text of `annex` that no `<artikel>` holds.
    ///
    /// An annex that has only headings around its articles yields nothing,
    /// like the chapter headings in the body of a law.
    pub(crate) fn entries(&mut self, annex: Node<'_, '_>) -> Vec<Article> {
        let has_articles = own_descendants(annex).any(|n| get_tag_name(n) == "artikel");
        if has_articles && !has_text_beside_articles(annex) {
            return Vec::new();
        }
        let heading = find_child(annex, "kop")
            .map(|kop| {
                kop.children()
                    .flat_map(|part| match get_tag_name(part) {
                        // These two are the number; a footnote on them is not.
                        "label" | "nr" => part
                            .descendants()
                            .filter(|node| get_tag_name(*node) == "noot")
                            .collect(),
                        _ => vec![part],
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut entries = Vec::new();
        self.section(
            &Section {
                number: annex_name(annex),
                url: self.url(annex).unwrap_or_else(|| self.version_url()),
                heading,
                heading_level: "####",
                items: contents(annex),
            },
            MAX_LEVELS,
            &mut entries,
        );
        entries
    }

    /// Turn a section into entries, split at `levels` more levels of headings.
    fn section(&mut self, section: &Section<'_, '_>, levels: usize, entries: &mut Vec<Article>) {
        let (intro, parts) = self.split(section);
        // A single heading divides nothing.
        if levels == 0 || parts.len() < 2 {
            self.push(section, entries);
            return;
        }
        self.push(&intro, entries);
        for part in &parts {
            self.section(part, levels - 1, entries);
        }
    }

    fn push(&mut self, section: &Section<'_, '_>, entries: &mut Vec<Article>) {
        let (text, references) = self.render(section);
        if text.is_empty() {
            return;
        }
        let references = references.into_references();
        let definitions = format_reference_definitions(&references);
        entries.push(Article {
            number: self.unique(&section.number),
            text: if definitions.is_empty() {
                text
            } else {
                format!("{text}\n\n{definitions}")
            },
            url: section.url.clone(),
            references,
        });
    }

    /// Split a section at its highest level of headings, into the text before
    /// the first one and a part per heading. No headings, no parts.
    fn split<'x, 'input>(
        &self,
        section: &Section<'x, 'input>,
    ) -> (Section<'x, 'input>, Vec<Section<'x, 'input>>) {
        let items = open_only_division(section.items.clone());
        let level = ["divisie", "tussenkop", "table"]
            .into_iter()
            .find(|level| items.iter().any(|item| starts_part(*item, level)));
        let mut parts: Vec<Section<'x, 'input>> = Vec::new();
        let mut intro = Vec::new();
        for item in items {
            match (item, level) {
                (Item::Content(node), Some(level)) if starts_part(item, level) => {
                    parts.push(self.part(section, node));
                }
                _ => match parts.last_mut() {
                    Some(part) => part.items.push(item),
                    None => intro.push(item),
                },
            }
        }
        let intro = Section {
            items: intro,
            ..section.clone()
        };
        (intro, parts)
    }

    /// The section that opens at `node`, a division, subheading or titled table.
    fn part<'x, 'input>(
        &self,
        parent: &Section<'x, 'input>,
        node: Node<'x, 'input>,
    ) -> Section<'x, 'input> {
        let (heading, items) = match get_tag_name(node) {
            "divisie" => (
                find_child(node, "kop")
                    .map(|kop| kop.children().collect())
                    .unwrap_or_default(),
                contents(node),
            ),
            _ => (Vec::new(), vec![Item::Opening(node)]),
        };
        Section {
            number: match part_name(node) {
                name if name.is_empty() => parent.number.clone(),
                name => format!("{}, {name}", parent.number),
            },
            url: self.url(node).unwrap_or_else(|| parent.url.clone()),
            heading,
            heading_level: "#####",
            items,
        }
    }

    fn render(&mut self, section: &Section<'_, '_>) -> (String, ReferenceCollector) {
        let mut collector = ReferenceCollector::new();
        let mut renderer = Renderer::new(&mut collector);
        let mut blocks = renderer.heading(section.heading_level, section.heading.iter().copied());
        blocks.extend(renderer.take_notes());
        for item in &section.items {
            let (Item::Opening(node) | Item::Content(node)) = item;
            blocks.extend(renderer.blocks(*node));
        }
        let warnings = renderer.take_warnings();
        self.warnings.extend(
            warnings
                .into_iter()
                .map(|warning| format!("{}: {warning}", section.number)),
        );
        (blocks.join("\n\n"), collector)
    }

    /// wetten.overheid.nl anchors an element at its document path, with `_`
    /// between the steps. The path is part of the source, the anchor is not.
    fn url(&self, node: Node<'_, '_>) -> Option<String> {
        let path = node.attribute(PATH_ATTRIBUTE)?;
        let anchor = path
            .split('/')
            .map(sanitize_fragment)
            .filter(|step| !step.is_empty())
            .collect::<Vec<_>>()
            .join("_");
        (!anchor.is_empty()).then(|| format!("{}#{anchor}", self.version_url()))
    }

    fn version_url(&self) -> String {
        wetten_url(self.bwb_id, Some(self.date), None, None, None, None)
    }

    fn unique(&mut self, number: &str) -> String {
        let mut candidate = number.to_string();
        let mut count = 1;
        while !self.used.insert(candidate.clone()) {
            count += 1;
            candidate = format!("{number} ({count})");
        }
        candidate
    }
}

/// Everything in an annex or division except its own heading.
fn contents<'a, 'input>(node: Node<'a, 'input>) -> Vec<Item<'a, 'input>> {
    node.children()
        .filter(|child| {
            let has_text = child.is_text() && !child.text().unwrap_or_default().trim().is_empty();
            has_text || (child.is_element() && get_tag_name(*child) != "kop")
        })
        .map(Item::Content)
        .collect()
}

/// Open up divisions that do not divide: an annex often holds all its text in
/// a single unnumbered one.
fn open_only_division<'a, 'input>(mut items: Vec<Item<'a, 'input>>) -> Vec<Item<'a, 'input>> {
    loop {
        let mut divisions = items
            .iter()
            .enumerate()
            .filter(|(_, item)| starts_part(**item, "divisie"));
        let (Some((at, Item::Content(division))), None) = (divisions.next(), divisions.next())
        else {
            return items;
        };
        let kop = find_child(*division, "kop");
        if kop.is_some_and(|kop| find_child(kop, "nr").is_some()) {
            return items;
        }
        let opened: Vec<_> = kop
            .map(Item::Opening)
            .into_iter()
            .chain(contents(*division))
            .collect();
        items.splice(at..=at, opened);
    }
}

fn starts_part(item: Item<'_, '_>, level: &str) -> bool {
    let Item::Content(node) = item else {
        return false;
    };
    get_tag_name(node) == level && (level != "table" || find_child(node, "title").is_some())
}

/// Descendants of an annex that do not belong to an annex inside it.
fn own_descendants<'a, 'input>(annex: Node<'a, 'input>) -> impl Iterator<Item = Node<'a, 'input>> {
    annex.descendants().filter(move |node| {
        node.ancestors()
            .find(|ancestor| get_tag_name(*ancestor) == "bijlage")
            == Some(annex)
    })
}

fn has_text_beside_articles(annex: Node<'_, '_>) -> bool {
    let mut collector = ReferenceCollector::new();
    let mut renderer = Renderer::new(&mut collector);
    contents(annex).into_iter().any(|item| {
        let (Item::Opening(node) | Item::Content(node)) = item;
        renderer
            .blocks(node)
            .iter()
            .any(|block| block.starts_with('|') || !is_line_markup(block))
    })
}

/// The name of an annex as its heading gives it, `Bijlage A`, with `Bijlage` in
/// front where the heading has another word or none.
fn annex_name(annex: Node<'_, '_>) -> String {
    let part = |tag| {
        find_child(annex, "kop")
            .and_then(|kop| find_child(kop, tag))
            .map(|node| trim_number(&plain_text(node)).to_string())
            .filter(|text| !text.is_empty())
    };
    let name = match (part("label"), part("nr")) {
        (Some(label), Some(nr)) => format!("{} {nr}", capitalise(&label)),
        (Some(label), None) => capitalise(&label),
        (None, Some(nr)) => nr,
        (None, None) => annex
            .attribute("label")
            .map(|label| capitalise(trim_number(label)))
            .unwrap_or_default(),
    };
    if is_annex_number(&name) {
        name
    } else {
        format!("{ANNEX_LABEL} {name}").trim_end().to_string()
    }
}

/// The word every annex number opens with, whatever its heading says.
const ANNEX_LABEL: &str = "Bijlage";

/// Whether an entry number names an annex rather than an article.
///
/// An article in an annex (`B2:9`) is an article.
#[must_use]
pub fn is_annex_number(number: &str) -> bool {
    number
        .strip_prefix(ANNEX_LABEL)
        .is_some_and(|rest| !rest.starts_with(char::is_alphabetic))
}

/// `BIJLAGE` and `bijlage` are the same heading as `Bijlage`.
fn capitalise(label: &str) -> String {
    let lower = label.to_lowercase();
    let mut chars = lower.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

fn trim_number(text: &str) -> &str {
    text.trim().trim_end_matches(['.', ':', ',']).trim_end()
}

/// The name of a part within its annex: its number, or else its title.
fn part_name(node: Node<'_, '_>) -> String {
    let title = match get_tag_name(node) {
        "divisie" => {
            let Some(kop) = find_child(node, "kop") else {
                return String::new();
            };
            let text = |tag| find_child(kop, tag).map(plain_text).unwrap_or_default();
            let (label, nr) = (text("label").to_lowercase(), text("nr"));
            let number = format!("{label} {}", trim_number(&nr));
            if !nr.is_empty() {
                return number.trim_start().to_string();
            }
            plain_text(kop)
        }
        "table" => find_child(node, "title")
            .map(plain_text)
            .unwrap_or_default(),
        _ => plain_text(node),
    };
    if let Some(found) = NUMBERED_KIND.captures(&title) {
        return format!("{} {}", found[1].to_lowercase(), &found[2]);
    }
    if let Some(found) = ENUMERATOR.captures(&title) {
        return found[1].to_string();
    }
    shorten(&title)
}

/// The first words of a title, without quotes: a number is also used inside
/// quotes, in the selector of an annotation.
fn shorten(title: &str) -> String {
    let title = title.replace(['\'', '"'], "");
    let mut name = String::new();
    for word in trim_number(&title).split(' ') {
        if name.chars().count() + word.chars().count() > MAX_NAME_CHARS {
            return format!("{name}…");
        }
        if !name.is_empty() {
            name.push(' ');
        }
        name.push_str(word);
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;
    use roxmltree::Document;

    fn harvest(xml: &str) -> Vec<Article> {
        let xml = format!("<regeling>{xml}</regeling>");
        let doc = Document::parse(&xml).unwrap();
        let mut harvest = AnnexHarvest::new("BWBR0000001", "2025-01-01", std::iter::empty());
        doc.descendants()
            .filter(|node| get_tag_name(*node) == "bijlage")
            .flat_map(|annex| harvest.entries(annex))
            .collect()
    }

    fn numbers(entries: &[Article]) -> Vec<&str> {
        entries.iter().map(|e| e.number.as_str()).collect()
    }

    /// `count` different words, so that a lost or repeated one shows.
    fn words(prefix: &str, count: usize) -> String {
        (0..count)
            .map(|i| format!("{prefix}{i}"))
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn an_annex_is_named_after_its_heading() {
        let entries = harvest(
            "<bijlage><kop><label>Bijlage</label><nr>A.</nr><titel>Punten</titel></kop><al>Een.</al></bijlage>
             <bijlage><kop><label>BIJLAGE</label><nr>1</nr></kop><al>Twee.</al></bijlage>
             <bijlage><kop><label>Tabel</label></kop><al>Drie.</al></bijlage>
             <bijlage><kop><nr>II</nr></kop><al>Vier.</al></bijlage>
             <bijlage><kop><titel>Lijst van stoffen</titel></kop><al>Vijf.</al></bijlage>
             <bijlage><al>Zes.</al></bijlage>",
        );
        assert_eq!(
            numbers(&entries),
            [
                "Bijlage A",
                "Bijlage 1",
                "Bijlage Tabel",
                "Bijlage II",
                "Bijlage",
                "Bijlage (2)"
            ]
        );
        assert_eq!(entries[0].text, "#### Punten\n\nEen.");
        assert_eq!(entries[4].text, "#### Lijst van stoffen\n\nVijf.");
        assert!(entries.iter().all(|e| is_annex_number(&e.number)));
    }

    #[test]
    fn an_annex_named_after_an_article_is_still_an_annex() {
        let entries = harvest(
            "<bijlage><kop><label>Bijlage bij artikel 3</label></kop><al>Een.</al></bijlage>
             <bijlage><kop><label>Artikelsgewijs</label></kop><al>Twee.</al></bijlage>",
        );
        assert_eq!(
            numbers(&entries),
            ["Bijlage bij artikel 3", "Bijlage Artikelsgewijs"]
        );
        assert!(entries.iter().all(|e| is_annex_number(&e.number)));
    }

    /// The editor has the same rule in `articleLabel.ts`, whose test reads the
    /// same file.
    #[test]
    fn an_annex_is_told_from_an_article_by_its_number() {
        let numbers: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/entry-numbers.json")).unwrap();
        for (kind, expected) in [("annexes", true), ("articles", false)] {
            for number in numbers[kind].as_array().unwrap() {
                let number = number.as_str().unwrap();
                assert_eq!(is_annex_number(number), expected, "{number}");
            }
        }
    }

    #[test]
    fn a_footnote_on_the_number_and_loose_text_are_kept() {
        let entries = harvest(
            "<bijlage><kop><label>Bijlage</label><nr>A<noot><noot.nr>1</noot.nr>
             <noot.al>Zie artikel 2.</noot.al></noot></nr></kop>Los.<al>Tekst.</al></bijlage>",
        );
        assert_eq!(numbers(&entries), ["Bijlage A"]);
        assert_eq!(
            entries[0].text,
            "#### <sup>1</sup>\n\n<sup>1</sup> Zie artikel 2.\n\nLos.\n\nTekst."
        );
    }

    #[test]
    fn a_number_an_article_has_is_not_given_out_again() {
        let taken = Article {
            number: "Bijlage".to_string(),
            text: String::new(),
            url: String::new(),
            references: Vec::new(),
        };
        let doc = Document::parse("<bijlage><al>Tekst.</al></bijlage>").unwrap();
        let entries = AnnexHarvest::new("BWBR0000001", "2025-01-01", std::iter::once(&taken))
            .entries(doc.root_element());
        assert_eq!(numbers(&entries), ["Bijlage (2)"]);
    }

    #[test]
    fn the_url_anchors_the_annex_or_else_names_the_version() {
        let entries = harvest(
            r#"<bijlage bwb-ng-variabel-deel="/BijlageA"><al>Een.</al></bijlage>
               <bijlage><al>Twee.</al></bijlage>"#,
        );
        assert_eq!(
            entries[0].url,
            "https://wetten.overheid.nl/BWBR0000001/2025-01-01#BijlageA"
        );
        assert_eq!(
            entries[1].url,
            "https://wetten.overheid.nl/BWBR0000001/2025-01-01"
        );
    }

    #[test]
    fn articles_in_an_annex_stay_articles_and_other_text_is_kept() {
        let only_headings = "<bijlage><kop><label>Bijlage</label><nr>1</nr></kop>
            <hoofdstuk><kop><label>Hoofdstuk</label><nr>1</nr><titel>Algemeen</titel></kop>
            <artikel><kop><label>Artikel</label><nr>1</nr></kop><al>Artikeltekst.</al></artikel>
            </hoofdstuk></bijlage>";
        assert!(harvest(only_headings).is_empty());

        let mixed = "<bijlage><kop><label>Bijlage</label><nr>2</nr></kop><al>Losse tekst.</al>
            <artikel><kop><label>Artikel</label><nr>1</nr></kop><al>Artikeltekst.</al></artikel>
            </bijlage>";
        let entries = harvest(mixed);
        assert_eq!(numbers(&entries), ["Bijlage 2"]);
        assert_eq!(entries[0].text, "Losse tekst.");
    }

    #[test]
    fn an_annex_is_split_without_losing_or_repeating_a_word() {
        let (intro, first, deep, deeper, second, row) = (
            words("intro", 50),
            words("eerste", 400),
            words("onder", 900),
            words("dieper", 900),
            words("tweede", 900),
            words("cel", 30),
        );
        let xml = format!(
            "<bijlage><kop><label>Bijlage</label><nr>B</nr><titel>Hoofdkop</titel></kop>
             <al>{intro}</al>
             <divisie><kop><nr>1.</nr><titel>Divisiekop</titel></kop><al>{first}</al>
               <tussenkop>Alfa</tussenkop><al>{deep}</al>
               <tussenkop>Beta</tussenkop><al>{deeper}</al></divisie>
             <divisie><kop><titel>Slotkop</titel></kop><al>{second}</al>
               <table><title>Tabelkop</title><tgroup cols=\"1\"><colspec colname=\"a\"/>
               <tbody><row><entry colname=\"a\"><al>{row}</al></entry></row></tbody></tgroup></table>
             </divisie></bijlage>"
        );
        let entries = harvest(&xml);
        assert_eq!(
            numbers(&entries),
            [
                "Bijlage B",
                "Bijlage B, 1",
                "Bijlage B, 1, Alfa",
                "Bijlage B, 1, Beta",
                "Bijlage B, Slotkop"
            ]
        );

        let sorted = |text: &str| {
            let mut words: Vec<String> = text
                .split(|c: char| !c.is_alphanumeric())
                .filter(|word| !word.is_empty())
                .map(ToString::to_string)
                .collect();
            words.sort();
            words
        };
        // The label and number of a heading are in the entry number instead.
        let source = format!(
            "Hoofdkop {intro} Divisiekop {first} Alfa {deep} Beta {deeper} Slotkop {second} Tabelkop {row}"
        );
        let output: Vec<&str> = entries.iter().map(|e| e.text.as_str()).collect();
        let output = output.join(" ").replace("1.", "");
        assert_eq!(sorted(&output), sorted(&source));
    }

    #[test]
    fn a_number_means_the_same_part_however_long_the_text_is() {
        let annex = |count: usize| {
            let text = words("w", count);
            numbers(&harvest(&format!(
                "<bijlage><kop><nr>1</nr></kop><divisie><kop><nr>a</nr></kop><al>{text}</al>
                 <tussenkop>Een</tussenkop><al>{text}</al>
                 <tussenkop>Twee</tussenkop><al>{text}</al></divisie>
                 <divisie><kop><nr>b</nr></kop><al>{text}</al></divisie></bijlage>"
            )))
            .into_iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
        };
        assert_eq!(
            annex(2),
            [
                "Bijlage 1, a",
                "Bijlage 1, a, Een",
                "Bijlage 1, a, Twee",
                "Bijlage 1, b"
            ]
        );
        assert_eq!(annex(2), annex(5000));
    }

    #[test]
    fn an_annex_with_one_heading_stays_whole() {
        let xml = format!(
            "<bijlage><tussenkop>Enige kop</tussenkop><al>{}</al></bijlage>",
            words("woord", 2000)
        );
        assert_eq!(numbers(&harvest(&xml)), ["Bijlage"]);
    }
}
