//! A YAML document as a tree that knows where each node stands in the text,
//! and edits on that text.
//!
//! The migration changes a regelwerk by replacing pieces of its text, so
//! comments, order, layout and statutory text stay as they were written. A
//! round trip through a serializer keeps none of the first three.

use std::ops::Range;

use saphyr_parser::{Event, Parser, ScalarStyle, ScanError, Span};

/// A node and the bytes of the text it takes up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Node {
    pub(super) span: Range<usize>,
    pub(super) content: Content,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Content {
    /// A scalar, with its value as text whatever its type.
    Scalar(String),
    Sequence {
        items: Vec<Node>,
        flow: bool,
    },
    Mapping {
        entries: Vec<Entry>,
        flow: bool,
    },
}

/// One `key: value` of a mapping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Entry {
    pub(super) key: Node,
    pub(super) value: Node,
}

impl Entry {
    pub(super) fn name(&self) -> &str {
        self.key.text().unwrap_or_default()
    }

    /// Where the entry ends: the last byte of its value, or of its key when
    /// the value is empty.
    pub(super) fn end(&self) -> usize {
        self.value.span.end.max(self.key.span.end)
    }
}

impl Node {
    /// The value of a scalar.
    pub(super) fn text(&self) -> Option<&str> {
        match &self.content {
            Content::Scalar(text) => Some(text),
            _ => None,
        }
    }

    /// The items of a sequence, none for any other node.
    pub(super) fn items(&self) -> &[Node] {
        match &self.content {
            Content::Sequence { items, .. } => items,
            _ => &[],
        }
    }

    /// The entries of a mapping, none for any other node.
    pub(super) fn entries(&self) -> &[Entry] {
        match &self.content {
            Content::Mapping { entries, .. } => entries,
            _ => &[],
        }
    }

    /// The entry of a mapping under `key`.
    pub(super) fn entry(&self, key: &str) -> Option<&Entry> {
        self.entries().iter().find(|e| e.name() == key)
    }

    /// The value of a mapping under `key`.
    pub(super) fn get(&self, key: &str) -> Option<&Node> {
        self.entry(key).map(|e| &e.value)
    }

    /// The scalar of a mapping under `key`.
    pub(super) fn get_text(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(Node::text)
    }

    /// Whether the node is written in flow style (`{a: b}`, `[a, b]`).
    pub(super) fn is_flow(&self) -> bool {
        matches!(
            self.content,
            Content::Sequence { flow: true, .. } | Content::Mapping { flow: true, .. }
        )
    }

    /// The bytes every scalar under this node takes up, in order.
    fn scalar_spans(&self, into: &mut Vec<Range<usize>>) {
        match &self.content {
            Content::Scalar(_) => into.push(self.span.clone()),
            Content::Sequence { items, .. } => items.iter().for_each(|n| n.scalar_spans(into)),
            Content::Mapping { entries, .. } => {
                for entry in entries {
                    entry.key.scalar_spans(into);
                    entry.value.scalar_spans(into);
                }
            }
        }
    }
}

/// A comment, without the `#` cut off, and where it starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Comment {
    pub(super) start: usize,
    pub(super) text: String,
}

/// A text and the tree the parser read from it.
#[derive(Debug)]
pub(super) struct Source<'t> {
    pub(super) text: &'t str,
    pub(super) root: Node,
    /// Every comment of the text, in order.
    pub(super) comments: Vec<Comment>,
}

impl<'t> Source<'t> {
    /// Read the first document of `text`.
    ///
    /// # Errors
    ///
    /// When the text is no YAML, is empty, or uses an anchor or alias: an
    /// edit of an anchored node would change every place that refers to it.
    pub(super) fn parse(text: &'t str) -> Result<Self, String> {
        let mut reader = Reader {
            parser: Parser::new_from_str(text),
            text,
            // The parser counts characters, the text is cut by bytes.
            bytes: text
                .char_indices()
                .map(|(byte, _)| byte)
                .chain([text.len()])
                .collect(),
        };
        let root = reader.document()?;
        let mut source = Self {
            text,
            root,
            comments: Vec::new(),
        };
        source.comments = source.read_comments();
        Ok(source)
    }

    /// Where the line that holds byte `at` starts.
    pub(super) fn line_start(&self, at: usize) -> usize {
        self.text
            .get(..at)
            .and_then(|before| before.rfind('\n'))
            .map_or(0, |newline| newline + 1)
    }

    /// Where the line that holds byte `at` ends, before its line break.
    pub(super) fn line_end(&self, at: usize) -> usize {
        let end = self
            .text
            .get(at..)
            .and_then(|after| after.find('\n'))
            .map_or(self.text.len(), |newline| at + newline);
        match self.text.get(..end) {
            Some(line) if end > at && line.ends_with('\r') => end - 1,
            _ => end,
        }
    }

