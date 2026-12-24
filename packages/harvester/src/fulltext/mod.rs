//! Markdown for content that must survive in full: annexes and tables.
//!
//! The element registry serves articles, and leaves out what an article does
//! without: subheadings, footnotes, elements it does not know. An annex often
//! holds the rule itself, so this renderer drops only metadata and editorial
//! notes that comment on the text, and prints the text of an element it does
//! not recognise.

mod table;

use roxmltree::Node;

use crate::registry::ReferenceCollector;
use crate::registry::handlers::{UNRENDERABLE_MARKER, reference_link};
use crate::xml::{article_number, find_children, get_tag_name};

/// Elements that are not text of the regulation.
const NOT_TEXT: &[&str] = &["meta-data", "redactie", "jcis", "jci", "brondata"];

/// Elements that stand on their own line, so a container holding one is walked
/// child by child instead of read as one paragraph.
const BLOCKS: &[&str] = &[
    "al",
    "al-groep",
    "artikel",
    "bijlage",
    "divisie",
    "lid",
    "lijst",
    "li",
    "plaatje",
    "table",
    "tussenkop",
];

/// Stands where the regulation has a picture. Only a `<formule>` is known to be
/// a formula and gets [`UNRENDERABLE_MARKER`].
const IMAGE_MARKER: &str = "[afbeelding]";

/// Elements that run on in the line they stand in.
const INLINE: &[&str] = &[
    "extref",
    "formule-klein",
    "inf",
    "intref",
    "nadruk",
    "noot",
    "sub",
    "sup",
];

/// Markers that only draw a list, against markers a text can refer to.
const BULLETS: &[&str] = &["", "•", "-", "–", "—"];

/// Whether a block is a table row or a heading, which end at the line break.
#[must_use]
pub fn is_line_markup(block: &str) -> bool {
    block.starts_with('|') || block.starts_with("#### ") || is_subheading(block)
}

fn is_subheading(block: &str) -> bool {
    block.starts_with("##### ") || block.starts_with("###### ")
}

/// Put a list or lid marker in front of the first block, or on its own when
/// that block is a table, which a marker on the same line would break.
pub fn prepend_marker(blocks: &mut Vec<String>, marker: String) {
    match blocks.first_mut() {
        Some(first) if !is_line_markup(first) => *first = format!("{marker} {first}"),
        _ => blocks.insert(0, marker),
    }
}

/// The text of a heading as a name: no footnotes, no markup, single spaces.
#[must_use]
pub fn plain_text(node: Node<'_, '_>) -> String {
    fn collect(node: Node<'_, '_>, out: &mut String) {
        for child in node.children() {
            if child.is_text() {
                out.push_str(child.text().unwrap_or_default());
            } else if child.is_element()
                && get_tag_name(child) != "noot"
                && !NOT_TEXT.contains(&get_tag_name(child))
            {
                collect(child, out);
            }
        }
    }
    let mut out = String::new();
    collect(node, &mut out);
    collapse(&out)
}

/// Whether an element holds no text of the regulation, nor a note standing in
/// for it: `Vervallen`, or the address an annex is published at instead.
fn is_left_out(node: Node<'_, '_>) -> bool {
    NOT_TEXT.contains(&get_tag_name(node)) && !replaces_text(node)
}

fn replaces_text(node: Node<'_, '_>) -> bool {
    get_tag_name(node) == "redactie" && node.attribute("type") == Some("vervanging")
}

