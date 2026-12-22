//! CALS tables as GitHub-flavoured markdown.

use std::collections::HashMap;

use roxmltree::Node;

use super::Renderer;
use crate::xml::{find_child, find_children, get_tag_name};

/// The longest value, in characters, that is repeated in every cell a merged
/// cell covers. A longer one is a description, and the covered cells point at
/// it. Over 115 regulations repeating everything adds a million characters;
/// this limit adds a sixth of that and leaves 780 pointers.
const MAX_REPEATED: usize = 200;

const SEE_ABOVE: &str = "[zie cel hierboven]";
const SEE_LEFT: &str = "[zie cel links]";

/// The columns a `<tgroup>` declares.
struct Columns<'a> {
    names: HashMap<&'a str, usize>,
    /// What each `<spanspec>` stands for.
    spans: HashMap<&'a str, Node<'a, 'a>>,
    count: usize,
    is_declared: bool,
}

/// A merged cell that still covers rows below the one it started in.
struct Carry {
    rows_left: usize,
    text: String,
}

/// Where the text of a cell comes from.
#[derive(Clone, Copy, PartialEq)]
enum Origin {
    Empty,
    /// A merged cell in a row above.
    Above,
    /// An entry of this row that starts in another column.
    Beside,
    /// An entry of this row that starts here.
    Here,
}

#[derive(Clone)]
struct Cell {
    text: String,
    origin: Origin,
}

impl Cell {
    const EMPTY: Self = Self {
        text: String::new(),
        origin: Origin::Empty,
    };
}

/// One table row with every column filled in.
struct Row {
    cells: Vec<Cell>,
    /// The row is a single cell across the whole table.
    full_width: bool,
}

impl<'a> Columns<'a> {
    fn of(group: Node<'a, 'a>) -> Self {
        let mut names = HashMap::new();
        let mut next = 0;
        for spec in find_children(group, "colspec") {
            let at =
                number(spec, "colnum").map_or(next, |number| next.max(number.saturating_sub(1)));
            if let Some(name) = spec.attribute("colname") {
                names.insert(name, at);
            }
            next = at + 1;
        }
        let declared = number(group, "cols").unwrap_or(0).max(next);
        Self {
            names,
            spans: find_children(group, "spanspec")
                .filter_map(|span| Some((span.attribute("spanname")?, span)))
                .collect(),
            count: if declared > 0 {
                declared
            } else {
                longest_row(group)
            },
            is_declared: declared > 0,
        }
    }

    /// The first and last column an entry names itself. A `<spanspec>` names
    /// its columns with the attributes an entry has.
    fn named_by(&self, entry: Node<'_, '_>) -> (Option<usize>, Option<usize>) {
        let span = entry
            .attribute("spanname")
            .and_then(|name| self.spans.get(name));
        let column = |attribute: &str| {
            let name = entry
                .attribute(attribute)
                .or_else(|| span?.attribute(attribute))?;
            self.names.get(name).copied()
        };
        let start = column("namest").or_else(|| column("colname"));
        (start, column("nameend"))
    }
}