    /// The column of byte `at`: how far a sibling on a line of its own is
    /// indented.
    pub(super) fn column(&self, at: usize) -> usize {
        at - self.line_start(at)
    }

    /// Whether only spaces precede byte `at` on its line.
    pub(super) fn starts_line(&self, at: usize) -> bool {
        self.text
            .get(self.line_start(at)..at)
            .is_some_and(|before| before.trim().is_empty())
    }

    /// The line break this text uses.
    pub(super) fn newline(&self) -> &'static str {
        if self.text.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        }
    }

    /// The comments that start in `range`.
    pub(super) fn comments_in(&self, range: Range<usize>) -> impl Iterator<Item = &Comment> {
        self.comments
            .iter()
            .filter(move |c| range.contains(&c.start))
    }

    fn read_comments(&self) -> Vec<Comment> {
        let mut scalars = Vec::new();
        self.root.scalar_spans(&mut scalars);
        let mut found = Vec::new();
        let mut from = 0;
        for scalar in scalars {
            self.comments_between(from..scalar.start, &mut found);
            // The line that opens a block scalar (`>-`) may end in a comment.
            let block = self.text.get(scalar.clone());
            if block.is_some_and(|text| text.starts_with(['>', '|'])) {
                self.comments_between(scalar.start..self.line_end(scalar.start), &mut found);
            }
            from = from.max(scalar.end);
        }
        self.comments_between(from..self.text.len(), &mut found);
        found
    }

    /// The comments in `gap`, a piece of the text that holds no scalar.
    fn comments_between(&self, gap: Range<usize>, into: &mut Vec<Comment>) {
        let mut at = gap.start;
        while let Some(hash) = self
            .text
            .get(at..gap.end)
            .and_then(|rest| rest.find('#'))
            .map(|found| at + found)
        {
            let opens = self
                .text
                .get(..hash)
                .is_none_or(|before| before.is_empty() || before.ends_with([' ', '\t', '\n']));
            let end = self.line_end(hash);
            if opens {
                into.push(Comment {
                    start: hash,
                    text: self
                        .text
                        .get(hash..end)
                        .unwrap_or_default()
                        .trim_end()
                        .into(),
                });
                at = end;
            } else {
                at = hash + 1;
            }
        }
    }
}

/// Builds the tree from the events of the parser.
struct Reader<'t> {
    parser: Parser<'t, saphyr_parser::StrInput<'t>>,
    text: &'t str,
    bytes: Vec<usize>,
}

impl<'t> Reader<'t> {
    fn next(&mut self) -> Result<(Event<'t>, Range<usize>), String> {
        let (event, span) = self
            .parser
            .next_event()
            .ok_or("the YAML ends halfway")?
            .map_err(|e: ScanError| format!("cannot read the YAML: {e}"))?;
        Ok((event, self.byte_range(span)))
    }

    fn byte_range(&self, span: Span) -> Range<usize> {
        let byte = |index: usize| self.bytes.get(index).copied().unwrap_or(self.text.len());
        byte(span.start.index())..byte(span.end.index())
    }

    fn document(&mut self) -> Result<Node, String> {
        loop {
            match self.next()? {
                (Event::StreamStart | Event::DocumentStart(_), _) => {}
                (Event::StreamEnd, _) => return Err("the document is empty".to_string()),
                (event, span) => return self.node(event, span),
            }
        }
    }

    /// The node `event` opens, with everything in it.
    fn node(&mut self, event: Event<'t>, span: Range<usize>) -> Result<Node, String> {
        match event {
            Event::Scalar(value, style, 0, _) => Ok(Node {
                span: match style {
                    ScalarStyle::SingleQuoted | ScalarStyle::DoubleQuoted => self.quoted(span),
                    _ => self.without_trailing_space(span),
                },
                content: Content::Scalar(value.into_owned()),
            }),
            Event::SequenceStart(0, _) => {
                let flow = self.opens_with(&span, '[');
                let mut items = Vec::new();
                let end = loop {
                    match self.next()? {
                        (Event::SequenceEnd, end) => break end,
                        (event, span) => items.push(self.node(event, span)?),
                    }
                };
                let last = items.last().map(|n: &Node| n.span.end);
                Ok(Node {
                    span: Self::collection_span(span, flow, last, end),
                    content: Content::Sequence { items, flow },
                })
            }
            Event::MappingStart(0, _) => {
                let flow = self.opens_with(&span, '{');
                let mut entries = Vec::new();
                let end = loop {
                    match self.next()? {
                        (Event::MappingEnd, end) => break end,
                        (event, span) => entries.push(self.entry(event, span)?),
                    }
                };
                let last = entries.last().map(Entry::end);
                Ok(Node {
                    span: Self::collection_span(span, flow, last, end),
                    content: Content::Mapping { entries, flow },
                })
            }
            Event::Alias(_)
            | Event::Scalar(..)
            | Event::SequenceStart(..)
            | Event::MappingStart(..) => Err(
                "the YAML uses an anchor or alias (`&`, `*`); write the value out first, since \
                 an edit in one place would change the others"
                    .to_string(),
            ),
            other => Err(format!("cannot read the YAML: unexpected {other:?}")),
        }
    }