/// Whether an element holds one of `tags`, not counting its footnotes.
fn holds_any(node: Node<'_, '_>, tags: &[&str]) -> bool {
    node.children().any(|child| {
        let tag = get_tag_name(child);
        tag != "noot" && (tags.contains(&tag) || holds_any(child, tags))
    })
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Escape the characters in the source text that markdown would swallow: the
/// brackets of a link, code quotes, a pair of asterisks or tildes, and a `<`
/// that opens something like a tag.
fn escape_inline(text: &str) -> String {
    let is_pair = |c: char| text.matches(c).count() > 1;
    let (escape_stars, escape_tildes) = (is_pair('*'), is_pair('~'));
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        // A byte order mark is no text, and YAML can only hold it escaped.
        if c == '\u{feff}' {
            continue;
        }
        let escape = match c {
            '[' | ']' | '`' | '\\' => true,
            '*' => escape_stars,
            '~' => escape_tildes,
            '<' => chars
                .peek()
                .is_some_and(|next| next.is_ascii_alphabetic() || matches!(next, '/' | '!' | '?')),
            _ => false,
        };
        if escape {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Renders XML content to markdown blocks, to be joined with a blank line.
pub struct Renderer<'c> {
    collector: &'c mut ReferenceCollector,
    /// Footnotes met since the last block that could be followed by them.
    notes: Vec<String>,
    /// What did not fit the output, for the harvest to report.
    warnings: Vec<String>,
    /// Inside a heading: emphasis would only repeat what the heading does.
    in_heading: bool,
    /// Inside a table cell: a line start has no meaning there.
    in_cell: bool,
}

impl<'c> Renderer<'c> {
    /// Create a renderer that hands its cross-references to `collector`.
    pub fn new(collector: &'c mut ReferenceCollector) -> Self {
        Self {
            collector,
            notes: Vec::new(),
            warnings: Vec::new(),
            in_heading: false,
            in_cell: false,
        }
    }

    /// Render one element, followed by the footnotes it carries.
    ///
    /// A numbered `<artikel>` or a nested `<bijlage>` yields nothing: each is an
    /// entry of its own.
    pub fn blocks(&mut self, node: Node<'_, '_>) -> Vec<String> {
        let tag = get_tag_name(node);
        if is_left_out(node) {
            return Vec::new();
        }
        let mut blocks = match tag {
            "bijlage" => Vec::new(),
            "artikel" if article_number(node).is_some() => Vec::new(),
            "formule" | "formule-klein" if plain_text(node).is_empty() => {
                vec![UNRENDERABLE_MARKER.to_string()]
            }
            "al" if !holds_any(node, &["al", "lijst", "table"]) => self.paragraph(node),
            "kop" => self.heading("#####", node.children()),
            "tussenkop" => self.heading("######", std::iter::once(node)),
            "lid" => self.marked(node, "lidnr"),
            "li" => self.marked(node, "li.nr"),
            "table" => self.table(node),
            "redactie" => vec![self.inline_node(node)],
            "plaatje" | "illustratie" => self.image(node),
            _ if holds_any(node, BLOCKS) => self.content(node, ""),
            _ => self.paragraph(node),
        };
        if !self.in_cell {
            blocks.extend(self.take_notes());
        }
        blocks
    }

    /// What did not fit the output since the last call.
    pub fn take_warnings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.warnings)
    }

    /// The footnotes no block has been followed by yet.
    pub fn take_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    /// One heading of the given level from `parts`, joined with a space.
    pub fn heading<'a, 'input: 'a>(
        &mut self,
        level: &str,
        parts: impl Iterator<Item = Node<'a, 'input>>,
    ) -> Vec<String> {
        let was = std::mem::replace(&mut self.in_heading, true);
        let text = parts
            .map(|part| collapse(&self.inline_node(part)))
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        self.in_heading = was;
        if text.is_empty() {
            Vec::new()
        } else if self.in_cell {
            vec![format!("**{text}**")]
        } else {
            vec![format!("{level} {text}")]
        }
    }

    fn paragraph(&mut self, node: Node<'_, '_>) -> Vec<String> {
        let text = if node.is_text() {
            self.inline_node(node)
        } else {
            self.inline(node)
        };
        self.line(&text)
    }

    fn line(&self, text: &str) -> Vec<String> {
        let text = collapse(text);
        if text.is_empty() {
            Vec::new()
        } else if !self.in_cell && text.starts_with(['#', '>', '|']) {
            vec![format!("\\{text}")]
        } else {
            vec![text]
        }
    }

    /// The children of a container, with loose text and the inline elements
    /// around it as paragraphs between the blocks.
    fn content(&mut self, node: Node<'_, '_>, skip: &str) -> Vec<String> {
        let mut blocks = Vec::new();
        let mut run = String::new();
        for child in node.children() {
            let tag = get_tag_name(child);
            if child.is_text() || INLINE.contains(&tag) {
                run.push_str(&self.inline_node(child));
            } else if child.is_element() && tag != skip {
                blocks.extend(self.line(&std::mem::take(&mut run)));
                blocks.extend(self.blocks(child));
            }
        }
        blocks.extend(self.line(&run));
        blocks
    }

    fn marked(&mut self, node: Node<'_, '_>, marker_tag: &str) -> Vec<String> {
        let marker = find_children(node, marker_tag)
            .next()
            .map(plain_text)
            .unwrap_or_default();
        let mut blocks = self.content(node, marker_tag);
        if marker_tag == "lidnr" && marker.is_empty() {
            return blocks;
        }
        let marker = if BULLETS.contains(&marker.as_str()) {
            "-".to_string()
        } else {
            escape_inline(&marker)
        };
        prepend_marker(&mut blocks, marker);
        blocks
    }

    /// A marker for the image, with the caption beside it.
    fn image(&mut self, node: Node<'_, '_>) -> Vec<String> {
        let mut blocks = vec![IMAGE_MARKER.to_string()];
        blocks.extend(
            node.children()
                .filter(|child| child.is_element() && !child.has_tag_name("illustratie"))
                .flat_map(|child| self.paragraph(child)),
        );
        blocks
    }

    fn inline(&mut self, node: Node<'_, '_>) -> String {
        node.children()
            .map(|child| self.inline_node(child))
            .collect()
    }

    fn inline_node(&mut self, node: Node<'_, '_>) -> String {
        if node.is_text() {
            return escape_inline(node.text().unwrap_or_default());
        }
        let tag = get_tag_name(node);
        if !node.is_element() || is_left_out(node) {
            return String::new();
        }
        if tag == "noot" {
            return self.note(node);
        }
        if matches!(tag, "formule" | "formule-klein") && plain_text(node).is_empty() {
            return UNRENDERABLE_MARKER.to_string();
        }
        let text = self.inline(node);
        let has_text = !text.trim().is_empty();
        match tag {
            // The way wetten.overheid.nl shows an editorial note.
            "redactie" if has_text => format!("[Red: {}]", collapse(&text)),
            "nadruk" if has_text && !self.in_heading && reads_as_emphasis(&text, node) => {
                let mark = match node.attribute("type") {
                    Some("vet") => "**",
                    Some("vetcur") => "***",
                    _ => "*",
                };
                within_edges(&text, |inner| format!("{mark}{inner}{mark}"))
            }
            "extref" | "intref" if has_text && has_target(node) => within_edges(&text, |label| {
                reference_link(&collapse(label), node, Some(self.collector))
            }),
            "sup" if has_text => format!("<sup>{}</sup>", text.trim()),
            "sub" | "inf" if has_text => format!("<sub>{}</sub>", text.trim()),
            "plaatje" | "illustratie" if !has_text => IMAGE_MARKER.to_string(),
            _ => text,
        }
    }

    fn note(&mut self, node: Node<'_, '_>) -> String {
        let number = find_children(node, "noot.nr")
            .next()
            .map(plain_text)
            .unwrap_or_default();
        let was = std::mem::replace(&mut self.in_heading, false);
        let was_in_cell = std::mem::replace(&mut self.in_cell, true);
        let text = node
            .children()
            .filter(|child| get_tag_name(*child) != "noot.nr")
            .flat_map(|child| self.blocks(child))
            .collect::<Vec<_>>()
            .join(" ");
        self.in_heading = was;
        self.in_cell = was_in_cell;
        if number.is_empty() {
            return format!(" ({text})");
        }
        let mark = format!("<sup>{number}</sup>");
        self.notes.push(format!("{mark} {text}"));
        mark
    }
}