impl Renderer<'_> {
    /// Render a table to its title and one markdown table per `<tgroup>`.
    pub(super) fn table(&mut self, node: Node<'_, '_>) -> Vec<String> {
        let mut blocks = Vec::new();
        for child in node.children().filter(Node::is_element) {
            match get_tag_name(child) {
                "tgroup" => blocks.extend(self.table_group(child)),
                "title" => blocks.extend(self.bold(child)),
                _ => blocks.extend(self.blocks(child)),
            }
        }
        blocks
    }

    /// A line in bold: a table title is no heading in an article.
    fn bold(&mut self, node: Node<'_, '_>) -> Vec<String> {
        let was = std::mem::replace(&mut self.in_cell, true);
        let blocks = self.heading("", std::iter::once(node));
        self.in_cell = was;
        blocks
    }

    fn table_group(&mut self, group: Node<'_, '_>) -> Vec<String> {
        let columns = Columns::of(group);
        let mut head = find_child(group, "thead")
            .map(|section| self.rows(section, &columns))
            .unwrap_or_default();
        let body: Vec<Row> = ["tbody", "tfoot"]
            .into_iter()
            .filter_map(|tag| find_child(group, tag))
            .flat_map(|section| self.rows(section, &columns))
            .collect();

        let lengths = || head.iter().chain(&body).map(|row| row.cells.len());
        let width = lengths().max().unwrap_or(columns.count);
        let too_wide = lengths().filter(|length| *length > columns.count).count();
        if columns.is_declared && too_wide > 0 {
            self.warnings.push(format!(
                "table with {} columns has {too_wide} rows that are wider",
                columns.count
            ));
        }

        // A header row across the whole table is a caption of the table.
        let captions = head.iter().take_while(|row| row.full_width).count();
        let mut blocks: Vec<String> = head
            .drain(..captions)
            .filter_map(|row| row.cells.into_iter().next())
            .filter(|cell| !cell.text.is_empty())
            .map(|cell| format!("**{}**", cell.text.trim_matches('*')))
            .collect();

        let mut lines = vec![
            line(
                merged_header(&head, width).iter().map(String::as_str),
                width,
            ),
            format!("|{}", " --- |".repeat(width)),
        ];
        lines.extend(
            body.iter()
                .map(|row| line(row.cells.iter().map(|cell| cell.text.as_str()), width)),
        );
        blocks.push(lines.join("\n"));
        blocks
    }

    /// The rows of one table section, with merged cells written out.
    fn rows(&mut self, section: Node<'_, '_>, columns: &Columns<'_>) -> Vec<Row> {
        let mut carried: Vec<Option<Carry>> = Vec::new();
        find_children(section, "row")
            .map(|row| self.row(row, columns, &mut carried))
            .collect()
    }

    fn row(
        &mut self,
        row: Node<'_, '_>,
        columns: &Columns<'_>,
        carried: &mut Vec<Option<Carry>>,
    ) -> Row {
        let mut cells = vec![Cell::EMPTY; columns.count.max(carried.len())];
        for (cell, carry) in cells.iter_mut().zip(carried.iter_mut()) {
            if let Some(merged) = carry {
                cell.text = repeated(&merged.text, SEE_ABOVE);
                cell.origin = Origin::Above;
                merged.rows_left -= 1;
                if merged.rows_left == 0 {
                    *carry = None;
                }
            }
        }

        let mut next = 0;
        let mut full_width = false;
        for entry in row.children().filter(Node::is_element) {
            let text = self.cell(entry);
            // The column an entry names is its column, also where a merged cell
            // claims to reach. Only an entry that names none takes
            // the next free one.
            let (named, last) = columns.named_by(entry);
            let start = named.unwrap_or_else(|| {
                let is_free = |at: &usize| cells.get(*at).is_none_or(|c| c.origin == Origin::Empty);
                (next..).find(is_free).unwrap_or(next)
            });
            let end = last.unwrap_or(start).max(start);
            if cells.len() <= end {
                cells.resize(end + 1, Cell::EMPTY);
            }
            full_width =
                columns.count > 1 && start == 0 && end + 1 >= columns.count && !text.is_empty();
            let rows_below = number(entry, "morerows").unwrap_or(0);

            for (at, cell) in cells.iter_mut().enumerate().take(end + 1).skip(start) {
                let starts_here = at == start;
                if cell.origin == Origin::Here && !cell.text.is_empty() {
                    if !starts_here {
                        continue;
                    }
                    self.warnings.push(format!(
                        "table has two cells in one row for column {}",
                        at + 1
                    ));
                    if !text.is_empty() {
                        cell.text = format!("{}<br>{text}", cell.text);
                    }
                } else {
                    cell.text = match at {
                        _ if starts_here => text.clone(),
                        _ if full_width => String::new(),
                        _ => repeated(&text, SEE_LEFT),
                    };
                }
                if cell.origin == Origin::Beside
                    && let Some(carry) = carried.get_mut(at)
                {
                    *carry = None;
                }
                cell.origin = if starts_here {
                    Origin::Here
                } else {
                    Origin::Beside
                };
                if rows_below > 0 {
                    if carried.len() <= at {
                        carried.resize_with(at + 1, || None);
                    }
                    carried[at] = Some(Carry {
                        rows_left: rows_below,
                        text: text.clone(),
                    });
                }
            }
            next = end + 1;
        }
        Row { cells, full_width }
    }

    /// The content of one cell on a single line.
    fn cell(&mut self, entry: Node<'_, '_>) -> String {
        let was = std::mem::replace(&mut self.in_cell, true);
        let blocks = self.content(entry, "");
        self.in_cell = was;
        blocks
            .join("<br>")
            .replace('\n', "<br>")
            .replace('|', r"\|")
    }
}

fn repeated(text: &str, pointer: &str) -> String {
    if text.chars().count() > MAX_REPEATED {
        pointer.to_string()
    } else {
        text.to_string()
    }
}

fn number(node: Node<'_, '_>, attribute: &str) -> Option<usize> {
    node.attribute(attribute)?.trim().parse().ok()
}

fn longest_row(group: Node<'_, '_>) -> usize {
    group
        .descendants()
        .filter(|node| get_tag_name(*node) == "row")
        .map(|row| row.children().filter(Node::is_element).count())
        .max()
        .unwrap_or(0)
        .max(1)
}