    fn entry(&mut self, event: Event<'t>, span: Range<usize>) -> Result<Entry, String> {
        let key = self.node(event, span)?;
        let (event, span) = self.next()?;
        let mut value = self.node(event, span)?;
        if value.span.is_empty() {
            // An empty value stands nowhere in the text; the parser puts it
            // where it noticed, which may be lines further down.
            value.span = key.span.end..key.span.end;
        }
        Ok(Entry { key, value })
    }

    fn opens_with(&self, span: &Range<usize>, bracket: char) -> bool {
        self.text
            .get(span.start..)
            .is_some_and(|rest| rest.starts_with(bracket))
    }

    /// A block collection ends with its last node; the parser reports its
    /// end where the next node starts, past blank lines and comments.
    fn collection_span(
        start: Range<usize>,
        flow: bool,
        last: Option<usize>,
        end: Range<usize>,
    ) -> Range<usize> {
        let until = if flow {
            end.end
        } else {
            last.unwrap_or(end.end)
        };
        start.start..until.max(start.start)
    }

    /// The span of a quoted scalar up to its closing quote; the parser
    /// reports the end past a comment that follows on the line.
    fn quoted(&self, span: Range<usize>) -> Range<usize> {
        let text = self.text.get(span.clone()).unwrap_or_default();
        let mut chars = text.char_indices().peekable();
        let quote = chars.next().map(|(_, quote)| quote);
        while let Some((at, char)) = chars.next() {
            if char == '\\' && quote == Some('"') {
                chars.next();
            } else if Some(char) == quote {
                // Within single quotes, two of them stand for one.
                let doubled = char == '\'' && chars.peek().is_some_and(|(_, next)| *next == char);
                if !doubled {
                    return span.start..span.start + at + char.len_utf8();
                }
                chars.next();
            }
        }
        span
    }

    fn without_trailing_space(&self, span: Range<usize>) -> Range<usize> {
        let kept = self
            .text
            .get(span.clone())
            .map_or(0, |text| text.trim_end().len());
        span.start..span.start + kept
    }
}

/// Replacements on a text, collected first and carried out together.
#[derive(Debug, Default)]
pub(super) struct Edits(Vec<(Range<usize>, String)>);