/// Whether a reference says where it points. The source has references with
/// the word `onbekend` as their target.
fn has_target(node: Node<'_, '_>) -> bool {
    let target = node.attribute("doc").unwrap_or_default().to_lowercase();
    target.contains("bwb") || target.starts_with("http://") || target.starts_with("https://")
}

/// Whether markdown reads asterisks around `text` as emphasis. In
/// `*beta-*benzoyl`, and between two emphasised words without a space, they
/// stay asterisks.
fn reads_as_emphasis(text: &str, node: Node<'_, '_>) -> bool {
    let fits = |own: Option<char>, sibling: Option<Node<'_, '_>>, beside: Option<char>| {
        let (Some(own), Some(sibling), Some(beside)) = (own, sibling, beside) else {
            return true;
        };
        own.is_whitespace()
            || beside.is_whitespace()
            || !(sibling.has_tag_name("nadruk")
                || beside.is_alphanumeric() && !own.is_alphanumeric())
    };
    let raw = |sibling: Option<Node<'_, '_>>| -> String {
        sibling
            .into_iter()
            .flat_map(|sibling| sibling.descendants())
            .filter(Node::is_text)
            .filter_map(|text| text.text())
            .collect()
    };
    let (before, after) = (node.prev_sibling(), node.next_sibling());
    fits(text.chars().next(), before, raw(before).chars().next_back())
        && fits(text.chars().next_back(), after, raw(after).chars().next())
}