/// Markdown has one header row, so a column gets its header texts below each
/// other. Without a header the row stays empty: which row of the body would
/// serve as one is not something the source says.
fn merged_header(head: &[Row], width: usize) -> Vec<String> {
    (0..width)
        .map(|column| {
            let mut levels: Vec<&str> = head
                .iter()
                .filter_map(|row| row.cells.get(column))
                .filter(|cell| cell.origin != Origin::Above && !cell.text.is_empty())
                .map(|cell| cell.text.as_str())
                .collect();
            levels.dedup();
            levels.join("<br>")
        })
        .collect()
}

fn line<'t>(cells: impl Iterator<Item = &'t str>, width: usize) -> String {
    let mut out = String::from("|");
    for cell in cells.chain(std::iter::repeat("")).take(width) {
        out.push(' ');
        out.push_str(cell);
        out.push_str(" |");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::Renderer;
    use crate::registry::ReferenceCollector;
    use roxmltree::Document;

    const COLUMNS: &str = r#"<colspec colname="a"/><colspec colname="b"/><colspec colname="c"/>"#;

    fn render(sections: &str) -> Vec<String> {
        let xml = format!(r#"<table><tgroup cols="3">{COLUMNS}{sections}</tgroup></table>"#);
        let doc = Document::parse(&xml).unwrap();
        Renderer::new(&mut ReferenceCollector::new()).blocks(doc.root_element())
    }

    fn entry(attributes: &str, text: &str) -> String {
        format!("<entry {attributes}><al>{text}</al></entry>")
    }

    #[test]
    fn a_header_of_two_rows_becomes_one() {
        let table = render(&format!(
            "<thead><row>{}{}</row><row>{}{}</row></thead><tbody><row>{}{}{}</row></tbody>",
            entry(r#"colname="a" morerows="1""#, "Stof"),
            entry(r#"namest="b" nameend="c""#, "Grenswaarde"),
            entry(r#"colname="b""#, "wonen"),
            entry(r#"colname="c""#, "industrie"),
            entry("", "lood"),
            entry("", "210"),
            entry("", "530"),
        ));
        assert_eq!(
            table,
            [
                "| Stof | Grenswaarde<br>wonen | Grenswaarde<br>industrie |\n\
              | --- | --- | --- |\n\
              | lood | 210 | 530 |"
            ]
        );
    }

    #[test]
    fn a_merged_value_is_repeated_in_every_cell_it_covers() {
        let table = render(&format!(
            "<tbody><row>{}{}{}</row><row>{}</row></tbody>",
            entry(r#"colname="a" morerows="1""#, "zink"),
            entry(r#"colname="b""#, "1"),
            entry(r#"colname="c""#, "2"),
            entry(r#"namest="b" nameend="c""#, "3"),
        ));
        assert_eq!(
            table,
            ["|  |  |  |\n| --- | --- | --- |\n| zink | 1 | 2 |\n| zink | 3 | 3 |"]
        );
    }

    #[test]
    fn the_column_an_entry_names_wins_over_a_merged_cell() {
        let table = render(&format!(
            "<tbody><row>{}{}{}</row><row>{}{}{}</row><row>{}{}</row></tbody>",
            entry(r#"colname="a""#, "middel"),
            entry(r#"colname="b" morerows="2""#, "0,50"),
            entry(r#"colname="c""#, "stuk"),
            entry(r#"colname="a""#, "ander"),
            entry(r#"colname="b""#, "0,75"),
            entry(r#"colname="c""#, "gram"),
            entry("", "derde"),
            entry("", "liter"),
        ));
        assert!(
            table[0].ends_with(
                "\n| middel | 0,50 | stuk |\n| ander | 0,75 | gram |\n| derde | 0,50 | liter |"
            ),
            "{}",
            table[0]
        );
    }

    #[test]
    fn the_column_an_entry_names_wins_over_a_cell_that_spans_it() {
        let table = render(&format!(
            "<tbody><row>{}{}{}</row></tbody>",
            entry(r#"namest="a" nameend="b""#, "middel"),
            entry(r#"colname="b""#, "0,50"),
            entry(r#"colname="c""#, "stuk"),
        ));
        assert!(
            table[0].ends_with("\n| middel | 0,50 | stuk |"),
            "{}",
            table[0]
        );
    }

    #[test]
    fn a_table_that_contradicts_its_columns_is_reported_and_keeps_its_text() {
        let xml = format!(
            r#"<table><tgroup cols="2"><colspec colname="a"/><colspec colname="b"/><tbody>
               <row>{0}{0}{0}</row><row>{1}{1}</row></tbody></tgroup></table>"#,
            entry("", "x"),
            entry(r#"colname="b""#, "y"),
        );
        let doc = Document::parse(&xml).unwrap();
        let mut collector = ReferenceCollector::new();
        let mut renderer = Renderer::new(&mut collector);
        let table = renderer.blocks(doc.root_element());
        assert!(
            table[0].ends_with("\n| x | x | x |\n|  | y<br>y |  |"),
            "{}",
            table[0]
        );
        assert_eq!(
            renderer.take_warnings(),
            [
                "table has two cells in one row for column 2",
                "table with 2 columns has 1 rows that are wider"
            ]
        );
    }

    #[test]
    fn a_column_number_places_the_column() {
        let xml = format!(
            r#"<table><tgroup cols="3"><colspec colname="a"/><colspec colname="c" colnum="3"/>
               <tbody><row>{}{}</row></tbody></tgroup></table>"#,
            entry(r#"colname="a""#, "x"),
            entry(r#"colname="c""#, "z"),
        );
        let doc = Document::parse(&xml).unwrap();
        let table = Renderer::new(&mut ReferenceCollector::new()).blocks(doc.root_element());
        assert!(table[0].ends_with("\n| x |  | z |"), "{}", table[0]);
    }

    #[test]
    fn a_column_number_given_twice_still_makes_two_columns() {
        let xml = format!(
            r#"<table><tgroup cols="2"><colspec colname="a" colnum="1"/><colspec colname="b" colnum="1"/>
               <tbody><row>{}{}</row></tbody></tgroup></table>"#,
            entry(r#"colname="a""#, "x"),
            entry(r#"colname="b""#, "y"),
        );
        let doc = Document::parse(&xml).unwrap();
        let table = Renderer::new(&mut ReferenceCollector::new()).blocks(doc.root_element());
        assert!(table[0].ends_with("\n| x | y |"), "{}", table[0]);
    }

    #[test]
    fn a_named_span_covers_its_columns() {
        let table = render(&format!(
            r#"<spanspec spanname="ab" namest="a" nameend="b"/><tbody><row>{}{}</row></tbody>"#,
            entry(r#"spanname="ab""#, "samen"),
            entry("", "los"),
        ));
        assert!(
            table[0].ends_with("\n| samen | samen | los |"),
            "{}",
            table[0]
        );
    }

    #[test]
    fn loose_text_in_a_cell_keeps_what_stands_around_an_element() {
        let table = render(
            "<tbody><row><entry>vooraf <nadruk>x</nadruk> erna</entry><entry>10<sup>3</sup> mg</entry></row></tbody>",
        );
        assert!(
            table[0].ends_with("\n| vooraf *x* erna | 10<sup>3</sup> mg |  |"),
            "{}",
            table[0]
        );
    }

    #[test]
    fn a_long_merged_text_is_pointed_at() {
        let long = "woord ".repeat(50);
        let table = render(&format!(
            "<tbody><row>{}{}</row><row>{}{}</row></tbody>",
            entry(r#"colname="a" morerows="1""#, &long),
            entry(r#"namest="b" nameend="c""#, &long),
            entry(r#"colname="b""#, "x"),
            entry(r#"colname="c""#, "y"),
        ));
        assert!(table[0].contains("| [zie cel links] |"), "{}", table[0]);
        assert!(
            table[0].ends_with("| [zie cel hierboven] | x | y |"),
            "{}",
            table[0]
        );
    }

    #[test]
    fn a_row_across_the_table_is_written_once() {
        let table = render(&format!(
            "<tbody><row>{}</row></tbody>",
            entry(r#"namest="a" nameend="c""#, "Metalen")
        ));
        assert!(table[0].ends_with("\n| Metalen |  |  |"), "{}", table[0]);
    }

    #[test]
    fn a_cell_stays_on_one_line_and_in_one_column() {
        let table = render(
            "<tbody><row><entry><al>a|b</al><al>tweede</al></entry><entry/><entry>los</entry></row></tbody>",
        );
        assert!(
            table[0].ends_with("\n| a\\|b<br>tweede |  | los |"),
            "{}",
            table[0]
        );
    }

    #[test]
    fn a_footnote_in_a_cell_follows_the_table() {
        let table = render(
            "<tbody><row><entry><al>5<noot><noot.nr>2</noot.nr><noot.al>Voor zand.</noot.al></noot></al></entry></row></tbody>",
        );
        assert!(
            table[0].ends_with("| 5<sup>2</sup> |  |  |"),
            "{}",
            table[0]
        );
        assert_eq!(table[1], "<sup>2</sup> Voor zand.");
    }
}
