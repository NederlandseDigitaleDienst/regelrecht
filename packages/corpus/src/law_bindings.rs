//! Per-article cross-law bindings of a law body: which articles read from,
//! fill in or replace something in another law. The unit of the "which
//! articles elsewhere bind to law X" lookup (see
//! [`crate::implements_index`]).
//!
//! The collection is a pass of its own over the YAML, separate from the
//! typed parse that yields a law's `implements` list. That parse ignores
//! every field it does not name, duplicates included; a typed or
//! [`serde_yaml_ng::Value`] view of the binding-carrying fields would reject
//! a duplicated key there (`type:` twice under an input field, a draft's
//! everyday mistake) and so make a body fail that used to yield its
//! implements. This pass reads the body into a [`RawNode`] tree that keeps
//! every entry, duplicates included, and fails only where a binding cannot
//! be read unambiguously.

use std::collections::BTreeSet;
use std::fmt;

use serde::de::{self, Deserializer, EnumAccess, MapAccess, SeqAccess, VariantAccess, Visitor};
use serde::{Deserialize, Serialize};

/// How an article of one law reaches into another law.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LawBindingKind {
    /// `source: {regulation: …, output: …}`: an input reads one output of
    /// the other law.
    SourceOutput,
    /// `source: {article: "<law>#<article>"}`: an input takes the decision
    /// of an article of the other law, or with `output` one output of that
    /// decision. A `$`-target names its article only at run time and is not
    /// recorded.
    SourceArticle,
    /// `source: {projections: "<law>#<article>"}`: a reduction reads the
    /// aggregates an article of the other law plays.
    SourceProjection,
    /// `implements: [{law: …, article: …, open_term: …}]`: the article fills
    /// an open term of the other law.
    Implements,
    /// `overrides: [{law: …, article: …, output: …}]`: the article replaces
    /// an output of an article of the other law (RFC-007).
    Overrides,
}

/// One reference from an article of a law to another law.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct LawBinding {
    /// Number of the article that carries the reference.
    pub article: String,
    /// `$id` of the law it points at.
    pub regulation: String,
    /// What it reaches inside the other law: the output name
    /// (`source_output`, `overrides`, and `source_article` with an output)
    /// or the open term (`implements`). Empty when the binding names an
    /// article as a whole (`source_article` without an output,
    /// `source_projection`) or the body does not say.
    pub target: String,
    /// The article of the other law the binding names, when it names one:
    /// the decision or aggregate read (`source_article`,
    /// `source_projection`), the article declaring the open term
    /// (`implements`), or the article whose output is replaced
    /// (`overrides`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_article: Option<String>,
    pub kind: LawBindingKind,
}

/// Why the bindings of a body could not be read. Never to be taken as
/// "binds nothing".
#[derive(Debug)]
pub enum BindingsError {
    /// The text is not YAML at all.
    Parse(serde_yaml_ng::Error),
    /// A key that carries a binding occurs twice in one mapping, so which
    /// binding the body means is not decidable.
    AmbiguousKey(String),
}

impl fmt::Display for BindingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(e) => write!(f, "body is not valid YAML: {e}"),
            Self::AmbiguousKey(key) => write!(f, "key `{key}` occurs twice in one mapping"),
        }
    }
}

impl std::error::Error for BindingsError {}

type Result<T> = std::result::Result<T, BindingsError>;