/// Mark up text with `markup`, keeping the spaces at its edges outside.
fn within_edges(text: &str, markup: impl FnOnce(&str) -> String) -> String {
    let inner = text.trim();
    let start = text.len() - text.trim_start().len();
    let (before, after) = (&text[..start], &text[start + inner.len()..]);
    format!("{before}{}{after}", markup(inner))
}

#[cfg(test)]
mod tests {
    use super::*;
    use roxmltree::Document;

    fn render(xml: &str) -> Vec<String> {
        let doc = Document::parse(xml).unwrap();
        Renderer::new(&mut ReferenceCollector::new()).blocks(doc.root_element())
    }

    #[test]
    fn a_footnote_follows_the_paragraph_that_refers_to_it() {
        assert_eq!(
            render(
                "<al>De norm<noot><noot.nr>1</noot.nr><noot.al>Zie de toelichting.</noot.al></noot> geldt.</al>"
            ),
            [
                "De norm<sup>1</sup> geldt.",
                "<sup>1</sup> Zie de toelichting."
            ]
        );
    }

    #[test]
    fn a_superscript_does_not_run_into_the_value_before_it() {
        assert_eq!(
            render("<al>0,2<sup>1</sup> mg/m<sup>2</sup> CO<inf>2</inf></al>"),
            ["0,2<sup>1</sup> mg/m<sup>2</sup> CO<sub>2</sub>"]
        );
    }