impl Edits {
    pub(super) fn replace(&mut self, range: Range<usize>, text: impl Into<String>) {
        self.0.push((range, text.into()));
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Insert `text` before byte `at`. Insertions at one place keep the order
    /// in which they were made.
    pub(super) fn insert(&mut self, at: usize, text: impl Into<String>) {
        self.replace(at..at, text);
    }

    /// Take entry `index` out of `mapping`, with the lines it stands on. Its
    /// comments stay, each on a line of its own where the entry stood.
    ///
    /// Returns whether the entry could be taken out: not one that shares its
    /// line with the dash of a list item, nor one in a mapping in flow style
    /// over more lines.
    #[must_use]
    pub(super) fn remove_entry(
        &mut self,
        source: &Source<'_>,
        mapping: &Node,
        index: usize,
    ) -> bool {
        let entries = mapping.entries();
        let Some(entry) = entries.get(index) else {
            return false;
        };
        if mapping.is_flow() {
            let next = entries.get(index + 1).map(|e| e.key.span.start);
            let previous = index.checked_sub(1).and_then(|i| entries.get(i));
            let range = match (next, previous) {
                (Some(next), _) => entry.key.span.start..next,
                (None, Some(previous)) => previous.end()..entry.end(),
                (None, None) => return false,
            };
            let one_line = source
                .text
                .get(range.clone())
                .is_some_and(|t| !t.contains('\n'));
            if one_line {
                self.replace(range, "");
            }
            return one_line;
        }
        if !source.starts_line(entry.key.span.start) {
            return false;
        }
        self.remove_lines(source, entry.key.span.start..entry.end());
        true
    }

    /// Take out the lines that `what` stands on, all but their comments,
    /// which stay at the indentation of its start.
    pub(super) fn remove_lines(&mut self, source: &Source<'_>, what: Range<usize>) {
        let from = source.line_start(what.start);
        let line_end = source.line_end(what.end);
        let line = source.text.get(from..line_end).unwrap_or_default();
        let indent = line.len() - line.trim_start().len();
        let kept: String = source
            .comments_in(from..line_end)
            .map(|c| format!("{}{}{}", " ".repeat(indent), c.text, source.newline()))
            .collect();
        let until = match source.text.get(line_end..) {
            Some(rest) if rest.starts_with("\r\n") => line_end + 2,
            Some(rest) if rest.starts_with('\n') => line_end + 1,
            _ => line_end,
        };
        self.replace(from..until, kept);
    }

    /// The text with every edit carried out.
    ///
    /// # Errors
    ///
    /// When two edits overlap, or one cuts a character in half: a mistake in
    /// the code that made them.
    pub(super) fn apply(mut self, text: &str) -> Result<String, String> {
        self.0.sort_by_key(|(range, _)| (range.start, range.end));
        let mut out = String::with_capacity(text.len());
        let mut at = 0;
        for (range, new) in &self.0 {
            let kept = text
                .get(at..range.start)
                .ok_or_else(|| format!("two edits overlap at byte {}", range.start))?;
            out.push_str(kept);
            out.push_str(new);
            at = range.end;
        }
        out.push_str(text.get(at..).ok_or("an edit ends outside the text")?);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "\
# kop é
a: 1 # bij a
b:
  # bij c
  c: >-
    tekst # geen commentaar
    meer


  # na c
  d: {x: 1, y: 'z # nee'}
e:
f: - geen lijst
";

    fn parsed(text: &str) -> Source<'_> {
        Source::parse(text).expect("the text is YAML")
    }

    fn cut<'t>(source: &Source<'t>, node: &Node) -> &'t str {
        source
            .text
            .get(node.span.clone())
            .expect("a span in the text")
    }

    #[test]
    fn a_node_spans_its_own_text_and_no_more() {
        let source = parsed("a: 'x' # y\nb:\n  c: >-\n    é een\n    twee\n\n  # z\n  d: {x: 1}\n");
        let b = source.root.get("b").expect("b");
        assert_eq!(cut(&source, source.root.get("a").expect("a")), "'x'");
        assert_eq!(
            cut(&source, b.get("c").expect("c")),
            ">-\n    é een\n    twee"
        );
        assert_eq!(cut(&source, b.get("d").expect("d")), "{x: 1}");
        assert_eq!(b.get_text("c"), Some("é een twee"));
    }

    #[test]
    fn a_quoted_scalar_ends_at_its_closing_quote() {
        for quoted in [r#"'it''s # x'"#, r#""a \" # b""#, "''"] {
            let text = format!("a: {quoted}   # echt\nb: 1\n");
            let source = parsed(&text);
            assert_eq!(cut(&source, source.root.get("a").expect("a")), quoted);
            assert_eq!(source.comments.len(), 1, "{quoted}");
            assert_eq!(source.comments[0].text, "# echt");
        }
    }

    #[test]
    fn a_hash_inside_a_scalar_is_no_comment() {
        let text = TEXT.replace("f: - geen lijst\n", "");
        let source = parsed(&text);
        let comments: Vec<String> = source.comments.into_iter().map(|c| c.text).collect();
        assert_eq!(comments, ["# kop é", "# bij a", "# bij c", "# na c"]);
    }

    #[test]
    fn a_comment_on_the_line_that_opens_a_block_scalar_is_one() {
        let source = parsed("a: >- # echt\n  tekst # niet\nb: 1\n");
        let comments: Vec<String> = source.comments.into_iter().map(|c| c.text).collect();
        assert_eq!(comments, ["# echt"]);
    }

    #[test]
    fn removing_an_entry_keeps_its_comments() {
        let text = "a:\n  # boven\n  b:\n    # in b\n    c: 1 # bij c\n  # onder\n  d: 2\n";
        let source = parsed(text);
        let mut edits = Edits::default();
        assert!(edits.remove_entry(&source, source.root.get("a").expect("a"), 0));
        assert_eq!(
            edits.apply(text).expect("applies"),
            "a:\n  # boven\n  # in b\n  # bij c\n  # onder\n  d: 2\n"
        );
    }

    #[test]
    fn removing_an_entry_of_a_flow_mapping_leaves_the_others() {
        for (text, index, left) in [
            ("a: {b: 1, c: 2}\n", 0, "a: {c: 2}\n"),
            ("a: {b: 1, c: 2}\n", 1, "a: {b: 1}\n"),
        ] {
            let source = parsed(text);
            let mut edits = Edits::default();
            assert!(edits.remove_entry(&source, source.root.get("a").expect("a"), index));
            assert_eq!(edits.apply(text).expect("applies"), left);
        }
    }

    #[test]
    fn an_alias_is_refused() {
        let error = Source::parse("a: &x 1\nb: *x\n").expect_err("an anchor");
        assert!(error.contains("anchor or alias"), "{error}");
    }

    #[test]
    fn overlapping_edits_are_refused() {
        let mut edits = Edits::default();
        edits.replace(0..3, "x");
        edits.replace(2..4, "y");
        assert!(edits.apply("abcdef").is_err());
    }
}