/// Collect the per-article cross-law bindings of a law body, sorted and
/// without duplicates. A binding to the body's own `$id` is not cross-law
/// and is left out, as is an intra-law `source: {output: …}`. An article
/// without a `number` carries no bindings, because there is nothing to name
/// it by.
///
/// `source` is found by a structural walk of `execution.input` and
/// `projection`, the two places the schema puts an input field.
///
/// # Errors
///
/// When the text is not YAML, or a key the collection reads occurs twice in
/// one mapping. A duplicate anywhere else is ignored, as the typed parse
/// behind [`crate::source_map::try_collect_law_implements`] ignores it.
pub fn try_collect_law_bindings(yaml: &str) -> Result<Vec<LawBinding>> {
    let root: RawNode = serde_yaml_ng::from_str(yaml).map_err(BindingsError::Parse)?;
    let own_id = root.str_field("$id")?.unwrap_or_default();
    let mut sink = BindingSink {
        own_id,
        article: "",
        out: BTreeSet::new(),
    };
    for article in root
        .get("articles")?
        .map(RawNode::items)
        .unwrap_or_default()
    {
        let (Some(number), Some(mr)) = (
            article.str_field("number")?,
            article.get("machine_readable")?,
        ) else {
            continue;
        };
        sink.article = number;
        if let Some(input) = mr
            .get("execution")?
            .map(|e| e.get("input"))
            .transpose()?
            .flatten()
        {
            sink.walk_sources(input)?;
        }
        if let Some(projection) = mr.get("projection")? {
            sink.walk_sources(projection)?;
        }
        for item in mr
            .get("implements")?
            .map(RawNode::items)
            .unwrap_or_default()
        {
            let Some(law) = item.str_field("law")? else {
                continue;
            };
            let open_term = item.str_field("open_term")?.unwrap_or_default();
            let article = item.str_field("article")?;
            sink.push(LawBindingKind::Implements, law, open_term, article);
        }
        for item in mr.get("overrides")?.map(RawNode::items).unwrap_or_default() {
            let Some(law) = item.str_field("law")? else {
                continue;
            };
            let output = item.str_field("output")?.unwrap_or_default();
            let article = item.str_field("article")?;
            sink.push(LawBindingKind::Overrides, law, output, article);
        }
    }
    Ok(sink.out.into_iter().collect())
}

/// Accumulates the bindings of one law while its articles are visited.
struct BindingSink<'a> {
    /// The law's own `$id`; a binding to it is not cross-law.
    own_id: &'a str,
    /// Number of the article being visited.
    article: &'a str,
    out: BTreeSet<LawBinding>,
}

impl<'a> BindingSink<'a> {
    /// Record one binding of the current article, unless it points nowhere
    /// or at the law itself.
    fn push(
        &mut self,
        kind: LawBindingKind,
        regulation: &str,
        target: &str,
        target_article: Option<&str>,
    ) {
        if regulation.is_empty() || regulation == self.own_id {
            return;
        }
        self.out.insert(LawBinding {
            article: self.article.to_string(),
            regulation: regulation.to_string(),
            target: target.to_string(),
            target_article: target_article.map(str::to_string),
            kind,
        });
    }

    /// Find every `source:` mapping under `node`. A structural walk, so a
    /// `source` at a nesting the schema grows later is still found.
    fn walk_sources(&mut self, node: &'a RawNode) -> Result<()> {
        match node {
            RawNode::Map(entries) => {
                if let Some(source) = node.get("source")? {
                    self.push_source(source)?;
                }
                for (_, child) in entries {
                    self.walk_sources(child)?;
                }
            }
            RawNode::Seq(items) => {
                for item in items {
                    self.walk_sources(item)?;
                }
            }
            RawNode::Scalar(_) | RawNode::Other => {}
        }
        Ok(())
    }

    /// The bindings one `source:` mapping makes.
    fn push_source(&mut self, source: &RawNode) -> Result<()> {
        let output = source.str_field("output")?;
        if let Some(regulation) = source.str_field("regulation")? {
            self.push(
                LawBindingKind::SourceOutput,
                regulation,
                output.unwrap_or_default(),
                None,
            );
        }
        // `<law>#<article>`; a `$`-target is known only at run time.
        if let Some((regulation, article)) = source
            .str_field("article")?
            .filter(|target| !target.starts_with('$'))
            .and_then(|target| target.split_once('#'))
        {
            self.push(
                LawBindingKind::SourceArticle,
                regulation,
                output.unwrap_or_default(),
                Some(article),
            );
        }
        // `<law>#<article>` since schema v0.8.19, the bare `$id` before.
        if let Some(target) = source.str_field("projections")? {
            let (regulation, article) = match target.split_once('#') {
                Some((regulation, article)) => (regulation, Some(article)),
                None => (target, None),
            };
            self.push(LawBindingKind::SourceProjection, regulation, "", article);
        }
        Ok(())
    }
}

/// A YAML node read without judging it: every mapping entry is kept,
/// duplicates included, and anything that is not text, a sequence or a
/// mapping is [`RawNode::Other`]. Deserializing one fails only where the
/// text is not YAML.
#[derive(Debug)]
enum RawNode {
    /// A string, or a number in its decimal spelling (an unquoted
    /// `number: 2` names article "2").
    Scalar(String),
    Seq(Vec<RawNode>),
    Map(Vec<(RawNode, RawNode)>),
    /// A boolean, null, or bytes: never part of a binding.
    Other,
}