    #[test]
    fn emphasis_keeps_the_spaces_at_its_edges() {
        assert_eq!(
            render(r#"<al>een<nadruk type="vet"> vette </nadruk>regel</al>"#),
            ["een **vette** regel"]
        );
    }

    #[test]
    fn a_substance_name_with_brackets_is_no_link() {
        assert_eq!(
            render("<al>[1-(5-Fluoropentyl)-1H-indol-3-yl](naphthaleen-1-yl)methanon `x`</al>"),
            [r"\[1-(5-Fluoropentyl)-1H-indol-3-yl\](naphthaleen-1-yl)methanon \`x\`"]
        );
    }

    #[test]
    fn a_formula_and_an_image_have_their_own_marker() {
        assert_eq!(
            render(
                "<al>A <formule><plaatje><illustratie/></plaatje></formule> B <illustratie/></al>"
            ),
            ["A [formule niet in tekst beschikbaar] B [afbeelding]"]
        );
        assert_eq!(
            render("<formule><plaatje><illustratie/></plaatje></formule>"),
            ["[formule niet in tekst beschikbaar]"]
        );
    }

    #[test]
    fn a_reference_keeps_the_space_beside_it_and_needs_a_target() {
        assert_eq!(
            render(
                r#"<al>de<extref doc="https://example.org/a"> regels</extref> van <intref doc="onbekend">toen</intref></al>"#
            ),
            ["de [regels](https://example.org/a) van toen"]
        );
    }

    #[test]
    fn emphasis_markdown_would_not_read_is_left_out() {
        assert_eq!(
            render(
                "<al><nadruk>beta-</nadruk>benzoyl, <nadruk>a</nadruk><nadruk type=\"vet\">b</nadruk>, <nadruk>N</nadruk>-fenyl (<nadruk>c.</nadruk>)</al>"
            ),
            ["beta-benzoyl, ab, *N*-fenyl (*c.*)"]
        );
    }

    #[test]
    fn an_article_without_a_number_is_text_here() {
        let xml = "<divisie><artikel><kop><label>Artikel</label><titel>Slot</titel></kop><al>Een.</al></artikel>\
                   <artikel><kop><nr>2</nr></kop><al>Twee.</al></artikel></divisie>";
        assert_eq!(render(xml), ["##### Artikel Slot", "Een."]);
    }

    #[test]
    fn text_markdown_would_swallow_is_escaped() {
        assert_eq!(
            render("<al>product*1, product*2 en &lt;b&gt; bij &lt; 5</al>"),
            [r"product\*1, product\*2 en \<b> bij < 5"]
        );
        assert_eq!(render("<al># niet gemeten</al>"), [r"\# niet gemeten"]);
        assert_eq!(render("<al>\u{feff}Stop</al>"), ["Stop"]);
    }

    #[test]
    fn a_list_keeps_its_markers_and_what_stands_in_an_item() {
        assert_eq!(
            render(
                "<lijst><li><li.nr>a.</li.nr><al>eerste</al><lijst><li><li.nr>•</li.nr><al>punt</al></li></lijst></li>\
                 <li><li.nr>b.</li.nr><onbekend>tweede</onbekend></li></lijst>"
            ),
            ["a. eerste", "- punt", "b. tweede"]
        );
    }

    #[test]
    fn loose_text_between_elements_is_kept() {
        assert_eq!(
            render("<li><li.nr>b.</li.nr>alleen <nadruk>los</nadruk><al>alinea</al>na</li>"),
            ["b. alleen *los*", "alinea", "na"]
        );
        assert_eq!(
            render("<al>Eerst:<lijst><li><li.nr>a.</li.nr><al>een</al></li></lijst></al>"),
            ["Eerst:", "a. een"]
        );
    }

    #[test]
    fn blocks_deeper_in_an_unknown_element_are_not_glued_together() {
        assert_eq!(
            render(
                "<onbekend><item><term>stof</term><uitleg><al>een</al><al>twee</al></uitleg></item></onbekend>"
            ),
            ["stof", "een", "twee"]
        );
        assert_eq!(
            render(
                "<al>x<noot><noot.nr>1</noot.nr><lijst><li><li.nr>a.</li.nr><al>een</al></li>\
                 <li><li.nr>b.</li.nr><al>twee</al></li></lijst></noot></al>"
            ),
            ["x<sup>1</sup>", "<sup>1</sup> a. een b. twee"]
        );
    }

    #[test]
    fn a_table_in_a_list_item_stands_apart_from_the_marker() {
        let blocks = render(
            "<li><li.nr>a.</li.nr><table><tgroup><tbody><row><entry><al>x</al></entry></row></tbody></tgroup></table></li>",
        );
        assert_eq!(blocks[0], "a.");
        assert!(blocks[1].starts_with('|'), "{blocks:?}");
    }

    #[test]
    fn an_image_keeps_its_marker_and_its_caption() {
        assert_eq!(
            render("<plaatje><illustratie/><bijschrift>Stroomschema</bijschrift></plaatje>"),
            ["[afbeelding]", "Stroomschema"]
        );
    }

    #[test]
    fn an_editorial_note_stays_only_where_it_replaces_the_text() {
        assert!(
            render(r#"<al><redactie type="toelichting">Gewijzigd.</redactie></al>"#).is_empty()
        );
        assert_eq!(
            render(r#"<al><redactie type="vervanging">Vervallen</redactie></al>"#),
            ["[Red: Vervallen]"]
        );
    }
}