impl RawNode {
    /// The value under `key` in a mapping; `None` when absent or when this
    /// is not a mapping.
    fn get(&self, key: &str) -> Result<Option<&RawNode>> {
        let RawNode::Map(entries) = self else {
            return Ok(None);
        };
        let mut found = entries
            .iter()
            .filter(|(k, _)| matches!(k, RawNode::Scalar(k) if k == key))
            .map(|(_, v)| v);
        let first = found.next();
        if found.next().is_some() {
            return Err(BindingsError::AmbiguousKey(key.to_string()));
        }
        Ok(first)
    }

    /// The text under `key`; `None` when absent or not text.
    fn str_field(&self, key: &str) -> Result<Option<&str>> {
        Ok(match self.get(key)? {
            Some(RawNode::Scalar(text)) => Some(text.as_str()),
            _ => None,
        })
    }

    /// The items of a sequence; empty for anything else.
    fn items(&self) -> &[RawNode] {
        match self {
            RawNode::Seq(items) => items,
            _ => &[],
        }
    }
}

impl<'de> Deserialize<'de> for RawNode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        deserializer.deserialize_any(RawVisitor)
    }
}

struct RawVisitor;

impl<'de> Visitor<'de> for RawVisitor {
    type Value = RawNode;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any YAML node")
    }

    fn visit_bool<E: de::Error>(self, _: bool) -> std::result::Result<RawNode, E> {
        Ok(RawNode::Other)
    }

    fn visit_i64<E: de::Error>(self, v: i64) -> std::result::Result<RawNode, E> {
        Ok(RawNode::Scalar(v.to_string()))
    }

    fn visit_i128<E: de::Error>(self, v: i128) -> std::result::Result<RawNode, E> {
        Ok(RawNode::Scalar(v.to_string()))
    }

    fn visit_u64<E: de::Error>(self, v: u64) -> std::result::Result<RawNode, E> {
        Ok(RawNode::Scalar(v.to_string()))
    }

    fn visit_u128<E: de::Error>(self, v: u128) -> std::result::Result<RawNode, E> {
        Ok(RawNode::Scalar(v.to_string()))
    }

    fn visit_f64<E: de::Error>(self, v: f64) -> std::result::Result<RawNode, E> {
        Ok(RawNode::Scalar(v.to_string()))
    }

    fn visit_str<E: de::Error>(self, v: &str) -> std::result::Result<RawNode, E> {
        Ok(RawNode::Scalar(v.to_string()))
    }

    fn visit_string<E: de::Error>(self, v: String) -> std::result::Result<RawNode, E> {
        Ok(RawNode::Scalar(v))
    }

    fn visit_bytes<E: de::Error>(self, _: &[u8]) -> std::result::Result<RawNode, E> {
        Ok(RawNode::Other)
    }

    fn visit_unit<E: de::Error>(self) -> std::result::Result<RawNode, E> {
        Ok(RawNode::Other)
    }

    fn visit_none<E: de::Error>(self) -> std::result::Result<RawNode, E> {
        Ok(RawNode::Other)
    }

    fn visit_some<D: Deserializer<'de>>(self, d: D) -> std::result::Result<RawNode, D::Error> {
        RawNode::deserialize(d)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> std::result::Result<RawNode, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element()? {
            items.push(item);
        }
        Ok(RawNode::Seq(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> std::result::Result<RawNode, A::Error> {
        let mut entries = Vec::new();
        while let Some(entry) = map.next_entry()? {
            entries.push(entry);
        }
        Ok(RawNode::Map(entries))
    }

    /// A tagged node (`!tag value`): the tag is dropped, the value kept.
    fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> std::result::Result<RawNode, A::Error> {
        let (_, variant): (de::IgnoredAny, _) = data.variant()?;
        variant.newtype_variant()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_tagged_node_keeps_its_value() {
        let node: RawNode = serde_yaml_ng::from_str("a: !onbekend tekst\n").unwrap();
        assert_eq!(node.str_field("a").unwrap(), Some("tekst"));
    }

    #[test]
    fn a_duplicate_key_is_kept_and_only_ambiguous_when_read() {
        let node: RawNode = serde_yaml_ng::from_str("a: 1\na: 2\nb: 3\n").unwrap();
        assert_eq!(node.str_field("b").unwrap(), Some("3"));
        assert!(matches!(
            node.get("a"),
            Err(BindingsError::AmbiguousKey(key)) if key == "a"
        ));
    }

    /// A fictional law whose articles reach into other laws in every way
    /// the schema allows, plus references that are not cross-law.
    const BINDING_LAW: &str = "\
$id: regeling_proef
articles:
  - number: 2
    machine_readable:
      execution:
        input:
          - name: inkomen
            source:
              regulation: wet_bron
              output: jaarinkomen
          - name: eigen_waarde
            source:
              output: iets_van_mezelf
          - name: zelf_via_id
            source:
              regulation: regeling_proef
              output: elders_hier
          - name: besluit
            source:
              article: 'wet_bron#7'
          - name: uit_besluit
            source:
              article: 'wet_bron#8'
              output: bedrag
          - name: dynamisch
            source:
              article: $grondslag
  - number: '3'
    machine_readable:
      implements:
        - law: wet_hoger
          article: '4'
          open_term: drempel
      overrides:
        - law: wet_algemeen
          article: '6:7'
          output: termijn_weken
        - law: regeling_proef
          article: '2'
          output: eigen_waarde
";

    fn binding(
        article: &str,
        regulation: &str,
        target: &str,
        target_article: Option<&str>,
        kind: LawBindingKind,
    ) -> LawBinding {
        LawBinding {
            article: article.to_string(),
            regulation: regulation.to_string(),
            target: target.to_string(),
            target_article: target_article.map(str::to_string),
            kind,
        }
    }

    #[test]
    fn bindings_cover_every_kind_and_skip_the_own_id() {
        assert_eq!(
            try_collect_law_bindings(BINDING_LAW).unwrap(),
            vec![
                binding(
                    "2",
                    "wet_bron",
                    "",
                    Some("7"),
                    LawBindingKind::SourceArticle
                ),
                binding(
                    "2",
                    "wet_bron",
                    "bedrag",
                    Some("8"),
                    LawBindingKind::SourceArticle
                ),
                binding(
                    "2",
                    "wet_bron",
                    "jaarinkomen",
                    None,
                    LawBindingKind::SourceOutput
                ),
                binding(
                    "3",
                    "wet_algemeen",
                    "termijn_weken",
                    Some("6:7"),
                    LawBindingKind::Overrides
                ),
                binding(
                    "3",
                    "wet_hoger",
                    "drempel",
                    Some("4"),
                    LawBindingKind::Implements
                ),
            ],
            "intra-law sources, bindings to the own $id and run-time $-targets \
             are not cross-law bindings"
        );
    }

    #[test]
    fn bindings_find_projections_in_a_projection_step() {
        let yaml = "\
$id: reductie_proef
articles:
  - number: '1'
    machine_readable:
      projection:
        steps:
          - input:
              - name: bedrag
                source:
                  regulation: wet_bron
                  output: bedrag
              - name: rijen
                source:
                  projections: 'reductie_ander#2'
              - name: oud
                source:
                  projections: reductie_oud
";
        assert_eq!(
            try_collect_law_bindings(yaml).unwrap(),
            vec![
                binding(
                    "1",
                    "reductie_ander",
                    "",
                    Some("2"),
                    LawBindingKind::SourceProjection
                ),
                binding(
                    "1",
                    "reductie_oud",
                    "",
                    None,
                    LawBindingKind::SourceProjection
                ),
                binding(
                    "1",
                    "wet_bron",
                    "bedrag",
                    None,
                    LawBindingKind::SourceOutput
                ),
            ]
        );
    }

    #[test]
    fn bindings_of_text_that_is_not_yaml_are_an_error_not_empty() {
        assert!(matches!(
            try_collect_law_bindings("not: [valid"),
            Err(BindingsError::Parse(_))
        ));
        assert!(
            try_collect_law_bindings("$id: x\narticles: []\n")
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_shape_the_schema_forbids_is_read_past() {
        let yaml = "\
$id: [geen, tekst]
articles:
  - number: '1'
    machine_readable:
      overrides: niet_een_lijst
      projection: 5
      execution:
        input: {name: x}
      implements:
        - law: wet_hoger
          open_term: [a, b]
";
        assert_eq!(
            try_collect_law_bindings(yaml).unwrap(),
            vec![binding(
                "1",
                "wet_hoger",
                "",
                None,
                LawBindingKind::Implements
            )]
        );
    }
}
