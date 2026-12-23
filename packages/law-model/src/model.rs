//! Article-based law document model.
//!
//! These structs/enums are the canonical Rust representation of the law-YAML
//! format (the files under `corpus/regulation/`). They carry only the document
//! shape and allocation-free accessors — no YAML loading, security limits or
//! evaluation logic. The engine owns loading (`LawLoad`) and execution and
//! re-exports these types at `regelrecht_engine::article`.
use crate::{Operation, ParameterType, RegulatoryLayer, Value};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// Represents a competent authority: a reference or one named authority on an
/// article (RFC-002), or, on an open term or a fact (schema v0.8.8, RFC-051),
/// one named authority or a list of them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CompetentAuthority {
    /// Simple string reference (e.g., "#bevoegd_gezag")
    String(String),
    /// One named authority
    Structured(NamedAuthority),
    /// Several named authorities, each competent, on an open term or a
    /// fact: whether a parking card was issued before is for any college
    /// and for the CBR (BABW art. 49 lid 1 and 3).
    List(Vec<NamedAuthority>),
}

/// An authority the law names: an organisation or a category of them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NamedAuthority {
    pub name: String,
    /// `INSTANCE` (a named organisation, the schema default) or `CATEGORY`
    /// (must be resolved per context)
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub authority_type: Option<AuthorityType>,
}

impl NamedAuthority {
    /// The type, `INSTANCE` when the law leaves it out (the schema default).
    pub fn kind(&self) -> AuthorityType {
        self.authority_type.unwrap_or(AuthorityType::Instance)
    }
}

impl CompetentAuthority {
    /// The authorities this names, in the law's order. `None` for a
    /// reference to an output (`#...`) or a bare name, which name no
    /// authority with a type.
    pub fn named(&self) -> Option<&[NamedAuthority]> {
        match self {
            CompetentAuthority::String(_) => None,
            CompetentAuthority::Structured(one) => Some(std::slice::from_ref(one)),
            CompetentAuthority::List(all) => Some(all),
        }
    }
}

/// Whether a competent authority names one organisation or a category of them
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuthorityType {
    /// A specific organisation (schema default)
    #[serde(rename = "INSTANCE")]
    Instance,
    /// A category that must be resolved per context
    #[serde(rename = "CATEGORY")]
    Category,
}

/// How a field's value relates to time
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Temporal {
    /// `period` or `point_in_time`
    #[serde(rename = "type")]
    pub temporal_type: String,
    /// Granularity of the period (`year`, `month`, `continuous`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period_type: Option<String>,
    /// Reference date for point-in-time values (a `$`-prefixed variable)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
}

/// Legal basis reference to another law
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LegalBasis {
    pub law_id: String,
    pub article: String,
    #[serde(default)]
    pub description: Option<String>,
}

/// A citation of the provision an element carries out, in the shape the schema
/// gives `legal_basis` on a field or an action.
///
/// Deliberately not [`LegalBasis`]: that one addresses a whole law from the
/// document header with `law_id`/`article`, while this one cites a provision
/// down to the lid and carries the wording that ties it to the text. The two
/// name different things and the schema spells them differently, so folding
/// them together would mean one of the two lying about its field names.
///
/// Every field is optional: a citation that names only an article is still a
/// citation, and the schema demands none of them.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ProvisionReference {
    /// Name of the law, as the law writes it ("Wet op de zorgtoeslag").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub law: Option<String>,
    /// BWB identification number (`BWBR` + 7 digits).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bwb_id: Option<String>,
    /// Article number, as a string: article numbers are not integers ("1a").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub article: Option<String>,
    /// Lid number within the article.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paragraph: Option<String>,
    /// Sentence number, for a reference finer than a lid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sentence: Option<String>,
    /// Link to the provision on wetten.overheid.nl.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Juriconnect BWB 1.3 reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub juriconnect: Option<String>,
    /// How this element relates to the words of the provision, in Dutch. This
    /// is the part a reader of a trace actually reads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explanation: Option<String>,
}

/// Type specification for input/output/definition fields.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct TypeSpec {
    /// Unit of measurement (e.g., "ratio", "percentage", "days"). A label,
    /// never a computational constraint (RFC-023). Schema v0.9.0 drops the
    /// money units "euro" and "eurocent" and allows a unit only on a
    /// `number` (RFC-055); older versions still carry them, so the model
    /// reads any string.
    #[serde(default)]
    pub unit: Option<String>,
    /// Number of decimal places for the value, in its own unit (RFC-023 §2,
    /// issue #444). Parsed metadata; rounding itself is an explicit operation
    /// (RFC-024), never inferred from this field.
    #[serde(default)]
    pub precision: Option<i64>,
    /// Minimum allowed value (issue #444). Parsed metadata, not yet enforced.
    ///
    /// Serialized as a JSON number, because that is what the schema types it
    /// as. A bound beyond f64 precision is out of range for what these fields
    /// describe.
    #[serde(default)]
    pub min: Option<crate::Number>,
    /// Maximum allowed value (issue #444). Parsed metadata, not yet enforced.
    /// Serialized as a JSON number; see [`TypeSpec::min`].
    #[serde(default)]
    pub max: Option<crate::Number>,
}

/// Source specification for input fields
///
/// Defines where an input value comes from. Can be:
/// - Simple regulation reference: `regulation: "other_law"` + `output: "field_name"`
/// - Same-law reference: `output: "field_name"` (resolved within the same law)
/// - The decisions taken under an article: `decisions: "<regulation>#<article>"`
///   (schema v0.8.2, RFC-048), or a `$`-reference to a parameter that holds
///   one (schema v0.8.11), only in a `REDUCTIE`
/// - The recorded instances of a fact an article requires: `facts:
///   "<regulation>#<article>#<fact>"` (schema v0.8.7, RFC-051), only in a
///   `REDUCTIE`
/// - The named answer of a cell: `reduction: "<answer>"` with `parameters`
///   (schema v0.8.9, RFC-048), only in a policy article that fills an open
///   term (`implements`)
/// - The decision of an article: `article: "<regulation>#<article>"` or a
///   `$`-reference that holds one, with `parameters_from` (schema v0.8.4,
///   RFC-045)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Source {
    /// Simple cross-law reference (law ID)
    #[serde(default)]
    pub regulation: Option<String>,
    /// Output field to retrieve from the source.
    /// When None (e.g. `source: {}`), the input is resolved from the DataSourceRegistry.
    #[serde(default)]
    pub output: Option<String>,
    /// Parameters to pass to the source execution
    #[serde(default)]
    pub parameters: Option<BTreeMap<String, String>>,
    /// Endpoint to call on the delegated regulation
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    /// Human-readable description or legal reference for this data source
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The decisions taken under this article, `<regulation>#<article>`
    /// (schema v0.8.2, RFC-048), or a `$`-reference to a parameter of the
    /// reading article that holds one (schema v0.8.11): a list with one row
    /// per decision. Only a data source answers it, such as the cell on
    /// whose chronicle the reduction is applied, or the caller with a
    /// parameter of that name; no regulation is executed for it. Only a
    /// rulework with `regulatory_layer: REDUCTIE` may read it.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "optional_article_target"
    )]
    pub decisions: Option<String>,
    /// The recorded instances of a fact an article requires,
    /// `<regulation>#<article>#<fact>` (schema v0.8.7, RFC-051): a list with
    /// one row per instance, as `decisions` gives one per decision. The article's
    /// `requires` entry with that `fact` says what each holds. Only a data
    /// source answers it, such as the cell that records the facts, or the
    /// caller with a parameter of that name; no regulation is executed for
    /// it. Only a rulework with `regulatory_layer: REDUCTIE` may read it.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "optional_fact_reference"
    )]
    pub facts: Option<String>,
    /// The named answer of a cell this input takes (schema v0.8.9,
    /// RFC-048): the name under which a cell gives it in its catalogue
    /// (`cel.yaml`, `answers`), with `parameters` as the values the cell's
    /// reduction gets under its own names. Only a policy article that fills
    /// an open term (`implements`) takes one: it binds the term to the
    /// answer. The engine asks one cell of the call for it: the one the
    /// filled term names in its `competent_authority`, or else the cell of
    /// the policy's holder. Without a cell that answers, the value is null.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reduction: Option<String>,
    /// The article whose decision this input takes (schema v0.8.4, RFC-045):
    /// an article reference `<regulation>#<article>`, or a `$`-reference to
    /// a value that holds one, such as the `basis` of a `decision`
    /// value. Without `output` the input is the decision value of that
    /// article; with `output`, that one output of its decision item. Stands
    /// apart from `regulation`, `decisions` and `endpoint`.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "optional_article_target"
    )]
    pub article: Option<String>,
    /// `$`-references to objects whose fields are passed to `article` as
    /// parameters, merged in order; `parameters` goes on top (schema v0.8.4,
    /// RFC-045). Only with `article`.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "optional_variable_references"
    )]
    pub parameters_from: Option<Vec<String>>,
    /// Schema v0.8.6's way to read the recorded instances of a fact, which
    /// v0.8.7 replaced by `facts` (RFC-051). The model reads it only so the
    /// engine can refuse it at load and name `facts` instead of dropping it
    /// silently; it is never written back.
    #[serde(default, skip_serializing, deserialize_with = "present")]
    pub executograms: Option<serde_json::Value>,
    /// Schema v0.8.9's rule to merge the answers of several cells, beside
    /// `reduction`, which v0.8.13 removed: one question goes to one cell
    /// (RFC-048 §4). The model reads it only so the engine can refuse it at
    /// load instead of dropping it silently; it is never written back.
    #[serde(default, skip_serializing, deserialize_with = "present")]
    pub combine: Option<serde_json::Value>,
    /// The aggregates of a reduction whose projection plays one per record
    /// of a kind (`projection.per`, schema v0.8.17): a list with one row per
    /// root record, the last state of its aggregate with the root's `id`.
    /// From schema v0.8.19 it names the article of the aggregate,
    /// `<regulation>#<article>`, also in the reading file itself; up to
    /// v0.8.18 the `$id` of the reduction alone ([`split_projections`]).
    /// Only the chronicle of the cell that runs the reduction answers it.
    /// Only a `REDUCTIE` may read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projections: Option<String>,
    /// Only with `projections`: the roots whose aggregates are read, as a
    /// map from a field or output of the root to a `$`-reference to a
    /// parameter of the reading article (schema v0.8.17).
    #[serde(default, rename = "where", skip_serializing_if = "Option::is_none")]
    pub where_: Option<BTreeMap<String, String>>,
}

/// Parameter definition in execution spec
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Parameter {
    pub name: String,
    #[serde(rename = "type")]
    pub param_type: ParameterType,
    /// The unit and precision of the value, as for an input (RFC-055): a
    /// caller's value is held against the precision where it enters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub type_spec: Option<TypeSpec>,
    #[serde(default)]
    pub required: Option<bool>,
    /// Whether `null` (absence) is a legitimate value of this field (RFC-036).
    /// Defaults to false: the engine refuses a `null` that reaches a field not
    /// declared nullable, and the static type check refuses a law that tests a
    /// non-nullable field for absence. Unknown (a fact nobody has) is not
    /// governed by this flag.
    #[serde(default)]
    pub nullable: Option<bool>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temporal: Option<Temporal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_basis: Option<ProvisionReference>,
    /// Only on a parameter of type `array` (schema v0.8.20): the columns of
    /// each row. A projection that fills an array of its state from it
    /// declares the same columns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub columns: Option<Vec<Column>>,
}

/// One column of an array of rows (schema v0.8.20): its name and the scalar
/// type of its values. A row lacking the column holds null there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Column {
    pub name: String,
    #[serde(rename = "type")]
    pub column_type: ParameterType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

impl Parameter {
    /// Whether the caller may pass `null` for this parameter (RFC-036).
    pub fn is_nullable(&self) -> bool {
        self.nullable.unwrap_or(false)
    }
}

/// Input definition in execution spec
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Input {
    pub name: String,
    #[serde(rename = "type")]
    pub input_type: ParameterType,
    #[serde(default)]
    pub source: Option<Source>,
    #[serde(default)]
    pub type_spec: Option<TypeSpec>,
    /// Whether `null` (absence) is a legitimate value of this field (RFC-036).
    /// Defaults to false: the engine refuses a `null` that reaches a field not
    /// declared nullable, and the static type check refuses a law that tests a
    /// non-nullable field for absence. Unknown (a fact nobody has) is not
    /// governed by this flag.
    #[serde(default)]
    pub nullable: Option<bool>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temporal: Option<Temporal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_basis: Option<ProvisionReference>,
}

impl Input {
    /// Whether a data source or another law may deliver `null` for this input
    /// (RFC-036).
    pub fn is_nullable(&self) -> bool {
        self.nullable.unwrap_or(false)
    }
}

/// Output definition in execution spec
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Output {
    pub name: String,
    #[serde(rename = "type")]
    pub output_type: ParameterType,
    #[serde(default)]
    pub type_spec: Option<TypeSpec>,
    /// Whether `null` (absence) is a legitimate value of this field (RFC-036).
    /// Defaults to false: the engine refuses a `null` that reaches a field not
    /// declared nullable, and the static type check refuses a law that tests a
    /// non-nullable field for absence. Unknown (a fact nobody has) is not
    /// governed by this flag.
    #[serde(default)]
    pub nullable: Option<bool>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temporal: Option<Temporal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_basis: Option<ProvisionReference>,
    /// Only on an output of type `array` (schema v0.8.22): the columns of
    /// each row. The type check holds a row the article builds for this
    /// output with `RECORD` to them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub columns: Option<Vec<Column>>,
}

impl Output {
    /// Whether this output may evaluate to `null` (RFC-036).
    pub fn is_nullable(&self) -> bool {
        self.nullable.unwrap_or(false)
    }
}

/// What an article produces: one object, the form most laws write, or a
/// list of produced things, such as an application and the decision on it
/// (schema v0.8.1, RFC-045). Serializes back in the form it was written in.
///
/// Read it through [`Article::get_produced`] and [`Article::parameters_of`],
/// and what each item is to its procedure through [`ArticleRoles`], so a
/// reader handles both forms alike.
///
/// Deserialized by the shape of the value, a sequence or a map, so an error
/// inside either form reaches the reader as written instead of as "matches
/// no variant".
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum ProducesList {
    /// A list of produced things, each with its own `type`.
    Many(Vec<ProducedItem>),
    /// One produced thing, the object form.
    One(Box<Produces>),
}

impl ProducesList {
    /// Every produced thing, in the order written; one for the object form.
    pub fn items(&self) -> Vec<Produced<'_>> {
        match self {
            Self::Many(items) => items.iter().map(Produced::Item).collect(),
            Self::One(item) => vec![Produced::Object(item.as_ref())],
        }
    }
}

impl<'de> Deserialize<'de> for ProducesList {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct FormVisitor;

        impl<'de> serde::de::Visitor<'de> for FormVisitor {
            type Value = ProducesList;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a list of produced items or one produces object")
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                seq: A,
            ) -> Result<Self::Value, A::Error> {
                Vec::deserialize(serde::de::value::SeqAccessDeserializer::new(seq))
                    .map(ProducesList::Many)
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                map: A,
            ) -> Result<Self::Value, A::Error> {
                Produces::deserialize(serde::de::value::MapAccessDeserializer::new(map))
                    .map(|p| ProducesList::One(Box::new(p)))
            }
        }

        deserializer.deserialize_any(FormVisitor)
    }
}

impl From<Produces> for ProducesList {
    fn from(item: Produces) -> Self {
        Self::One(Box::new(item))
    }
}

/// One item of `produces` in the list form (schema v0.8.1, RFC-045): a
/// submission, such as an application, or a decision, each with what it
/// contains or yields.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProducedItem {
    /// The kind of act, such as `AANVRAAG` or `BESLUIT`: `kind` under
    /// `acts` (schema v0.10.0, RFC-062), `type` under `produces` before it,
    /// where it was a submission kind or a legal character. The model reads
    /// both keys and writes the one its form takes ([`Execution`]).
    #[serde(rename = "type", alias = "kind")]
    pub item_type: String,
    /// The article's parameters this item contains, such as the fields of
    /// an application.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameters: Option<Vec<String>>,
    /// The article's outputs this item yields. Under `acts` (schema
    /// v0.10.0) an item computes exactly these, and without them it computes
    /// nothing and records what is given. Under `produces`, without it a
    /// submission yields none and the decision every output no other item
    /// lists or derives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outputs: Option<Vec<String>>,
    /// For a decision: the article's outputs that are data derived for it
    /// (schema v0.8.4, RFC-045 §1), computed at the decision's stages and
    /// recorded with it, but not among its outputs, so a call to the
    /// article leaves them out of the decision value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derived: Option<Vec<String>>,
    /// For a submission, up to schema v0.9.0: the article whose decision it
    /// asks for, `<regulation>#<article>`, also when that is this article.
    /// From v0.10.0 a label (`procedure`) groups the items of a procedure;
    /// the engine reads `requests` as joining the procedure of the article it
    /// names.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "optional_article_reference"
    )]
    pub requests: Option<String>,
    /// For a decision: the kind of decision, up to schema v0.9.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision_type: Option<String>,
    /// For a decision: its variant, such as `TOEKENNING` (schema v0.10.0,
    /// RFC-062), in place of `decision_type`; or the output it follows from
    /// ([`Variant`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<Variant>,
    /// For a decision, up to schema v0.9.0: the Awb procedure variant
    /// (RFC-008), which `template` replaces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub procedure_id: Option<String>,
    /// The procedure this item belongs to (schema v0.10.0, RFC-062): a free
    /// label that only groups, unique within its law, or `<law>#<label>` for
    /// a procedure of another law. Without it the item belongs to the
    /// procedure of its article.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub procedure: Option<String>,
    /// The characteristic the law gives the record (schema v0.10.0,
    /// RFC-062), such as `BESCHIKKING` on a `BESLUIT` (Awb 1:3 lid 2): a
    /// hook or a transition may narrow on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_character: Option<String>,
    /// The moment that counts in law for this item (RFC-045).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moment: Option<Moment>,
    /// For a decision: the decisions it revokes (schema v0.8.14), such as
    /// the contested decision (Awb 7:11 lid 2). The engine
    /// carries them out when it plays a chronicle through a reduction with a
    /// `projection` (`projection.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effects: Option<Vec<RecordEffect>>,
    /// Who performs the act under this article (schema v0.10.0, RFC-062),
    /// where the kind names no body or another one: one named authority or
    /// a list. It says who performs the act, not whether the act is
    /// computed: that follows from `outputs`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub competent_authority: Option<CompetentAuthority>,
    /// On an article that fires as a hook (schema v0.10.0, RFC-062): a
    /// `$`-reference to a boolean output. When the hook fires on a record
    /// and the output is true, an act of this item's kind is required for
    /// that record and stands open until it is recorded: the item is a duty,
    /// pending work. Without it the item is a possibility. It does not say
    /// whether the act is computed: that follows from `outputs`. It takes
    /// the place of `when` on a fact (RFC-060).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_when: Option<String>,
}

/// One thing a record does with an earlier record (schema v0.8.14): it
/// revokes it, from the start (ex tunc). It names the parameter whose value
/// is that other record, and, with `when`, a boolean the record holds that
/// must be true for the effect to hold, such as the revocation that follows
/// only from a well-founded objection. A decision in the place of another
/// revokes it and counts as a record of its own.
///
/// A decision has effects through `produces[].effects`, and names the record
/// by a parameter. Since schema v0.8.15 a fact has them too, through
/// `requires[].effects`, such as the receipt of a ruling that annuls a
/// decision; a fact revokes the record it refers to, so its `revokes` is
/// always [`RecordEffect::REFERS_TO`]. A change from a later day on,
/// such as a suspension, is no effect: it is a step of the reduction with a
/// date property.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordEffect {
    /// The record this one revokes, as written: [`RecordEffect::REFERS_TO`],
    /// or the parameter whose value is that record. Schema v0.10.0 writes
    /// the parameter as a reference, `$x`; an earlier version writes the
    /// bare name. Read it through [`RecordEffect::revoked`].
    pub revokes: String,
    /// A boolean the record holds: an output of a decision, or a parameter
    /// a fact holds. The effect holds only when it is true. Without it the
    /// effect always holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
}

impl RecordEffect {
    /// The one value `revokes` takes on a fact (schema v0.8.15): the record
    /// the fact refers to (`refers_to`, RFC-053).
    pub const REFERS_TO: &'static str = "refers_to";

    /// The name `revokes` gives: [`RecordEffect::REFERS_TO`] or the name of
    /// the parameter, without the `$` of schema v0.10.0. The loader checks
    /// which form a version takes.
    pub fn revoked(&self) -> &str {
        self.revokes.strip_prefix('$').unwrap_or(&self.revokes)
    }

    /// The name of the boolean `when` reads. Schema v0.10.0 writes it as a
    /// reference, `$x`, as every other value an article reads; an earlier
    /// version writes the bare name. The loader checks which form a version
    /// takes.
    pub fn condition(&self) -> Option<&str> {
        self.when
            .as_deref()
            .map(|when| when.strip_prefix('$').unwrap_or(when))
    }
}

/// One thing an article produces, in either form of `produces`: the object
/// form, which may carry a legal character and a submission at once, or an
/// item of the list form.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Produced<'a> {
    /// The object form of `produces`.
    Object(&'a Produces),
    /// An item of the list form.
    Item(&'a ProducedItem),
}

impl<'a> Produced<'a> {
    /// The `type` of an item of the list form, such as `AANVRAAG` or
    /// `BESCHIKKING`; `None` for the object form, which names its decision
    /// and its submission in fields of their own. What the item is to its
    /// procedure, [`ArticleRoles`] says.
    pub fn item_type(self) -> Option<&'a str> {
        match self {
            Self::Object(_) => None,
            Self::Item(i) => Some(i.item_type.as_str()),
        }
    }

    /// The kind this item names as its own: the `type` of an item of the
    /// list form, by its short name ([`short_kind`]); for the object form
    /// its legal character, else its kind of submission. A record keeps the
    /// short name, as its address does (`<law>#<article>#<KIND>`). The
    /// item's own regelwerk says which regelwerk owns the kind, by naming it
    /// in full. What the item is to its procedure, [`ArticleRoles`] says.
    pub fn kind(self) -> Option<&'a str> {
        match self {
            Self::Item(i) => Some(short_kind(&i.item_type)),
            Self::Object(p) => p
                .item_type
                .as_deref()
                .or(p.legal_character.as_deref())
                .or(p.submission.as_ref().map(|s| s.kind.as_str())),
        }
    }

    /// The kind of act this item performs, read for a regelwerk on schema
    /// v0.10.0 or later, or below it when `legacy`: there a `BESCHIKKING`
    /// is a `BESLUIT` with that characteristic ([`legacy_kind`]).
    pub fn act_kind(self, legacy: bool) -> Option<&'a str> {
        let kind = self.kind()?;
        Some(if legacy { legacy_kind(kind) } else { kind })
    }

    /// The characteristic of the record this item gives (RFC-062), such as
    /// `BESCHIKKING`: its `legal_character`, and below schema v0.10.0
    /// (`legacy`), where the kind was the legal character, its kind as
    /// written.
    pub fn characteristic(self, legacy: bool) -> Option<&'a str> {
        match self {
            Self::Item(i) => i
                .legal_character
                .as_deref()
                .or((legacy && !legacy_submission_kind(&i.item_type))
                    .then_some(i.item_type.as_str())),
            Self::Object(p) => p.legal_character.as_deref(),
        }
    }

    /// Whether this item gives records of `kind`: an item of the list form
    /// of that type, or the object form whose legal character or submission
    /// it is. A kind written below schema v0.10.0 is read as it reads now
    /// ([`legacy_kind`]), so a `BESCHIKKING` item gives `BESLUIT` records and
    /// a record kept as a `BESCHIKKING` is one of a `BESLUIT` item.
    pub fn names_kind(self, kind: &str) -> bool {
        let same = |own: &str| same_kind(own, kind);
        match self {
            Self::Item(i) => same(&i.item_type),
            Self::Object(p) => {
                p.item_type
                    .as_deref()
                    .or(p.legal_character.as_deref())
                    .is_some_and(same)
                    || p.submission.as_ref().is_some_and(|s| same(&s.kind))
            }
        }
    }

    /// The label of the procedure this item belongs to (schema v0.10.0,
    /// RFC-062); `None` in the object form and for an item without one,
    /// which belongs to the procedure of its article.
    pub fn procedure_label(self) -> Option<&'a str> {
        match self {
            Self::Object(_) => None,
            Self::Item(i) => i.procedure.as_deref(),
        }
    }

    /// The kind of decision, within its legal character.
    pub fn decision_type(self) -> Option<&'a str> {
        match self {
            Self::Object(p) => p.decision_type.as_deref(),
            Self::Item(i) => i.decision_type.as_deref(),
        }
    }

    /// The variant of a decision within its kind (schema v0.10.0, RFC-062),
    /// such as `TOEKENNING`: `variant`, or for a regelwerk written before
    /// that version its `decision_type`, which the variant replaces.
    ///
    /// `None` for a variant that follows from an output
    /// ([`Self::variant_spec`]): it is known only once the article ran.
    pub fn variant(self) -> Option<&'a str> {
        match self.variant_spec() {
            Some(spec) => spec.name(),
            None => self.decision_type(),
        }
    }

    /// How the variant is given (schema v0.10.0, RFC-062): a name, or the
    /// output it follows from.
    pub fn variant_spec(self) -> Option<&'a Variant> {
        match self {
            Self::Object(p) => p.variant.as_ref(),
            Self::Item(i) => i.variant.as_ref(),
        }
    }

    /// Below schema v0.10.0: the procedure (`procedure[].id`) this item
    /// follows, which a regelwerk on v0.10.0 no longer names (RFC-062,
    /// Migration).
    pub fn procedure_id(self) -> Option<&'a str> {
        match self {
            Self::Object(p) => p.procedure_id.as_deref(),
            Self::Item(i) => i.procedure_id.as_deref(),
        }
    }

    /// The moment that counts in law (RFC-045).
    pub fn moment(self) -> Option<&'a Moment> {
        match self {
            Self::Object(p) => p.moment.as_ref(),
            Self::Item(i) => i.moment.as_ref(),
        }
    }

    /// The outputs the item lists; `None` when it lists none, and always for
    /// the object form. Read [`ArticleRoles::outputs_of`] for what it yields.
    pub fn listed_outputs(self) -> Option<&'a [String]> {
        match self {
            Self::Object(_) => None,
            Self::Item(i) => i.outputs.as_deref(),
        }
    }

    /// The outputs the item lists as data derived for it (schema v0.8.4,
    /// RFC-045 §1); `None` when it lists none, and always for the object form.
    pub fn listed_derived(self) -> Option<&'a [String]> {
        match self {
            Self::Object(_) => None,
            Self::Item(i) => i.derived.as_deref(),
        }
    }

    /// For a decision in the list form: what it does with other decisions
    /// (schema v0.8.14); empty for the object form.
    pub fn effects(self) -> &'a [RecordEffect] {
        match self {
            Self::Object(_) => &[],
            Self::Item(i) => i.effects.as_deref().unwrap_or_default(),
        }
    }

    /// For a submission in the list form, up to schema v0.9.0: the article
    /// whose decision it asks for, `<regulation>#<article>`.
    pub fn requests(self) -> Option<&'a str> {
        match self {
            Self::Object(_) => None,
            Self::Item(i) => i.requests.as_deref(),
        }
    }

    /// Whether this is the same produced thing as `other`.
    pub fn same_as(self, other: Produced<'_>) -> bool {
        match (self, other) {
            (Self::Object(a), Produced::Object(b)) => std::ptr::eq(a, b),
            (Self::Item(a), Produced::Item(b)) => std::ptr::eq(a, b),
            _ => false,
        }
    }
}

/// The kinds of submission below schema v0.10.0, a local translation like
/// the stage BESLUIT the old versions implied (RFC-062, Migration). It is
/// used only to lift an old form: a regelwerk below v0.10.0 run where no
/// procedure applies still holds its application apart from its decision.
/// From v0.10.0 the transitions say what an item is to its procedure.
const LEGACY_SUBMISSION_KINDS: &[&str] = &["AANVRAAG", "BEZWAAR", "BEROEP"];

/// The one lift of the v0.9.0 reading of a submission (RFC-062,
/// Migration): whether a regelwerk below schema v0.10.0 meant `kind` as a
/// submission rather than a decision. Every place that reads an old form
/// asks this, and nothing else names the kinds.
pub fn legacy_submission_kind(kind: &str) -> bool {
    LEGACY_SUBMISSION_KINDS.contains(&kind)
}

/// Whether the kinds `a` and `b` name the same kind of act, each by its
/// short name ([`short_kind`]) and read as [`legacy_kind`] reads it: a
/// record kept as a `BESCHIKKING` is a `BESLUIT`, and the address of a
/// record (`<law>#<article>#<KIND>`) names the kind by its short name where
/// the item writes it in full.
pub fn same_kind(a: &str, b: &str) -> bool {
    legacy_kind(short_kind(a)) == legacy_kind(short_kind(b))
}

/// The kind of act a regelwerk below schema v0.10.0 meant by `kind`
/// (RFC-062, Migration): a `BESCHIKKING` was a besluit that is a
/// beschikking (Awb 1:3 lid 2), which from v0.10.0 is the kind `BESLUIT`
/// with that characteristic. Every other kind stays as written.
pub fn legacy_kind(kind: &str) -> &str {
    if kind == "BESCHIKKING" {
        "BESLUIT"
    } else {
        kind
    }
}

/// What an item of `produces` is to its procedure (schema v0.10.0,
/// RFC-062): it fills a node, or stands on its own. The transitions decide
/// it, no list of kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The item fills a node of its procedure: its kind, and its variant
    /// where it names one, is reachable from the start.
    Node,
    /// No node of its procedure takes the item, such as a withdrawal with
    /// `effects`, or no procedure could be composed for it.
    Alone,
}

/// Where an item stands in its procedure (RFC-062), as the transitions give
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub role: Role,
    /// Whether the transitions lead from this item to an item of another
    /// kind in its procedure, as from an application to the decision on it
    /// (Awb 1:3 lid 3). Such an item is a submission: what it leads to is
    /// decided on it.
    pub leads_on: bool,
    /// Whether the transitions lead from this item to a later item of its
    /// own kind in the same article, as from a decision on an advance to the
    /// decision that settles it. Such an item is no submission, but its
    /// article concludes with the later item. An advance in an article of
    /// its own still concludes that article.
    pub leads_to_own_kind: bool,
}

/// What each item of one article is to its procedure (RFC-062): whether it
/// fills a node, whether it leads on to an item of another kind, and what
/// it holds.
/// The engine derives it from the transitions of the regelwerken it has
/// loaded. The object form of `produces` says it itself: `submission` is a
/// submission and its kind the act the article concludes with.
#[derive(Debug, Clone)]
pub struct ArticleRoles<'a> {
    article: &'a Article,
    /// Whether the regelwerk is below schema v0.10.0, whose kinds are read
    /// through [`legacy_kind`].
    legacy: bool,
    /// The items of the list form, with their places, in the order written;
    /// empty for the object form.
    items: Vec<(&'a ProducedItem, Place)>,
}

impl<'a> ArticleRoles<'a> {
    /// The places of the items of `article`, each as `place` gives it, for a
    /// regelwerk below schema v0.10.0 when `legacy`. `place` is asked only
    /// for the items of the list form.
    pub fn new(
        article: &'a Article,
        legacy: bool,
        mut place: impl FnMut(&'a ProducedItem) -> Place,
    ) -> Self {
        let items = match article
            .get_execution_spec()
            .and_then(|exec| exec.produces.as_ref())
        {
            Some(ProducesList::Many(items)) => items.iter().map(|i| (i, place(i))).collect(),
            _ => Vec::new(),
        };
        Self {
            article,
            legacy,
            items,
        }
    }

    /// The article whose items these are.
    pub fn article(&self) -> &'a Article {
        self.article
    }

    /// Whether the regelwerk is below schema v0.10.0.
    pub fn legacy(&self) -> bool {
        self.legacy
    }

    /// Whether the article writes its items under `execution.acts` (schema
    /// v0.10.0), where an item computes exactly the outputs it lists.
    pub fn acts_form(&self) -> bool {
        self.article
            .get_execution_spec()
            .is_some_and(|exec| exec.acts_form)
    }

    /// The place of `item`, an item of this article; `None` for the object
    /// form and for an item of another article.
    pub fn place(&self, item: Produced<'_>) -> Option<Place> {
        match item {
            Produced::Object(_) => None,
            Produced::Item(i) => self
                .items
                .iter()
                .find(|(own, _)| std::ptr::eq(*own, i))
                .map(|(_, place)| *place),
        }
    }

    /// The role of `item`, an item of this article; `None` for the object
    /// form and for an item of another article.
    pub fn role(&self, item: Produced<'_>) -> Option<Role> {
        self.place(item).map(|p| p.role)
    }

    /// The kind of act `item` performs, such as `BESLUIT`; for the object
    /// form the act the article concludes with, its `type` or, below schema
    /// v0.10.0, its legal character.
    pub fn kind(&self, item: Produced<'a>) -> Option<&'a str> {
        match item {
            Produced::Object(p) => p
                .item_type
                .as_deref()
                .or(p.legal_character.as_deref())
                .map(|k| if self.legacy { legacy_kind(k) } else { k }),
            Produced::Item(_) => item.act_kind(self.legacy),
        }
    }

    /// The characteristic of the record `item` gives, such as `BESCHIKKING`
    /// ([`Produced::characteristic`]).
    pub fn characteristic(&self, item: Produced<'a>) -> Option<&'a str> {
        item.characteristic(self.legacy)
    }

    /// The kind of `item` when it is a submission, such as `AANVRAAG`: an
    /// item from which the transitions lead to an item of another kind in
    /// its procedure, or the object form's `submission`.
    pub fn submission_kind(&self, item: Produced<'a>) -> Option<&'a str> {
        match item {
            Produced::Object(p) => p.submission.as_ref().map(|s| s.kind.as_str()),
            // Below schema v0.10.0 a kind that was a submission then stays
            // one, also where no transition leads it on to a loaded decision.
            Produced::Item(i) => (self.place(item).is_some_and(|p| p.leads_on)
                || (self.legacy && legacy_submission_kind(&i.item_type)))
            .then(|| self.kind(item))
            .flatten(),
        }
    }

    /// The item this article concludes with: the one item of it that fills
    /// a node of its procedure and from which the transitions lead to no
    /// item of another kind, and to no later item of its own kind in this
    /// article, such as the decision beside an application, a decision
    /// in a procedure of its own, or the settlement after an advance; or the
    /// object form when it names a kind. An item that stands on its own
    /// beside a procedure, such as a withdrawal, is none. `None` when the
    /// article holds none, or more than one, such as an advance and a grant
    /// without an order between them.
    pub fn concluding(&self) -> Option<Produced<'a>> {
        let mut found = self.article.get_produced().into_iter().filter(|p| match p {
            Produced::Object(o) => o.item_type.is_some() || o.legal_character.is_some(),
            Produced::Item(_) => {
                self.role(*p) == Some(Role::Node)
                    && self.submission_kind(*p).is_none()
                    && !self.place(*p).is_some_and(|pl| pl.leads_to_own_kind)
            }
        });
        let first = found.next()?;
        found.next().is_none().then_some(first)
    }

    /// The item of this article that performs an act of `kind`, such as the
    /// item a record of that kind was made from; the first when several do.
    pub fn item_of_kind(&self, kind: &str) -> Option<Produced<'a>> {
        self.article
            .get_produced()
            .into_iter()
            .find(|p| self.kind(*p) == Some(kind) || self.submission_kind(*p) == Some(kind))
    }

    /// The items that stand on their own in their procedure (RFC-062), such
    /// as a withdrawal with `effects`.
    pub fn alone(&self) -> Vec<Produced<'a>> {
        self.article
            .get_produced()
            .into_iter()
            .filter(|p| self.role(*p) == Some(Role::Alone))
            .collect()
    }

    /// The submission this article establishes (RFC-045): its first item
    /// that leads on to an item of another kind in its procedure.
    pub fn submission(&self) -> Option<Produced<'a>> {
        self.article
            .get_produced()
            .into_iter()
            .find(|p| self.submission_kind(*p).is_some())
    }

    /// The kind of [`Self::submission`], such as `AANVRAAG`.
    pub fn submission_kind_of_article(&self) -> Option<&'a str> {
        self.submission().and_then(|s| self.submission_kind(s))
    }

    /// The names of the outputs that belong to `item`: those it lists under
    /// `outputs`. An item under `execution.acts` (schema v0.10.0) that lists
    /// none computes nothing: it records what is given. Below v0.10.0 an
    /// item that lists none yields nothing if it is a submission, and
    /// otherwise every output of the article that no other item lists and
    /// that it does not list as derived. For the object form that is every
    /// output.
    pub fn outputs_of(&self, item: Produced<'a>) -> Vec<&'a str> {
        if let Some(listed) = item.listed_outputs() {
            return listed.iter().map(String::as_str).collect();
        }
        if matches!(item, Produced::Item(_))
            && (self.acts_form() || self.submission_kind(item).is_some())
        {
            return Vec::new();
        }
        let produced = self.article.get_produced();
        self.article
            .get_outputs()
            .iter()
            .map(|o| o.name.as_str())
            .filter(|name| {
                let in_list = |l: &[String]| l.iter().any(|n| n == name);
                !item.listed_derived().is_some_and(in_list)
                    && !produced.iter().any(|other| {
                        !other.same_as(item) && other.listed_outputs().is_some_and(in_list)
                    })
            })
            .collect()
    }

    /// Whether `fact`, a fact of this article ([`MachineReadable::fact_entries`]),
    /// is recorded on the path of a fact. A fact written under `requires` and
    /// a kind recorded by its kind alone are. An act of schema v0.10.0 is
    /// when an item of its kind lists no `outputs` and is no submission: a
    /// submission lists none either, but it is recorded on its own path, as
    /// what its procedure decides on (RFC-062). An item that stands on its
    /// own may take either path: a duty on a hook article (`required_when`)
    /// stands on its own as well, and is recorded as a fact.
    pub fn records_fact(&self, fact: &ArticleFact) -> bool {
        if !fact.from_act || fact.by_kind_alone {
            return true;
        }
        let Some(kind) = fact.kind.as_deref() else {
            return true;
        };
        self.items.iter().any(|(item, place)| {
            short_kind(&item.item_type) == short_kind(kind)
                && item.outputs.is_none()
                && !place.leads_on
        })
    }

    /// The outputs `item` lists as data derived for it, `derived` (schema
    /// v0.8.4, RFC-045): computed at its act and recorded with it, but not
    /// among its outputs.
    pub fn derived_of(&self, item: Produced<'a>) -> Vec<&'a str> {
        item.listed_derived()
            .into_iter()
            .flatten()
            .map(String::as_str)
            .collect()
    }
}

/// The object form of what an article produces: the legal character of what
/// it yields, the kind of decision, the procedure, and a submission it
/// establishes.
/// May be extended with additional metadata (appeal_period, notification_requirement) as schema evolves.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Produces {
    /// Legal character of the output (e.g., "BESCHIKKING", "TOETS")
    #[serde(default)]
    pub legal_character: Option<String>,
    /// Type of decision (e.g., "TOEKENNING", "GOEDKEURING"), up to schema v0.9.0
    #[serde(default)]
    pub decision_type: Option<String>,
    /// The variant of what the article produces, such as `TOEKENNING`
    /// (schema v0.10.0, RFC-062), in place of `decision_type`; or the output
    /// it follows from ([`Variant`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<Variant>,
    /// Selects a specific AWB procedure variant (RFC-008), up to schema
    /// v0.9.0. When absent, the default procedure for the legal_character is
    /// used.
    #[serde(default)]
    pub procedure_id: Option<String>,
    /// The kind of act the article performs (schema v0.10.0, RFC-062), such
    /// as `BESLUIT`, beside its characteristic in `legal_character`. Below
    /// that version `legal_character` names the kind.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub item_type: Option<String>,
    /// The article establishes something a belanghebbende submits, such as
    /// an application (Awb 1:3 lid 3), that the general law hooks onto with
    /// `applies_to.submission` (RFC-045). Next to the legal character of the
    /// article's own outputs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submission: Option<Submission>,
    /// The moment that counts in law for what this article produces, such as
    /// the receipt of an application (Awb 4:13 lid 1). Metadata for a process
    /// runtime; the engine does not read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moment: Option<Moment>,
}

/// What an article establishes that a belanghebbende submits (RFC-045).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Submission {
    /// The kind of submission, as the law names it, such as `AANVRAAG` (Awb
    /// 1:3 lid 3), `BEZWAAR` (Awb 1:5 lid 1) or `BEROEP` (Awb 8:1, schema
    /// v0.8.10).
    pub kind: String,
}

/// The moment that counts in law for what an article produces (RFC-045).
/// With `parameter`, that parameter's value is the moment; without it, the
/// moment is the one at which a runtime records the fact.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Moment {
    /// The parameter whose value is the moment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameter: Option<String>,
    /// The provision that says why this moment counts, in the schema's
    /// `legalBasis` shape. Required by the schema.
    pub legal_basis: ProvisionReference,
}

/// A single case in an IF operation (cases/default syntax)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Case {
    /// Condition to evaluate
    pub when: ActionValue,
    /// Value to return if condition is true
    pub then: ActionValue,
}

/// Represents a value in an action - can be a literal, variable reference, or nested operation.
///
/// Uses `#[serde(untagged)]` for flexible YAML parsing. The Operation variant is tried first,
/// but this is safe because `ActionOperation` is an internally-tagged enum keyed on `"operation"` -
/// any YAML object lacking an `operation` key will fail to deserialize as ActionOperation and
/// fall through to the Literal variant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ActionValue {
    /// Nested operation (tried first; requires `operation` field to match)
    Operation(Box<ActionOperation>),
    /// Literal value (number, string, boolean, variable reference like "$var", etc.)
    Literal(Value),
}

/// Represents an operation within an action.
///
/// Uses an internally-tagged enum (`"operation"` field) so that each variant
/// only carries the fields it actually needs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "operation")]
pub enum ActionOperation {
    // Comparison (subject + value)
    #[serde(rename = "EQUALS")]
    Equals {
        subject: ActionValue,
        value: ActionValue,
    },
    #[serde(rename = "NOT_EQUALS")]
    NotEquals {
        subject: ActionValue,
        value: ActionValue,
    },
    #[serde(rename = "GREATER_THAN")]
    GreaterThan {
        subject: ActionValue,
        value: ActionValue,
    },
    #[serde(rename = "LESS_THAN")]
    LessThan {
        subject: ActionValue,
        value: ActionValue,
    },
    #[serde(rename = "GREATER_THAN_OR_EQUAL")]
    GreaterThanOrEqual {
        subject: ActionValue,
        value: ActionValue,
    },
    #[serde(rename = "LESS_THAN_OR_EQUAL")]
    LessThanOrEqual {
        subject: ActionValue,
        value: ActionValue,
    },

    // Arithmetic (values)
    #[serde(rename = "ADD")]
    Add { values: Vec<ActionValue> },
    #[serde(rename = "SUBTRACT")]
    Subtract { values: Vec<ActionValue> },
    #[serde(rename = "MULTIPLY")]
    Multiply { values: Vec<ActionValue> },
    #[serde(rename = "DIVIDE")]
    Divide { values: Vec<ActionValue> },

    // Aggregate (values)
    #[serde(rename = "MAX")]
    Max { values: Vec<ActionValue> },
    #[serde(rename = "MIN")]
    Min { values: Vec<ActionValue> },

    // Rounding (unary value + precision; RFC-024)
    #[serde(rename = "ROUND")]
    Round { value: ActionValue, precision: i64 },
    #[serde(rename = "CEIL")]
    Ceil { value: ActionValue, precision: i64 },
    #[serde(rename = "FLOOR")]
    Floor { value: ActionValue, precision: i64 },

    // Logical
    #[serde(rename = "AND")]
    And { conditions: Vec<ActionValue> },
    #[serde(rename = "OR")]
    Or { conditions: Vec<ActionValue> },
    #[serde(rename = "NOT")]
    Not { value: ActionValue },

    // Conditional
    #[serde(rename = "IF", alias = "SWITCH")]
    If {
        cases: Vec<Case>,
        #[serde(default)]
        default: Option<ActionValue>,
    },

    // Null checking
    #[serde(rename = "IS_NULL")]
    IsNull { subject: ActionValue },
    #[serde(rename = "NOT_NULL")]
    NotNull { subject: ActionValue },

    // Collection
    #[serde(rename = "IN")]
    In {
        subject: ActionValue,
        #[serde(default)]
        value: Option<ActionValue>,
        #[serde(default)]
        values: Option<Vec<ActionValue>>,
    },
    #[serde(rename = "NOT_IN")]
    NotIn {
        subject: ActionValue,
        #[serde(default)]
        value: Option<ActionValue>,
        #[serde(default)]
        values: Option<Vec<ActionValue>>,
    },
    #[serde(rename = "LIST")]
    List { items: Vec<ActionValue> },
    /// A row with its own columns (schema v0.8.22): each key of `fields`
    /// names a column, each value is the expression for it.
    #[serde(rename = "RECORD")]
    Record {
        fields: BTreeMap<String, ActionValue>,
    },
    /// Iterate over a collection, evaluating `body` per element (RFC-016).
    ///
    /// The only operation that *defines* a variable rather than reading one:
    /// `as_name` is bound in a child scope that covers `filter` and `body`.
    /// `collection` is evaluated in the scope where the FOREACH itself appears,
    /// which is what lets a nested FOREACH reach an outer binding.
    ///
    /// The field names match the schema exactly. Earlier drafts of RFC-016 used
    /// `subject`/`value`/`where`, and accepting those as aliases was considered,
    /// but no law was ever written with them: FOREACH was a schema-less
    /// `otherOperation` fallback in v0.2.0-v0.4.0 with no fixed field names. An
    /// alias the schema rejects would only make the model accept documents
    /// `just validate` refuses, which is the soundness gap the schema conformance suite
    /// exists to prevent.
    #[serde(rename = "FOREACH")]
    Foreach {
        collection: ActionValue,
        /// The binding as written. `None` when the law omits `as`: the
        /// element is then bound as `item` and an object element's fields are
        /// also bound under their own names. With `as` given, only that name
        /// is bound (RFC-049). See [`foreach_binding`].
        #[serde(default, rename = "as", skip_serializing_if = "Option::is_none")]
        as_name: Option<String>,
        body: ActionValue,
        #[serde(default)]
        filter: Option<ActionValue>,
        #[serde(default)]
        combine: Option<CombineOp>,
    },

    // Date
    #[serde(rename = "AGE")]
    Age {
        date_of_birth: ActionValue,
        reference_date: ActionValue,
    },
    #[serde(rename = "DATE_ADD")]
    DateAdd {
        date: ActionValue,
        #[serde(default)]
        years: Option<ActionValue>,
        #[serde(default)]
        months: Option<ActionValue>,
        #[serde(default)]
        weeks: Option<ActionValue>,
        #[serde(default)]
        days: Option<ActionValue>,
    },
    #[serde(rename = "DATE")]
    Date {
        year: ActionValue,
        month: ActionValue,
        day: ActionValue,
    },
    #[serde(rename = "DAY_OF_WEEK")]
    DayOfWeek { date: ActionValue },
    #[serde(rename = "DATE_DIFF")]
    DateDiff {
        from: ActionValue,
        to: ActionValue,
        /// Unit the difference is expressed in: "days", "months", or "years".
        /// Named `in` in YAML so the operation reads as one clause
        /// ("date diff from X to Y in days").
        #[serde(rename = "in")]
        unit: ActionValue,
    },
    #[serde(rename = "DATE_PART")]
    DatePart {
        date: ActionValue,
        /// Calendar component to read: "year", "month" or "day".
        ///
        /// A plain `String` and not an `ActionValue`: the component to read is
        /// never itself the outcome of a computation, so the schema fixes it to
        /// an enum and the model does not widen that to a variable reference.
        #[serde(rename = "in")]
        part: String,
    },
    #[serde(rename = "START_OF")]
    StartOf {
        date: ActionValue,
        /// Calendar unit to truncate to: "year" or "month".
        #[serde(rename = "in")]
        unit: String,
    },
    /// `percentage` divided by 100 times `of` (schema v0.9.0, RFC-055). The
    /// result has the kind of `of`, so a percentage of an amount is an amount.
    #[serde(rename = "PERCENTAGE_OF")]
    PercentageOf {
        percentage: ActionValue,
        of: ActionValue,
    },
}

/// Aggregation applied to the per-element results of a FOREACH (RFC-016).
///
/// A typed enum rather than a string, so an unknown `combine` is rejected when
/// the law is loaded instead of surfacing as a runtime error mid-evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CombineOp {
    Add,
    Or,
    And,
    Min,
    Max,
    /// The one result: null when the filter left none, an error when it
    /// left more than one (schema v0.8.6). It picks a single element, such
    /// as the record in force on a day, where a lowest or highest of a
    /// string or a date is not defined.
    Only,
    /// The unique results, in the order each first occurs (schema v0.8.21).
    /// Two results are the same when `EQUALS` says so: a number, string,
    /// date or boolean by value, a row or list deeply. Null is a value and
    /// stays once. An empty collection gives an empty array. One value from
    /// several equal ones is `ONLY` over this result.
    Distinct,
}

impl CombineOp {
    /// The name as the law writes it (`ADD`, `OR`, ...).
    pub fn as_str(self) -> &'static str {
        match self {
            CombineOp::Add => "ADD",
            CombineOp::Or => "OR",
            CombineOp::And => "AND",
            CombineOp::Min => "MIN",
            CombineOp::Max => "MAX",
            CombineOp::Only => "ONLY",
            CombineOp::Distinct => "DISTINCT",
        }
    }
}

/// Default name for the FOREACH element binding when `as` is omitted.
///
/// Neutral and language-independent, so it does not collide with the Dutch
/// domain names laws use for their own variables.
pub const DEFAULT_FOREACH_AS: &str = "item";

/// The name a FOREACH binds its element to: its `as`, or
/// [`DEFAULT_FOREACH_AS`] when it has none.
pub fn foreach_binding(as_name: Option<&str>) -> &str {
    as_name.unwrap_or(DEFAULT_FOREACH_AS)
}

impl ActionOperation {
    /// Every operand of the operation, in the order the fields are written.
    ///
    /// Exhaustive over the variants, so a new operation cannot hide an operand
    /// from the walkers built on this (the load check for literal unknowns,
    /// the dependency closure of RFC-043).
    pub fn operands(&self) -> Vec<&ActionValue> {
        match self {
            ActionOperation::Equals { subject, value }
            | ActionOperation::NotEquals { subject, value }
            | ActionOperation::GreaterThan { subject, value }
            | ActionOperation::LessThan { subject, value }
            | ActionOperation::GreaterThanOrEqual { subject, value }
            | ActionOperation::LessThanOrEqual { subject, value } => vec![subject, value],
            ActionOperation::Add { values }
            | ActionOperation::Subtract { values }
            | ActionOperation::Multiply { values }
            | ActionOperation::Divide { values }
            | ActionOperation::Max { values }
            | ActionOperation::Min { values } => values.iter().collect(),
            ActionOperation::Round { value, .. }
            | ActionOperation::Ceil { value, .. }
            | ActionOperation::Floor { value, .. }
            | ActionOperation::Not { value } => vec![value],
            ActionOperation::And { conditions } | ActionOperation::Or { conditions } => {
                conditions.iter().collect()
            }
            ActionOperation::If { cases, default } => cases
                .iter()
                .flat_map(|case| [&case.when, &case.then])
                .chain(default)
                .collect(),
            ActionOperation::IsNull { subject } | ActionOperation::NotNull { subject } => {
                vec![subject]
            }
            ActionOperation::In {
                subject,
                value,
                values,
            }
            | ActionOperation::NotIn {
                subject,
                value,
                values,
            } => std::iter::once(subject)
                .chain(value)
                .chain(values.iter().flatten())
                .collect(),
            ActionOperation::List { items } => items.iter().collect(),
            ActionOperation::Record { fields } => fields.values().collect(),
            ActionOperation::Foreach {
                collection,
                body,
                filter,
                ..
            } => [collection, body].into_iter().chain(filter).collect(),
            ActionOperation::Age {
                date_of_birth,
                reference_date,
            } => vec![date_of_birth, reference_date],
            ActionOperation::DateAdd {
                date,
                years,
                months,
                weeks,
                days,
            } => std::iter::once(date)
                .chain([years, months, weeks, days].into_iter().flatten())
                .collect(),
            ActionOperation::Date { year, month, day } => vec![year, month, day],
            ActionOperation::DayOfWeek { date }
            | ActionOperation::DatePart { date, .. }
            | ActionOperation::StartOf { date, .. } => vec![date],
            ActionOperation::DateDiff { from, to, unit } => vec![from, to, unit],
            ActionOperation::PercentageOf { percentage, of } => vec![percentage, of],
        }
    }

    /// Get the operation name as a static uppercase string (for tracing).
    pub fn operation_name(&self) -> &'static str {
        match self {
            ActionOperation::Equals { .. } => "EQUALS",
            ActionOperation::NotEquals { .. } => "NOT_EQUALS",
            ActionOperation::GreaterThan { .. } => "GREATER_THAN",
            ActionOperation::LessThan { .. } => "LESS_THAN",
            ActionOperation::GreaterThanOrEqual { .. } => "GREATER_THAN_OR_EQUAL",
            ActionOperation::LessThanOrEqual { .. } => "LESS_THAN_OR_EQUAL",
            ActionOperation::Add { .. } => "ADD",
            ActionOperation::Subtract { .. } => "SUBTRACT",
            ActionOperation::Multiply { .. } => "MULTIPLY",
            ActionOperation::Divide { .. } => "DIVIDE",
            ActionOperation::Max { .. } => "MAX",
            ActionOperation::Min { .. } => "MIN",
            ActionOperation::Round { .. } => "ROUND",
            ActionOperation::Ceil { .. } => "CEIL",
            ActionOperation::Floor { .. } => "FLOOR",
            ActionOperation::And { .. } => "AND",
            ActionOperation::Or { .. } => "OR",
            ActionOperation::Not { .. } => "NOT",
            ActionOperation::If { .. } => "IF",
            ActionOperation::IsNull { .. } => "IS_NULL",
            ActionOperation::NotNull { .. } => "NOT_NULL",
            ActionOperation::In { .. } => "IN",
            ActionOperation::NotIn { .. } => "NOT_IN",
            ActionOperation::List { .. } => "LIST",
            ActionOperation::Record { .. } => "RECORD",
            ActionOperation::Foreach { .. } => "FOREACH",
            ActionOperation::Age { .. } => "AGE",
            ActionOperation::DateAdd { .. } => "DATE_ADD",
            ActionOperation::Date { .. } => "DATE",
            ActionOperation::DayOfWeek { .. } => "DAY_OF_WEEK",
            ActionOperation::DateDiff { .. } => "DATE_DIFF",
            ActionOperation::DatePart { .. } => "DATE_PART",
            ActionOperation::StartOf { .. } => "START_OF",
            ActionOperation::PercentageOf { .. } => "PERCENTAGE_OF",
        }
    }
}

/// Action definition in execution spec
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Action {
    #[serde(default)]
    pub output: Option<String>,
    #[serde(default)]
    pub operation: Option<Operation>,
    /// Single value (can be literal, variable reference, or nested operation)
    #[serde(default)]
    pub value: Option<ActionValue>,
    /// Multiple values for aggregate/arithmetic operations
    #[serde(default)]
    pub values: Option<Vec<ActionValue>>,
    /// Subject for comparison operations
    #[serde(default)]
    pub subject: Option<ActionValue>,
    /// Conditions for AND/OR operations
    #[serde(default)]
    pub conditions: Option<Vec<ActionValue>>,
    /// Decimal places for rounding operations (ROUND/CEIL/FLOOR; RFC-024)
    #[serde(default)]
    pub precision: Option<i64>,
    /// Delegation resolution: take the value from an implementing regulation.
    /// Parsed but not yet executed by the engine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolve: Option<ResolveSpec>,
    /// The provision this action carries out (RFC-039). Read onto the action's
    /// trace step, so a result can cite the sentence it follows from rather
    /// than only the article it was reached through.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_basis: Option<ProvisionReference>,
}

impl Action {
    /// The operands written on the action itself: `value`, and for the
    /// action-level operation shape `subject`, `values` and `conditions`.
    pub fn operands(&self) -> impl Iterator<Item = &ActionValue> {
        self.value
            .iter()
            .chain(self.subject.iter())
            .chain(self.values.iter().flatten())
            .chain(self.conditions.iter().flatten())
    }
}

/// Delegation resolution on an action: which implementing regulation supplies
/// the value.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ResolveSpec {
    /// Regulatory layer to search for an implementation
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub resolve_type: Option<String>,
    /// Output field to retrieve from the implementation
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    /// Matching criteria for selecting the right implementation
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#match: Option<BTreeMap<String, Value>>,
}

/// Execution specification within machine_readable section
///
/// The acts performed under the article are `acts` from schema v0.10.0
/// (RFC-062): always a list, each act with its `kind`. Before it they are
/// `produces`, one object or a list of items with a `type`. The model holds
/// both in [`Self::produces`] and remembers which key the article used
/// ([`Self::acts_form`]), so it writes the article back as it was written.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(try_from = "ExecutionRepr", into = "ExecutionRepr")]
pub struct Execution {
    /// What is performed under the article: `acts` or `produces` as
    /// written.
    pub produces: Option<ProducesList>,
    pub parameters: Option<Vec<Parameter>>,
    pub input: Option<Vec<Input>>,
    pub output: Option<Vec<Output>>,
    pub actions: Option<Vec<Action>>,
    /// Whether the article wrote its acts as `acts` (schema v0.10.0), not
    /// as `produces`. Only a list is written as `acts`: code that sets this
    /// beside the object form of `produces` gets that object written back as
    /// `produces`.
    pub acts_form: bool,
}

/// [`Execution`] as written: `acts` or `produces`, never both.
#[derive(Serialize, Deserialize)]
struct ExecutionRepr {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    acts: Option<ActsList>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    produces: Option<ProducesList>,
    #[serde(default)]
    parameters: Option<Vec<Parameter>>,
    #[serde(default)]
    input: Option<Vec<Input>>,
    #[serde(default)]
    output: Option<Vec<Output>>,
    #[serde(default)]
    actions: Option<Vec<Action>>,
}

/// `acts` as written: a list of acts, each writing its kind as `kind`.
struct ActsList(Vec<ProducedItem>);

impl Serialize for ActsList {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::{Error, SerializeSeq};
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for item in &self.0 {
            // A YAML mapping keeps the order of its keys, so the act writes
            // `kind` where the item writes `type`: first.
            let value = serde_yaml_ng::to_value(item).map_err(S::Error::custom)?;
            let serde_yaml_ng::Value::Mapping(fields) = value else {
                return Err(S::Error::custom("an act serializes as a mapping"));
            };
            let renamed: serde_yaml_ng::Mapping = fields
                .into_iter()
                .map(|(key, value)| match key {
                    serde_yaml_ng::Value::String(name) if name == "type" => {
                        (serde_yaml_ng::Value::String("kind".to_string()), value)
                    }
                    key => (key, value),
                })
                .collect();
            seq.serialize_element(&renamed)?;
        }
        seq.end()
    }
}

impl<'de> Deserialize<'de> for ActsList {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Vec::<ProducedItem>::deserialize(deserializer).map(ActsList)
    }
}

impl TryFrom<ExecutionRepr> for Execution {
    type Error = String;

    fn try_from(repr: ExecutionRepr) -> Result<Self, Self::Error> {
        let (produces, acts_form) = match (repr.acts, repr.produces) {
            (Some(_), Some(_)) => {
                return Err("an execution has `acts` or `produces`, not both".to_string());
            }
            (Some(acts), None) => (Some(ProducesList::Many(acts.0)), true),
            (None, produces) => (produces, false),
        };
        Ok(Self {
            produces,
            parameters: repr.parameters,
            input: repr.input,
            output: repr.output,
            actions: repr.actions,
            acts_form,
        })
    }
}

impl From<Execution> for ExecutionRepr {
    fn from(execution: Execution) -> Self {
        let (acts, produces) = match (execution.acts_form, execution.produces) {
            (true, Some(ProducesList::Many(items))) => (Some(ActsList(items)), None),
            (_, produces) => (None, produces),
        };
        Self {
            acts,
            produces,
            parameters: execution.parameters,
            input: execution.input,
            output: execution.output,
            actions: execution.actions,
        }
    }
}

/// Definition value in definitions section.
///
/// A constant may be a bare value (`naam: 123`, backward-compatible) or the
/// optionally-structured form carrying a `type` and `type_spec` so it can
/// declare its quantity-kind (RFC-023).
///
/// Since schema v0.9.0 (RFC-055) the structured form takes no key besides
/// `value`, `type`, `type_spec` and `description`, and a bare value is never a mapping. The
/// model reads every version, where a bare mapping and other keys were
/// allowed, so the schema enforces that shape and the model does not.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Definition {
    /// Structured form: `value` plus optional `type`/`type_spec` (RFC-023).
    Structured {
        value: Value,
        #[serde(rename = "type", default)]
        def_type: Option<ParameterType>,
        #[serde(default)]
        type_spec: Option<TypeSpec>,
        /// What the constant stands for, for a reader; the engine does not read it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        description: Option<String>,
    },
    /// Simple value (for backward compatibility)
    Simple(Value),
}

impl Definition {
    /// Get the value from this definition
    pub fn value(&self) -> &Value {
        match self {
            Definition::Structured { value, .. } => value,
            Definition::Simple(v) => v,
        }
    }

    /// The declared unit of this constant, if any (RFC-023). Bare constants and
    /// structured constants without a `type_spec.unit` return `None`.
    pub fn unit(&self) -> Option<&str> {
        match self {
            Definition::Structured { type_spec, .. } => {
                type_spec.as_ref().and_then(|t| t.unit.as_deref())
            }
            Definition::Simple(_) => None,
        }
    }
}

/// Default execution block for an open term (used when no implementing regulation exists)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OpenTermDefault {
    #[serde(default)]
    pub actions: Option<Vec<Action>>,
}

/// Open term declared by an article — a value that can or must be filled by
/// implementing regulations at a lower level.
///
/// Any regulatory layer can declare open_terms. A law (`WET`) typically has
/// `required: true` with no default, while lower layers often provide defaults
/// that can be refined further down.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OpenTerm {
    /// Identifier for this open term (e.g., "standaardpremie")
    pub id: String,
    /// Human-readable description
    #[serde(default)]
    pub description: Option<String>,
    /// Data type of the expected value
    #[serde(rename = "type")]
    pub term_type: ParameterType,
    /// Unit and precision of the expected value, as on a field (schema
    /// v0.9.0, RFC-055).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub type_spec: Option<TypeSpec>,
    /// Whether an implementation is mandatory (default: true)
    #[serde(default = "default_true")]
    pub required: bool,
    /// Who is authorized to fill this term (e.g., "minister")
    #[serde(default)]
    pub delegated_to: Option<String>,
    /// Expected regulatory layer of the implementation
    #[serde(default)]
    pub delegation_type: Option<String>,
    /// The regulation the article itself names as the one that fills this term
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_source: Option<String>,
    /// Marks the term as judged per individual case (Awb 3:46), with in
    /// words who judges it. Who gives the finding is not read from these
    /// words: it is [`Self::competent_authority`], or else the authority
    /// that executes the article (RFC-048 §2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decided_per_case_by: Option<String>,
    /// Legal basis text
    #[serde(default)]
    pub legal_basis: Option<String>,
    /// Default execution if no implementing regulation exists
    #[serde(default)]
    pub default: Option<OpenTermDefault>,
    /// Who may answer this term (schema v0.8.8, RFC-051 §2), wherever a
    /// binding of it runs (RFC-048 §4): one named authority or a list. The
    /// article's own `competent_authority` says who decides (RFC-002),
    /// which is another question. On a term judged per case it also says
    /// who gives the finding (RFC-048 §2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub competent_authority: Option<CompetentAuthority>,
    /// Schema v0.8.8's rule to merge the answers of the competent cells,
    /// which v0.8.13 removed: one question goes to one cell (RFC-048 §4).
    /// The model reads it only so the engine can refuse it at load instead
    /// of dropping it silently; it is never written back.
    #[serde(default, skip_serializing, deserialize_with = "present")]
    pub combine: Option<serde_json::Value>,
}

impl OpenTerm {
    /// Whether the term carries a default the engine can run. `default: {}`
    /// or `default: {actions: []}` resolves to `null` ("using empty
    /// default"), and counts as no default.
    pub fn has_default(&self) -> bool {
        self.default
            .as_ref()
            .is_some_and(|d| d.actions.as_ref().is_some_and(|a| !a.is_empty()))
    }
}

fn default_true() -> bool {
    true
}

/// A fact an article declares: before schema v0.10.0 an entry of
/// `requires`, from v0.10.0 an act of a declared kind, which the model
/// derives in this shape ([`MachineReadable::fact_entries`], RFC-062).
///
/// Before v0.10.0 every field is optional, so an entry of `requires` names
/// either a dependency on another provision (`article`, `law`, `regeling`,
/// `koninklijk_besluit`, `values`) or, since schema v0.8.7, a fact (`fact`),
/// with the parameters it holds (RFC-051). Schema v0.10.0 drops the list:
/// a fact is an act, and the dependency fields stay here to read older
/// versions.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ArticleFact {
    /// Article number within this law
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub article: Option<String>,
    /// Name of the external law depended on
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub law: Option<String>,
    /// Name of the ministerial regulation depended on
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regeling: Option<String>,
    /// Name of the royal decree depended on
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub koninklijk_besluit: Option<String>,
    /// Values/outputs required from the dependency
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<Vec<String>>,
    /// A fact the article requires to exist (schema v0.8.7, RFC-051), by a
    /// name unique within the article. The law says what it holds, not when
    /// it arises.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fact: Option<String>,
    /// With `fact`: the article's parameters the fact holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameters: Option<Vec<String>>,
    /// With `fact`: what the fact is, in words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// With `fact`: who establishes it (schema v0.8.8, RFC-051), one named
    /// authority or a list, such as the GGD for a medical examination.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub competent_authority: Option<CompetentAuthority>,
    /// With `fact`: the earlier records an instance of the fact revokes
    /// (schema v0.8.15), such as the receipt of a copy of a ruling that
    /// annuls a decision (Awb 8:72 lid 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effects: Option<Vec<RecordEffect>>,
    /// With `fact`, on an article that fires as a hook (schema v0.8.26,
    /// RFC-060): a `$`-reference to a boolean output of the article. When
    /// the hook fires on a record and the output is true, the fact is
    /// required for that record and stands open until the cell records it,
    /// referring to that record. Without it the entry requires nothing to
    /// happen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// With `fact` and `when` (schema v0.8.27, RFC-061): another fact of the
    /// same article, as its `fact` names it. The fact is required for a
    /// record only once that other fact is recorded for the same record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    /// With `fact` (schema v0.10.0, RFC-062): the kind of act an instance
    /// of the fact is, a kind a rulework declares under `act_kinds`, such as
    /// AFGIFTE for the issue of a parking card. The cell records it as an
    /// act of that kind, fills the field of the kind that holds the date of
    /// the act, and the hooks on that kind of act fire. Without it the fact
    /// is an executogram.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Whether the fact is an act of schema v0.10.0, derived from an item
    /// or a kind rather than written under `requires`.
    #[serde(skip)]
    pub from_act: bool,
    /// Whether the fact is a kind the article declares with no item for
    /// it: an act recorded by its kind alone (schema v0.10.0, RFC-062).
    #[serde(skip)]
    pub by_kind_alone: bool,
}

impl ArticleFact {
    /// What an instance of this fact does with earlier records (schema
    /// v0.8.15); empty when it does nothing.
    pub fn effects(&self) -> &[RecordEffect] {
        self.effects.as_deref().unwrap_or_default()
    }

    /// The name of the output `when` refers to, without its `$` (schema
    /// v0.8.26); `None` when the entry has no `when`.
    pub fn when_output(&self) -> Option<&str> {
        self.when
            .as_deref()
            .map(|w| w.strip_prefix('$').unwrap_or(w))
    }

    /// Whether `fact` names a fact another article declares,
    /// `<regulation>#<article>#<fact>` (schema v0.8.27, RFC-061), rather than
    /// declaring one by its own name. What such a fact holds and who
    /// establishes it come from that declaration.
    pub fn names_declared_fact(&self) -> bool {
        self.fact.as_deref().is_some_and(is_fact_reference)
    }

    /// The fact this entry requires as `<regulation>#<article>#<fact>`, for
    /// an entry of article `article` of `law_id`: the reference itself where
    /// `fact` is one, else the fact this entry declares. `None` without
    /// `fact`.
    pub fn fact_reference(&self, law_id: &str, article: &str) -> Option<String> {
        let fact = self.fact.as_deref()?;
        Some(if is_fact_reference(fact) {
            fact.to_string()
        } else {
            format!("{law_id}#{article}#{fact}")
        })
    }
}

/// Declares that this article fills an open term from a higher-level law.
/// Maps to the "Gelet op" clause in Dutch legislation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImplementsDeclaration {
    /// The $id of the higher-level law being implemented
    pub law: String,
    /// Article number in the higher law that declares the open_term
    pub article: String,
    /// The open_term id being filled
    pub open_term: String,
    /// Legal reference text (e.g., "Gelet op artikel 4 van de Wet op de zorgtoeslag")
    #[serde(default)]
    pub gelet_op: Option<String>,
    /// The article a hook fires on (schema v0.8.24, RFC-058), for an open term
    /// of an article that fires as a hook. With it the filling applies only
    /// while the hook fires on that article, and reads that article's scope.
    /// Without it the filling applies wherever the declaring article runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<HookHostReference>,
}

/// The article a hook fires on, as an `implements` names it (schema v0.8.24,
/// RFC-058): the article that establishes the application or gives the
/// decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HookHostReference {
    /// The $id of the law of that article.
    pub law: String,
    /// The number of that article.
    pub article: String,
}

/// Lifecycle point at which a hook fires
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HookPoint {
    /// Fires between open-term resolution and action execution
    PreActions,
    /// Fires between action execution and result return
    PostActions,
}

impl HookPoint {
    /// Returns the hook point as a lowercase static string.
    pub fn as_str(&self) -> &'static str {
        match self {
            HookPoint::PreActions => "pre_actions",
            HookPoint::PostActions => "post_actions",
        }
    }
}

/// Filter that determines when a hook fires
///
/// From schema v0.10.0 (RFC-062) it is the address of an act
/// (`actPattern`): an object with `kind` and the narrowings `article`,
/// `legal_character`, `variant`, `refers_to` and `leads_to`. Before that
/// version it names a legal character and a stage, or a kind of submission.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HookFilter {
    /// The kind of act this hook fires on, such as `AANVRAAG` or
    /// `BEKENDMAKING` (schema v0.10.0, RFC-062). Required from that version,
    /// where it replaces `stage` and `submission`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// With `kind`: only the act performed under this article (schema
    /// v0.10.0), short for an article of the hook's own regelwerk or
    /// `<regulation>#<article>`: the article of its item, or for an act
    /// without one the article that declares its kind.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "optional_article_address"
    )]
    pub article: Option<String>,
    /// Match articles that produce this legal character (e.g., "BESCHIKKING");
    /// with `kind`, only an act whose own record has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_character: Option<String>,
    /// Optionally narrow to a specific decision type (e.g., "TOEKENNING")
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision_type: Option<String>,
    /// Optionally narrow to an act whose own record is of this variant
    /// (schema v0.10.0, RFC-062), in place of `decision_type`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    /// With `kind`: only an act that refers to a record that matches, such
    /// as the decision an announcement makes known (schema v0.10.0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refers_to: Option<ActRelation>,
    /// With `kind`: only an act that leads through the transitions to an
    /// item that matches, such as the decision an application asks for
    /// (schema v0.10.0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leads_to: Option<ActRelation>,
    /// Lifecycle stage at which this hook fires (e.g., "BESLUIT", "BEKENDMAKING")
    /// When absent, defaults to BESLUIT for backward compatibility.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    /// Match articles that establish a submission of this kind (RFC-045),
    /// such as `AANVRAAG`: Awb 4:2 applies to every application. A hook names
    /// either this or `legal_character`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submission: Option<String>,
    /// With `submission`: only the submission that this article establishes
    /// (`<regulation>#<article>`, without a paragraph). A hook without it
    /// applies to every submission of the kind.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "optional_article_reference"
    )]
    pub established_by: Option<String>,
    /// With `legal_character`: only the decision that this article takes
    /// (`<regulation>#<article>`, without a paragraph), such as the decision
    /// on an objection, from schema v0.8.25 up to v0.9. A hook without it
    /// applies to every decision of the legal character. Schema v0.10.0
    /// replaces it with `article` and `refers_to`.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "optional_article_reference"
    )]
    pub basis: Option<String>,
}

/// Whether `s` is an article reference of the schema (`articleReference`):
/// `<regulation>#<article>` with no ` lid <n>` (schema pattern
/// `^[a-z0-9_]+#[A-Za-z0-9]([A-Za-z0-9:._ -]*[A-Za-z0-9])?$`, `not` the
/// pattern ` lid [0-9]`). An article with a space, such as Kieswet `G 1`, is
/// one.
pub fn is_article_reference(s: &str) -> bool {
    let Some((regulation, article)) = s.split_once('#') else {
        return false;
    };
    let alnum = |c: char| c.is_ascii_alphanumeric();
    let names_paragraph = s
        .match_indices(" lid ")
        .any(|(i, m)| s[i + m.len()..].starts_with(|c: char| c.is_ascii_digit()));
    !regulation.is_empty()
        && regulation
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && article.starts_with(alnum)
        && article.ends_with(alnum)
        && article
            .chars()
            .all(|c| alnum(c) || matches!(c, ':' | '.' | '_' | ' ' | '-'))
        && !names_paragraph
}

/// Whether `s` is an article as an act's address names it (schema v0.10.0,
/// RFC-062): an article reference (`<regulation>#<article>`,
/// [`is_article_reference`]), or the number alone, short for an article of
/// the regelwerk that writes it, such as `7:11`.
pub fn is_article_address(s: &str) -> bool {
    if s.contains('#') {
        is_article_reference(s)
    } else {
        is_article_reference(&format!("r#{s}"))
    }
}

/// The full name of the article `article` as the regelwerk `own_law` writes
/// it in an act's address: `<own_law>#<article>` for a short number, and a
/// full reference as it is. A short number never takes over the regelwerk of
/// the kind beside it (RFC-062).
pub fn full_article<'a>(article: &'a str, own_law: &str) -> std::borrow::Cow<'a, str> {
    if article.contains('#') {
        std::borrow::Cow::Borrowed(article)
    } else {
        std::borrow::Cow::Owned(format!("{own_law}#{article}"))
    }
}

/// A reference to aggregates (`source.projections`) split into the
/// reduction and the article of its aggregate: `<regulation>#<article>`
/// (schema v0.8.19), or the reduction alone, as up to v0.8.18.
pub fn split_projections(reference: &str) -> (&str, Option<&str>) {
    match reference.split_once('#') {
        Some((regulation, article)) => (regulation, Some(article)),
        None => (reference, None),
    }
}

/// Whether `s` names a fact an article requires, `<regulation>#<article>#<fact>`
/// (schema v0.8.7): an article reference, `#`, and a fact name in lowercase
/// letters, digits and underscores, or from schema v0.10.0 the kind of the
/// act in capitals (RFC-062). An article number holds no `#`, so the last one
/// separates the fact.
pub fn is_fact_reference(s: &str) -> bool {
    let Some((article, fact)) = s.rsplit_once('#') else {
        return false;
    };
    is_article_reference(article) && (names_fact(fact) || names_kind(fact))
}

/// Whether `segment` is the name of a kind of act in capitals, such as
/// `AFGIFTE`, by which schema v0.10.0 addresses a fact (RFC-062).
pub fn names_kind(segment: &str) -> bool {
    segment.starts_with(|c: char| c.is_ascii_uppercase())
        && segment
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// Deserialize an optional string that, when present, must be a fact
/// reference ([`is_fact_reference`]).
fn optional_fact_reference<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<String>::deserialize(deserializer)?
        .map(|s| {
            if is_fact_reference(&s) {
                Ok(s)
            } else {
                Err(serde::de::Error::custom(format!(
                    "'{s}' is not <regulation>#<article>#<fact>"
                )))
            }
        })
        .transpose()
}

/// Deserialize an optional string that, when present, must be an
/// [`is_article_reference`].
fn optional_article_reference<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<String>::deserialize(deserializer)?
        .map(|s| {
            if is_article_reference(&s) {
                Ok(s)
            } else {
                Err(serde::de::Error::custom(format!(
                    "'{s}' is not <regulation>#<article> without a paragraph"
                )))
            }
        })
        .transpose()
}

/// Deserialize an optional article of an act's address
/// ([`is_article_address`]).
fn optional_article_address<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<String>::deserialize(deserializer)?
        .map(|s| {
            if is_article_address(&s) {
                Ok(s)
            } else {
                Err(serde::de::Error::custom(format!(
                    "'{s}' is not an article number or <regulation>#<article>, without a \
                     paragraph"
                )))
            }
        })
        .transpose()
}

/// Whether `s` is a variable reference of the schema (`variableReference`):
/// `$` and a name, optionally followed by `.field` steps (schema pattern
/// `^\$[A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)*$`).
pub fn is_variable_reference(s: &str) -> bool {
    let Some(path) = s.strip_prefix('$') else {
        return false;
    };
    path.split('.').all(|step| {
        step.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && step.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// Deserialize an optional `source.article`: an [`is_article_reference`] or
/// an [`is_variable_reference`].
fn optional_article_target<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<String>::deserialize(deserializer)?
        .map(|s| {
            if is_article_reference(&s) || is_variable_reference(&s) {
                Ok(s)
            } else {
                Err(serde::de::Error::custom(format!(
                    "'{s}' is neither <regulation>#<article> without a paragraph nor a \
                     $-reference"
                )))
            }
        })
        .transpose()
}

/// Deserialize an optional, non-empty list of [`is_variable_reference`]s.
fn optional_variable_references<'de, D>(deserializer: D) -> Result<Option<Vec<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let Some(references) = Option::<Vec<String>>::deserialize(deserializer)? else {
        return Ok(None);
    };
    if references.is_empty() {
        return Err(serde::de::Error::custom(
            "parameters_from lists at least one $-reference",
        ));
    }
    if let Some(bad) = references.iter().find(|r| !is_variable_reference(r)) {
        return Err(serde::de::Error::custom(format!(
            "'{bad}' in parameters_from is no $-reference"
        )));
    }
    Ok(Some(references))
}

/// Record that a key is present, whatever it holds: also a bare key or an
/// explicit `null`, which plain `Option` would read as absent.
fn present<'de, D>(deserializer: D) -> Result<Option<serde_json::Value>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    serde_json::Value::deserialize(deserializer).map(Some)
}

/// Declaration that an article fires as a hook on matching lifecycle events (RFC-007)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HookDeclaration {
    /// When in the lifecycle this hook fires
    pub hook_point: HookPoint,
    /// What triggers this hook
    pub applies_to: HookFilter,
}

/// Declaration that an article overrides another article's output (RFC-007, lex specialis)
///
/// Used for "in afwijking van artikel X" patterns where one law unilaterally
/// replaces another law's output value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "OverrideDeclarationFields")]
pub struct OverrideDeclaration {
    /// The $id of the law being overridden
    pub law: String,
    /// The article number being overridden
    pub article: String,
    /// The specific output being replaced
    pub output: String,
    /// The overridden output does not arise at all, rather than taking another
    /// value.
    ///
    /// "Bestaat geen aanspraak" is not an entitlement of zero. With an
    /// entitlement of zero there is a decision carrying legal remedies and a
    /// ground for recovery; with no entitlement there is neither. An engine
    /// reads this flag and needs no knowledge of administrative law to act on
    /// it, which is why the ground sits in a quotation beside it rather than in
    /// a vocabulary the engine would have to interpret.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub voids: bool,
    /// The words of this article that establish the override, verbatim.
    ///
    /// Required when `voids` is set, optional otherwise: see
    /// [`OverrideDeclarationFields`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_text_excerpt: Option<String>,
}

/// The wire shape of an [`OverrideDeclaration`], before the one rule the field
/// types cannot carry.
///
/// A void without a ground is the shape that must not be expressible. Voiding
/// says the entitlement does not arise at all, and the only thing a person
/// gets back for that is the words that exclude them. A replacement needs no
/// quotation, so the field stays optional and the requirement is conditional,
/// which no field type expresses. The schema states it as a conditional, and
/// the model has to reject the same file or the two disagree about what a
/// valid law is.
#[derive(Deserialize)]
struct OverrideDeclarationFields {
    law: String,
    article: String,
    output: String,
    #[serde(default)]
    voids: bool,
    #[serde(default)]
    legal_text_excerpt: Option<String>,
}

impl TryFrom<OverrideDeclarationFields> for OverrideDeclaration {
    type Error = String;

    fn try_from(fields: OverrideDeclarationFields) -> Result<Self, Self::Error> {
        if fields.voids && fields.legal_text_excerpt.is_none() {
            return Err(format!(
                "override on {}:{} voids `{}` without `legal_text_excerpt`: \
                 a void must quote the words that exclude the entitlement",
                fields.law, fields.article, fields.output
            ));
        }
        Ok(Self {
            law: fields.law,
            article: fields.article,
            output: fields.output,
            voids: fields.voids,
            legal_text_excerpt: fields.legal_text_excerpt,
        })
    }
}

/// A required input for a procedure stage
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageRequirement {
    /// Name of the required input
    pub name: String,
    /// Data type of the required input
    #[serde(rename = "type")]
    pub req_type: ParameterType,
}

/// A stage in an AWB-defined procedure lifecycle (RFC-008). Unknown keys are
/// refused, so a stage that still lists `act_date`, which schema v0.10.0
/// moved to the field of the kind of act, does not lose it without a word.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    /// Stage name (e.g., "AANVRAAG", "BESLUIT", "BEKENDMAKING")
    pub name: String,
    /// Human-readable description
    #[serde(default)]
    pub description: Option<String>,
    /// External inputs required to enter this stage
    #[serde(default)]
    pub requires: Option<Vec<StageRequirement>>,
    /// The kind of act this stage performs (schema v0.10.0, RFC-062), such
    /// as `BESCHIKKING` or `BEKENDMAKING`. A stage without it performs no act.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// The variant of the act this stage performs (schema v0.10.0,
    /// RFC-062), such as `VOORSCHOT` beside a final decision: a template may
    /// have more than one stage that takes a decision, each of its own
    /// variant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    /// The article the act of this stage is performed under
    /// (`<law>#<article>`), in a procedure the engine composes from the
    /// transitions (schema v0.10.0, RFC-062). A stage list written before
    /// that version has none, and no regelwerk writes it.
    #[serde(skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub article: Option<String>,
}

impl ProcedureDefinition {
    /// The stage of this procedure that performs an act for which
    /// `performs` holds, under `article` (`<law>#<article>`) where a stage
    /// of such an act names that article, and otherwise the first. A
    /// procedure can hold two acts of one kind, each the item of its own
    /// article, such as an advance and the decision that settles it.
    pub fn stage_performing(
        &self,
        article: &str,
        mut performs: impl FnMut(&Stage) -> bool,
    ) -> Option<&Stage> {
        let matching: Vec<&Stage> = self.stages.iter().filter(|s| performs(s)).collect();
        matching
            .iter()
            .find(|s| s.article.as_deref() == Some(article))
            .or_else(|| matching.first())
            .copied()
    }

    /// Whether the stages of this template name the act they perform
    /// (`stages[].kind`, schema v0.10.0, RFC-062). A template written before
    /// names none, and its stage names say the act.
    pub fn names_acts(&self) -> bool {
        self.stages.iter().any(|s| s.kind.is_some())
    }

    /// The stages that take a decision of the kind the template applies to
    /// (schema v0.10.0, RFC-062): the decisions of the procedure. The kind
    /// is compared by its short name (`<$id>#<kind>` and `<kind>` alike).
    pub fn decision_stages(&self) -> impl Iterator<Item = &Stage> {
        let character = short_kind(&self.applies_to.legal_character).to_string();
        self.stages.iter().filter(move |s| {
            s.kind
                .as_deref()
                .is_some_and(|a| short_kind(a) == character)
        })
    }
}

/// Filter for which legal character a procedure applies to
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProcedureAppliesTo {
    /// Legal character (e.g., "BESCHIKKING")
    pub legal_character: String,
}

/// A procedure definition — an AWB-defined lifecycle for a legal character (RFC-008)
///
/// Procedures are defined by the AWB, not by specific laws. Laws declare which
/// procedure they participate in via `produces.legal_character`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProcedureDefinition {
    /// Unique identifier for this procedure (e.g., "beschikking", "beschikking_uov")
    pub id: String,
    /// Whether this is the default procedure for its legal_character
    #[serde(default)]
    pub default: Option<bool>,
    /// Which legal character this procedure governs
    pub applies_to: ProcedureAppliesTo,
    /// Ordered sequence of lifecycle stages
    pub stages: Vec<Stage>,
}

/// What has to change before a marked article can be translated in full.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MarkingResolution {
    /// The operation does not exist and must be built (statutory rounding,
    /// extracting the year from a date). Building one reaches past the engine:
    /// schema, model, evaluation, the BDD grammar and the frontend all carry
    /// it, so the value names what has to be added rather than where it runs.
    Operation,
    /// The operation set is not the problem; the format has no shape for this
    /// construct (quantification over persons, a rule about a set rather than a
    /// value, a legal fiction).
    Model,
}

impl MarkingResolution {
    /// The value as it is written in YAML.
    pub fn as_str(&self) -> &'static str {
        match self {
            MarkingResolution::Operation => "operation",
            MarkingResolution::Model => "model",
        }
    }
}

/// A construct in an article that the format itself cannot express (schema v0.7.0).
///
/// A marking is a flag on an article that is otherwise worked out: it names the
/// one thing that does not fit and leaves everything that does fit standing. It
/// is the opposite of an [`OpenTerm`], which says the language expresses this
/// fine and the content is filled elsewhere.
///
/// The engine acts on markings, and it acts on them the way it acts on an
/// [`UntranslatableEntry`]. The four RFC-012 modes read both channels: an
/// unaccepted marking stops execution, an accepted one runs the partial logic.
/// That has to be so, because the laws migrated to v0.7.0 carry markings where
/// they used to carry untranslatables, and reading only the old channel would
/// let a flagged article execute as if nothing were flagged. See
/// `flagged_constructs` in the engine's service layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Marking {
    /// The construct that cannot be expressed, in the words the article uses.
    pub about: String,
    /// Why the construct does not fit, in terms of what the format does have.
    ///
    /// The diagnosis, and the half that cannot be recovered from the other
    /// fields: `resolved_by` follows from it and not the other way round.
    /// Without it a marking states a wish, and a gap someone examined reads
    /// the same as one nobody did.
    pub reason: String,
    /// Whether resolving this needs a new engine operation or a new model shape.
    pub resolution: MarkingResolution,
    /// The change that would resolve it, named concretely enough to become work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_by: Option<String>,
    /// The values in this article that cannot be produced because of this
    /// marking. An empty list is a statement and not an omission: it says the
    /// marking is a flag on an article that is otherwise worked out, and that
    /// only the explanation is incomplete.
    ///
    /// Read by nobody here. The engine decides what a marked article does from
    /// `accepted` and the modes of RFC-012, which do not consult this field;
    /// the rule that a named value is absent from the article's actions is
    /// enforced by the enrichment gate when the file is written. The schema is
    /// the canonical statement of both.
    pub target: Vec<String>,
    /// The words from this article's own legal text that the marking hangs on.
    pub legal_text_excerpt: String,
    /// Whether a human has reviewed and acknowledged this gap.
    #[serde(default)]
    pub accepted: bool,
}

/// A top-level document property an article establishes (schema v0.7.0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeclaredProperty {
    Name,
    OfficieleTitel,
    ValidFrom,
    ValidTo,
    RegulatoryLayer,
    LegalBasis,
}

/// Declaration that this article fixes a document property (schema v0.7.0).
///
/// A citation title, a commencement date or a scope in time is not a
/// calculation, and it is not nothing either: it fixes a value the rest of the
/// corpus and every trace depend on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Declaration {
    /// The document property this article fixes.
    pub property: DeclaredProperty,
    /// The value the article gives it, verbatim from the text.
    pub value: Value,
    /// Where the article limits the property in time beyond the value itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub applies_from: Option<String>,
}

/// One container in an article's [`Placement`]: its number and its opschrift.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacementContainer {
    /// Number of this container as the law gives it (e.g. "3.3").
    pub number: String,
    /// Opschrift of this container (e.g. "Advisering").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading: Option<String>,
}

/// Where an article sits in the document: the containers that enclose it
/// (schema v0.7.0).
///
/// The opschrift is condensed legal classification written by the legislator and
/// decides questions the article text alone cannot answer. Absent for an article
/// that no container encloses, which is normal in a short law.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Placement {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boek: Option<PlacementContainer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deel: Option<PlacementContainer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoofdstuk: Option<PlacementContainer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub titeldeel: Option<PlacementContainer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub afdeling: Option<PlacementContainer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paragraaf: Option<PlacementContainer>,
}

/// Structured reference to another law/article for runtime resolution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArticleReference {
    /// Reference ID used in markdown links (e.g. "ref1").
    pub id: String,
    /// BWB identifier of the referenced law.
    pub bwb_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artikel: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub onderdeel: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoofdstuk: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paragraaf: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub afdeling: Option<String>,
}

/// A legal construct that cannot be expressed with the engine's current operation set (RFC-012)
///
/// Superseded by [`Marking`] in schema v0.7.0. It stays on the model because the
/// model is one struct for every version in
/// `regelrecht_engine::config::SUPPORTED_SCHEMAS`, and every law in the corpus
/// is still on v0.5.x; dropping the field would silently discard what those
/// laws declare and disable the RFC-012 taint modes that run off it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UntranslatableEntry {
    /// The legal construct that cannot be translated
    pub construct: String,
    /// Why this construct is untranslatable
    pub reason: String,
    /// Suggested engine operation or approach to resolve this
    #[serde(default)]
    pub suggestion: Option<String>,
    /// Relevant excerpt from the article's legal text
    #[serde(default)]
    pub legal_text_excerpt: Option<String>,
    /// Whether a human has reviewed and acknowledged this gap
    #[serde(default)]
    pub accepted: bool,
}

/// Machine-readable section of an article
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct MachineReadable {
    /// Named endpoint for this article, making it callable from other regulations
    #[serde(default)]
    pub endpoint: Option<String>,
    #[serde(default)]
    pub definitions: Option<HashMap<String, Definition>>,
    #[serde(default)]
    pub execution: Option<Execution>,
    /// Before schema v0.10.0: the provisions this article depends on and
    /// the facts it declares. Schema v0.10.0 drops it: a fact is an act of
    /// a declared kind (RFC-062), which [`Self::fact_entries`] derives from
    /// the acts and kinds. Read the facts of every version through that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires: Option<Vec<ArticleFact>>,
    /// A key no released version has: a draft of schema v0.10.0 wrote facts
    /// under it, before a fact became an act (RFC-062). The model reads it
    /// only so that the loader can refuse it, as the section takes unknown
    /// keys without a word and the facts would otherwise vanish.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facts: Option<serde_yaml_ng::Value>,
    /// A key no released version has: a draft of schema v0.10.0 listed
    /// the variants of a kind under it, before they moved to `variants` of
    /// the kind under `act_kinds` (RFC-062). The model reads it only so that
    /// the loader can refuse it, as the section takes unknown keys without a
    /// word and the variants would otherwise vanish.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub act_variants: Option<serde_yaml_ng::Value>,
    #[serde(default)]
    pub competent_authority: Option<CompetentAuthority>,
    /// Open terms that can or must be filled by implementing regulations
    #[serde(default)]
    pub open_terms: Option<Vec<OpenTerm>>,
    /// Declares which open terms from higher-level laws this article fills
    #[serde(default)]
    pub implements: Option<Vec<ImplementsDeclaration>>,
    /// Hook declarations: this article fires when matching lifecycle events occur (RFC-007)
    #[serde(default)]
    pub hooks: Option<Vec<HookDeclaration>>,
    /// Override declarations: this article replaces another article's output (RFC-007)
    #[serde(default)]
    pub overrides: Option<Vec<OverrideDeclaration>>,
    /// Legal constructs that cannot be expressed with the current operation set (RFC-012).
    /// Superseded by [`MachineReadable::markings`] in schema v0.7.0.
    #[serde(default)]
    pub untranslatables: Option<Vec<UntranslatableEntry>>,
    /// Constructs that the format itself cannot express (schema v0.7.0)
    #[serde(default)]
    pub markings: Option<Vec<Marking>>,
    /// Document properties this article establishes (schema v0.7.0)
    #[serde(default)]
    pub declares: Option<Vec<Declaration>>,
    /// In a reduction: the state it keeps while it plays a chronicle
    /// forward, and what each record does with it (schema v0.8.14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projection: Option<Projection>,
    /// The kinds of act this article's text defines, with the fields every
    /// record of a kind carries and its variants (schema v0.10.0, RFC-062),
    /// such as `BESLUIT` in Awb 1:3 or `BEKENDMAKING` in 3:41. An entry
    /// whose `kind` is a full name of another rulework's kind declares no
    /// kind: it adds variants to that kind ([`ActKind::extends`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub act_kinds: Option<Vec<ActKind>>,
    /// The acts this article's text places after other acts (schema
    /// v0.10.0, RFC-062), such as the announcement after a besluit in Awb
    /// 3:41: the edges of the procedures the acts are in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub procedure_transitions: Option<Vec<ProcedureTransition>>,
    /// The facts schema v0.10.0 writes as acts, derived once from
    /// `act_kinds` and `execution.acts` ([`Self::fact_entries`]).
    #[serde(skip)]
    pub acts_as_facts: ActsAsFacts,
}

/// The facts of an article on schema v0.10.0, derived from its kinds and
/// items on first use. Two sections are equal whatever either has derived.
#[derive(Debug, Clone, Default)]
pub struct ActsAsFacts(std::sync::OnceLock<Vec<ArticleFact>>);

impl PartialEq for ActsAsFacts {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl MachineReadable {
    /// The kinds of act this article declares under `act_kinds`: the
    /// entries with a short name, not those that add variants to a kind of
    /// another rulework (RFC-062).
    pub fn declared_kinds(&self) -> impl Iterator<Item = &ActKind> {
        self.act_kinds
            .iter()
            .flatten()
            .filter(|k| k.declared().is_some())
    }

    /// The variants this article declares, as (kind as written, variant):
    /// the `variants` of each entry under `act_kinds`, of its own kind or
    /// of the kind of another rulework it names in full (RFC-062).
    pub fn declared_variants(&self) -> impl Iterator<Item = (&str, &str)> {
        self.act_kinds
            .iter()
            .flatten()
            .flat_map(|k| k.variants().map(move |v| (k.name(), v)))
    }

    /// The facts this article declares: the entries of `requires` before
    /// schema v0.10.0, and from v0.10.0 the acts that are recorded rather
    /// than decided ([`Self::facts_from_acts`]). `facts`, which no version
    /// has, the loader refuses.
    pub fn fact_entries(&self) -> &[ArticleFact] {
        if let Some(written) = self.requires.as_deref() {
            return written;
        }
        if self.act_kinds.is_none() && !self.execution.as_ref().is_some_and(|e| e.acts_form) {
            return &[];
        }
        self.acts_as_facts.0.get_or_init(|| self.facts_from_acts())
    }

    /// The acts of schema v0.10.0 that are recorded rather than computed
    /// (RFC-062). Each is named by its short kind, so its address is
    /// `<law>#<article>#<KIND>`:
    ///
    /// - every item that lists no `outputs`, such as the copy of a judgment
    ///   under Awb 8:79 or a medical examination: it computes nothing, so
    ///   the act records what is given, the fields of its kind and its
    ///   `parameters`. Who performs it is its `competent_authority`, or
    ///   that of its kind where this article declares it;
    /// - every kind the article declares that no item of it has: an act
    ///   recorded by its kind alone, such as a hearing (Awb 7:2), who
    ///   performs it the kind's `competent_authority`.
    ///
    /// An item that lists `outputs` computes them, also when it names who
    /// performs it or is a duty (`required_when`). A submission and an item
    /// that stands on its own list no `outputs` either; only the
    /// transitions tell them from an item that fills a node, so the engine
    /// keeps them off the path of a fact where it records one
    /// ([`ArticleRoles::records_fact`]).
    fn facts_from_acts(&self) -> Vec<ArticleFact> {
        let items: &[ProducedItem] = match self.execution.as_ref().and_then(|e| e.produces.as_ref())
        {
            Some(ProducesList::Many(items)) => items,
            _ => &[],
        };
        let declared = |kind: &str| {
            self.act_kinds
                .iter()
                .flatten()
                .find(|k| k.declared() == Some(short_kind(kind)))
        };
        let mut facts: Vec<ArticleFact> = items
            .iter()
            .filter(|i| i.outputs.is_none())
            .map(|i| ArticleFact {
                fact: Some(short_kind(&i.item_type).to_string()),
                kind: Some(i.item_type.clone()),
                parameters: i.parameters.clone(),
                competent_authority: i
                    .competent_authority
                    .clone()
                    .or_else(|| declared(&i.item_type).and_then(|k| k.competent_authority.clone())),
                effects: i.effects.clone(),
                when: i.required_when.clone(),
                from_act: true,
                ..ArticleFact::default()
            })
            .collect();
        // A kind an item of the article has, fact or computed, is not
        // recorded by its kind alone: the item says how it is performed.
        for kind in self.declared_kinds() {
            let name = kind.name();
            if items.iter().any(|i| short_kind(&i.item_type) == name) {
                continue;
            }
            facts.push(ArticleFact {
                fact: Some(name.to_string()),
                kind: Some(name.to_string()),
                competent_authority: kind.competent_authority.clone(),
                from_act: true,
                by_kind_alone: true,
                ..ArticleFact::default()
            });
        }
        facts
    }
}

/// The short name of the kind of act `kind`: `AFGIFTE` for
/// `besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw#AFGIFTE`
/// and for `AFGIFTE` itself (RFC-062).
pub fn short_kind(kind: &str) -> &str {
    kind.rsplit_once('#').map_or(kind, |(_, short)| short)
}

/// One act that can follow another (schema v0.10.0, RFC-062), grounded in
/// the article that holds it. A possibility, not a duty: it orders two acts
/// only when both happen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProcedureTransition {
    /// The act, or acts, it follows.
    pub from: ActPatterns,
    /// The act, or acts, that can follow.
    pub to: ActPatterns,
}

/// One act or a list of them, as a transition names them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ActPatterns {
    One(ActPattern),
    Many(Vec<ActPattern>),
}

impl ActPatterns {
    /// The acts named.
    pub fn iter(&self) -> impl Iterator<Item = &ActPattern> {
        match self {
            Self::One(one) => std::slice::from_ref(one).iter(),
            Self::Many(many) => many.iter(),
        }
    }
}

/// The address of an act (schema v0.10.0, RFC-062, `actPattern`), as a
/// hook (`applies_to`) and a transition (`from`, `to`) name it: its kind,
/// and narrowings. `article`, `legal_character` and `variant` narrow the act
/// itself; `refers_to` narrows the record it is about and `leads_to` an item
/// it leads to through the transitions.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActPattern {
    /// The kind of act, short for one of the writing regelwerk, else full.
    pub kind: String,
    /// Only the act performed under this article: the article of its item,
    /// or for an act without one the article that declares its kind. Short
    /// for an article of the writing regelwerk, else `<regulation>#<article>`.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "optional_article_address"
    )]
    pub article: Option<String>,
    /// Only an act whose own record has this characteristic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_character: Option<String>,
    /// Only an act whose own record is of this variant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    /// Only an act about a record that matches: the decision an
    /// announcement makes known, the record a fact refers to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refers_to: Option<Box<ActRelation>>,
    /// Only an act that leads through the transitions to an item that
    /// matches, such as the decision an application asks for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leads_to: Option<Box<ActRelation>>,
}

/// The other act an address narrows to (`refers_to`, `leads_to`): its kind
/// and the narrowings of that act itself. It has no relation of its own, so
/// an address names no chain (#2322).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActRelation {
    /// The kind of the other act.
    pub kind: String,
    /// Only a record under this article, as in [`ActPattern::article`].
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "optional_article_address"
    )]
    pub article: Option<String>,
    /// Only a record with this characteristic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_character: Option<String>,
    /// Only a record of this variant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
}

impl ActPattern {
    /// The kind of act.
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// The article the act is performed under, if narrowed to one, as
    /// written: short or full ([`full_article`]).
    pub fn article(&self) -> Option<&str> {
        self.article.as_deref()
    }

    /// The characteristic of the act's own record, if narrowed.
    pub fn legal_character(&self) -> Option<&str> {
        self.legal_character.as_deref()
    }

    /// The variant of the act's own record, if narrowed.
    pub fn variant(&self) -> Option<&str> {
        self.variant.as_deref()
    }

    /// The relations it narrows on, by key: `refers_to` and `leads_to`.
    pub fn relations(&self) -> impl Iterator<Item = (&'static str, &ActRelation)> {
        relations(self.refers_to.as_deref(), self.leads_to.as_deref())
    }

    /// The acts the address names: the act itself, then the one under
    /// `refers_to` and the one under `leads_to`, each with its own
    /// narrowings.
    pub fn named_acts(&self) -> impl Iterator<Item = NamedAct<'_>> {
        std::iter::once(NamedAct {
            kind: &self.kind,
            article: self.article.as_deref(),
            legal_character: self.legal_character.as_deref(),
            variant: self.variant.as_deref(),
        })
        .chain(self.relations().map(|(_, r)| r.named()))
    }
}

impl ActRelation {
    /// The act it names, with its narrowings.
    pub fn named(&self) -> NamedAct<'_> {
        NamedAct {
            kind: &self.kind,
            article: self.article.as_deref(),
            legal_character: self.legal_character.as_deref(),
            variant: self.variant.as_deref(),
        }
    }
}

/// One act an address names (an [`ActPattern`] or a hook's `applies_to`):
/// the act itself or the one a relation names, with the narrowings on that
/// act alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NamedAct<'a> {
    pub kind: &'a str,
    pub article: Option<&'a str>,
    pub legal_character: Option<&'a str>,
    pub variant: Option<&'a str>,
}

/// The relations of an address that are present, by key.
fn relations<'a>(
    refers_to: Option<&'a ActRelation>,
    leads_to: Option<&'a ActRelation>,
) -> impl Iterator<Item = (&'static str, &'a ActRelation)> {
    [("refers_to", refers_to), ("leads_to", leads_to)]
        .into_iter()
        .filter_map(|(key, relation)| relation.map(|r| (key, r)))
}

impl HookFilter {
    /// The relations the filter narrows on, by key (schema v0.10.0).
    pub fn relations(&self) -> impl Iterator<Item = (&'static str, &ActRelation)> {
        relations(self.refers_to.as_ref(), self.leads_to.as_ref())
    }

    /// The acts the filter names when it names its act (schema v0.10.0):
    /// as [`ActPattern::named_acts`]. Empty for a filter written before.
    pub fn named_acts(&self) -> impl Iterator<Item = NamedAct<'_>> {
        self.kind
            .as_deref()
            .map(|kind| NamedAct {
                kind,
                article: self.article.as_deref(),
                legal_character: self.legal_character.as_deref(),
                variant: self.variant.as_deref(),
            })
            .into_iter()
            .chain(
                self.relations()
                    .filter(|_| self.kind.is_some())
                    .map(|(_, r)| r.named()),
            )
    }
}

/// An entry under `act_kinds` (schema v0.10.0, RFC-062): either it declares
/// a kind of its own (`kind`, a short name, with its variants, fields and
/// who performs it), or it adds variants to a kind declared elsewhere
/// (`extends`, short for a kind of the same regelwerk, else full). The
/// loader refuses an entry with both or neither.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActKind {
    /// The short name of the kind this entry declares, such as `BESLUIT`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// The kind this entry adds `variants` to, such as `BESLUIT` in Awb
    /// 10:25 or `algemene_wet_bestuursrecht#BESLUIT` in another regelwerk.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extends: Option<String>,
    /// The variants of the kind this entry declares, such as `AFWIJZING`
    /// in Awb 1:3: short names, owned by this rulework.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variants: Option<Vec<String>>,
    /// Who performs an act of this kind: one named authority or a list,
    /// such as the GGD for a medical examination. An item may name another
    /// body for the act under its article. Naming it makes every act of the
    /// kind under this article a fact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub competent_authority: Option<CompetentAuthority>,
    /// The fields every record of this kind carries; each is required.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fields: Option<Vec<ActField>>,
}

/// A field every record of a kind of act carries (schema v0.10.0, RFC-062).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActField {
    /// Name of the field.
    pub name: String,
    /// Value type of the field.
    #[serde(rename = "type")]
    pub field_type: ParameterType,
    /// Whether the field holds the date of the act: the day a record of
    /// this kind is made (schema v0.10.0, RFC-062), such as
    /// `bekendmaking_datum` for BEKENDMAKING.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub act_date: bool,
}

/// The variant of an act (schema v0.10.0, RFC-062): a name, such as
/// `TOEKENNING`, or `$<output>`, a string output of the article that holds
/// the name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Variant(pub String);

impl Variant {
    /// The name, when the variant does not follow from an output.
    pub fn name(&self) -> Option<&str> {
        (!self.0.starts_with('$')).then_some(self.0.as_str())
    }

    /// The output the variant follows from, if it does.
    pub fn output(&self) -> Option<&str> {
        self.0.strip_prefix('$')
    }

    /// The variant for `value`, the value of [`Self::output`]: the value
    /// itself, or the name where the variant does not follow from an output.
    pub fn of_value(&self, value: &str) -> String {
        match self.name() {
            Some(name) => name.to_string(),
            None => value.to_string(),
        }
    }
}

impl ActKind {
    /// Whether this entry adds variants to a kind (`extends`) rather than
    /// declaring a kind of its own.
    pub fn extends(&self) -> bool {
        self.extends.is_some()
    }

    /// The short name of the kind this entry declares, if it declares one.
    /// A full name in `kind` declares nothing; the loader refuses it.
    pub fn declared(&self) -> Option<&str> {
        self.kind
            .as_deref()
            .filter(|k| !self.extends() && !k.contains('#'))
    }

    /// The kind as this entry names it: the one it declares, or the one it
    /// extends as written.
    pub fn name(&self) -> &str {
        self.extends
            .as_deref()
            .or(self.kind.as_deref())
            .unwrap_or_default()
    }

    /// The variants this entry declares, short names.
    pub fn variants(&self) -> impl Iterator<Item = &str> {
        self.variants.iter().flatten().map(String::as_str)
    }
}

/// A reduction that plays a cell's chronicle forward (schema v0.8.14): the
/// properties of its state, and per article a record rests on, the step
/// that changes them. Its `execution` answers from the last state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Projection {
    /// The parameter of the reduction that names whose records are played,
    /// such as an applicant. A record holds its key under the same name, as
    /// a field or an output. Without it, every record is played.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// Instead of `key` (schema v0.8.17): play one aggregate per record that
    /// rests on this article, `<regulation>#<article>` with `#<KIND>` where
    /// the article gives more than one kind: that record, its root, and the
    /// records that refer to it. Another reduction reads the last state of
    /// each aggregate through `source.projections`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per: Option<RecordAddress>,
    pub state: Vec<StateProperty>,
    pub steps: Vec<ProjectionStep>,
}

/// One property of a projection's state. Before the first record it holds
/// the start value of its type ([`StateProperty::start`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateProperty {
    pub name: String,
    #[serde(rename = "type")]
    pub property_type: ParameterType,
    /// Since schema v0.8.20: whether the property may hold null, as
    /// `nullable` on a parameter, input or output (RFC-036). A nullable
    /// boolean, number or amount starts as null. A string or a date may hold
    /// null whatever this says, as before; an array never does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nullable: Option<bool>,
    /// Unit and precision of the property, as on a field (schema v0.9.0,
    /// RFC-055).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub type_spec: Option<TypeSpec>,
    /// Only and always with type `array` (schema v0.8.20): the columns of
    /// each row, so the property holds a table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub columns: Option<Vec<Column>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

impl StateProperty {
    /// Whether the property may hold null: when it says so (`nullable`,
    /// schema v0.8.20), and always for a string or a date, whose start value
    /// is null.
    pub fn is_nullable(&self) -> bool {
        self.nullable == Some(true)
            || matches!(
                self.property_type,
                ParameterType::String | ParameterType::Date
            )
    }

    /// The value before the first record: an empty list for an array, null
    /// for a nullable property ([`Self::is_nullable`]), and otherwise false
    /// for a boolean and 0 for a number or an amount.
    pub fn start(&self) -> Value {
        match self.property_type {
            ParameterType::Array => Value::Array(Vec::new()),
            _ if self.is_nullable() => Value::Null,
            ParameterType::Boolean => Value::Bool(false),
            ParameterType::Number | ParameterType::Amount => Value::Int(0),
            _ => Value::Null,
        }
    }
}

/// What a record under one article does with the state: like an article,
/// it takes inputs from the outputs of a law (`source.regulation`), with
/// parameters from the record and the state, and its actions give the
/// properties of the state their values. What the record does is in that
/// law; the step only couples each property to an output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectionStep {
    /// The records the step is about ([`RecordAddress`]).
    pub record: RecordAddress,
    /// The outputs of a law the step takes, each as an article input with
    /// `source: {regulation, output, parameters}`. A parameter is
    /// `$record.<field>` or `$state.<property>`. A step without inputs, whose
    /// actions read only the record and the state, omits the key; skipping
    /// the empty list keeps a round trip equal to the source.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub input: Vec<Input>,
    /// What the step gives each property of the state, as the actions of
    /// an article: `output` names the property, `value` is an input of the
    /// step (`$<input>`), a field of the record (`$record.<field>`) or a
    /// property of the state before it (`$state.<property>`). A property no
    /// action names keeps its value.
    pub actions: Vec<Action>,
}

/// What a step reads: one of its inputs (`$<name>`), a field or output of
/// the record (`$record.<name>`), or a property of the state before it
/// (`$state.<name>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepSource {
    Input(String),
    Record(String),
    State(String),
}

impl StepSource {
    /// Read `$<name>`, `$record.<name>` or `$state.<name>`; anything else is
    /// no source.
    pub fn parse(s: &str) -> Option<Self> {
        let name_ok = |n: &str| {
            !n.is_empty()
                && n.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        };
        let path = s.strip_prefix('$')?;
        match path.split_once('.') {
            Some(("record", name)) if name_ok(name) => Some(Self::Record(name.to_string())),
            Some(("state", name)) if name_ok(name) => Some(Self::State(name.to_string())),
            None if name_ok(path) && path != "record" && path != "state" => {
                Some(Self::Input(path.to_string()))
            }
            _ => None,
        }
    }
}

impl std::fmt::Display for StepSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Input(name) => write!(f, "${name}"),
            Self::Record(name) => write!(f, "$record.{name}"),
            Self::State(name) => write!(f, "$state.{name}"),
        }
    }
}

/// Whether the third segment of a record address (`per`, `steps[].record`)
/// names a fact the article requires, in lower case, such as `ingeleverd` in
/// `wet#4#ingeleverd` (schema v0.8.18), rather than a kind in capitals.
pub fn names_fact(segment: &str) -> bool {
    segment.starts_with(|c: char| c.is_ascii_lowercase())
        && segment
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

impl ProjectionStep {
    /// The article the step is about and the kind or the fact it names, if
    /// any: `wet#1` and `BESCHIKKING` for `wet#1#BESCHIKKING`, `wet#4` and
    /// `ingeleverd` for `wet#4#ingeleverd` ([`names_fact`]).
    pub fn basis_and_kind(&self) -> (&str, Option<&str>) {
        self.record.basis_and_kind()
    }
}

impl Projection {
    /// The article and the kind or the fact of the roots of a projection
    /// with `per`.
    pub fn per_basis_and_kind(&self) -> Option<(&str, Option<&str>)> {
        self.per.as_ref().map(RecordAddress::basis_and_kind)
    }
}

/// The records a step (`steps[].record`) or a projection (`per`) is about.
///
/// Up to schema v0.9 a string, `<regulation>#<article>` with an optional
/// third segment: `#<KIND>` where the article gives more than one kind of
/// record, or the name of a fact in lower case (v0.8.18). From v0.10.0 the
/// address of an act (RFC-062), in full names: its kind with the article it
/// is performed under (`article`), or for an act without an item of its own,
/// such as an announcement, the record it refers to (`refers_to`, with that
/// record's kind and article). Such an act carries the article of that
/// record as its own basis. The loader holds each form to its versions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum RecordAddress {
    /// The string form, up to schema v0.9.
    Legacy(String),
    /// The address of an act, from schema v0.10.0.
    Act(ActPattern),
}

impl RecordAddress {
    /// The article the records rest on (their `basis`) and the kind or the
    /// fact they are of, if named: for an act its short kind, under its own
    /// article or under the article of the record it refers to.
    pub fn basis_and_kind(&self) -> (&str, Option<&str>) {
        match self {
            Self::Legacy(record) => split_kind(record),
            Self::Act(act) => {
                let basis = act
                    .article
                    .as_deref()
                    .or_else(|| act.refers_to.as_ref()?.article.as_deref())
                    .unwrap_or_default();
                (basis, Some(short_kind(&act.kind)))
            }
        }
    }

    /// Whether this is the address form of schema v0.10.0.
    pub fn is_act(&self) -> bool {
        matches!(self, Self::Act(_))
    }
}

impl std::fmt::Display for RecordAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Legacy(record) => f.write_str(record),
            Self::Act(act) => match (&act.article, &act.refers_to) {
                (Some(article), _) => write!(f, "{} under {article}", act.kind),
                (None, Some(to)) => write!(
                    f,
                    "{} of the {} under {}",
                    act.kind,
                    to.kind,
                    to.article.as_deref().unwrap_or_default()
                ),
                (None, None) => f.write_str(&act.kind),
            },
        }
    }
}

impl<'de> Deserialize<'de> for RecordAddress {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct AddressVisitor;
        impl<'de> serde::de::Visitor<'de> for AddressVisitor {
            type Value = RecordAddress;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str(
                    "<regulation>#<article>[#<KIND>|#<fact>], or the address of an act with \
                     `kind` and `article` or `refers_to`",
                )
            }

            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
                legacy_record(v)
                    .map(RecordAddress::Legacy)
                    .map_err(E::custom)
            }

            fn visit_map<A>(self, map: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::MapAccess<'de>,
            {
                let act =
                    ActPattern::deserialize(serde::de::value::MapAccessDeserializer::new(map))?;
                record_act_problem(&act).map_or(Ok(RecordAddress::Act(act)), |why| {
                    Err(serde::de::Error::custom(why))
                })
            }
        }
        deserializer.deserialize_any(AddressVisitor)
    }
}

/// What is wrong with `act` as the address of the records of a step or a
/// projection, if anything. A reduction is a regelwerk of its own, so every
/// name in it is full. It names the article its records rest on once: under
/// `article` for an act with an item, or under `refers_to.article` for an
/// act that carries the article of the record it refers to. It does not
/// narrow further.
fn record_act_problem(act: &ActPattern) -> Option<String> {
    let full_kind = |kind: &str| {
        kind.split_once('#').is_some_and(|(law, short)| {
            is_article_reference(&format!("{law}#x"))
                && short.starts_with(|c: char| c.is_ascii_uppercase())
                && short
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        })
    };
    let full_article =
        |article: &Option<String>| article.as_deref().is_some_and(is_article_reference);
    if !full_kind(&act.kind) {
        return Some(format!(
            "the kind '{}' of a record address is not a full name <regulation>#<KIND>",
            act.kind
        ));
    }
    if act.legal_character.is_some() || act.variant.is_some() || act.leads_to.is_some() {
        return Some(
            "a record address names a kind and an article, or the record it refers to; it takes \
             no legal_character, variant or leads_to"
                .to_string(),
        );
    }
    match (&act.article, &act.refers_to) {
        (Some(_), Some(_)) | (None, None) => Some(
            "a record address names the article of its act (`article`) or the record it refers \
             to (`refers_to`), one of the two"
                .to_string(),
        ),
        (Some(_), None) if !full_article(&act.article) => Some(format!(
            "the article of a record address is <regulation>#<article>, not '{}'",
            act.article.as_deref().unwrap_or_default()
        )),
        (None, Some(to))
            if !full_kind(&to.kind)
                || !full_article(&to.article)
                || to.legal_character.is_some()
                || to.variant.is_some() =>
        {
            Some(
                "the `refers_to` of a record address names the full kind and the article \
                 (<regulation>#<article>) of that record, and nothing else"
                    .to_string(),
            )
        }
        _ => None,
    }
}

/// Split `<regulation>#<article>[#<KIND>|#<fact>]` into the article and the
/// third segment.
fn split_kind(record: &str) -> (&str, Option<&str>) {
    match record.split('#').count() {
        3 => record
            .rsplit_once('#')
            .map_or((record, None), |(basis, kind)| (basis, Some(kind))),
        _ => (record, None),
    }
}

/// Check `<regulation>#<article>`, optionally followed by `#<KIND>`, a kind
/// in capitals, or by `#<fact>`, the name of a fact in lower case (schema
/// v0.8.18; the loader refuses it in a file on an earlier version).
fn legacy_record(s: &str) -> Result<String, String> {
    let (basis, kind) = split_kind(s);
    let kind_ok = kind.is_none_or(|k| {
        names_fact(k) || (!k.is_empty() && k.chars().all(|c| c.is_ascii_uppercase() || c == '_'))
    });
    if is_article_reference(basis) && kind_ok {
        Ok(s.to_string())
    } else {
        Err(format!(
            "'{s}' is not <regulation>#<article>, optionally with #<KIND> or #<fact>, without a \
             paragraph"
        ))
    }
}

/// Represents a single article in a law
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Article {
    pub number: String,
    pub text: String,
    /// URL to the official source (also supports 'ref' for backward compatibility)
    #[serde(default, alias = "ref")]
    pub url: Option<String>,
    /// The containers that enclose this article, each with its number and
    /// opschrift (schema v0.7.0)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<Placement>,
    #[serde(default)]
    pub machine_readable: Option<MachineReadable>,
    /// Structured references to other laws/articles for runtime resolution
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub references: Option<Vec<ArticleReference>>,
}

impl Article {
    /// Extract execution specification from machine_readable section
    pub fn get_execution_spec(&self) -> Option<&Execution> {
        self.machine_readable.as_ref()?.execution.as_ref()
    }

    /// Get definitions from this article.
    ///
    /// Returns a reference to avoid unnecessary allocations.
    pub fn get_definitions(&self) -> Option<&HashMap<String, Definition>> {
        self.machine_readable
            .as_ref()
            .and_then(|mr| mr.definitions.as_ref())
    }

    /// The facts this article declares ([`MachineReadable::fact_entries`]):
    /// the entries of `requires` before schema v0.10.0, its fact acts from it.
    pub fn get_facts(&self) -> &[ArticleFact] {
        self.machine_readable
            .as_ref()
            .map(MachineReadable::fact_entries)
            .unwrap_or_default()
    }

    /// Get all output names from this article - these are the public endpoints
    pub fn get_output_names(&self) -> Vec<&str> {
        self.machine_readable
            .as_ref()
            .and_then(|mr| mr.execution.as_ref())
            .and_then(|exec| exec.output.as_ref())
            .map(|outputs| outputs.iter().map(|o| o.name.as_str()).collect())
            .unwrap_or_default()
    }

    /// The fact named `fact` this article requires to exist (schema v0.8.7,
    /// RFC-051), as [`Self::get_facts`] gives it.
    pub fn required_fact(&self, fact: &str) -> Option<&ArticleFact> {
        self.get_facts()
            .iter()
            .find(|r| r.fact.as_deref() == Some(fact))
    }

    /// Check if this article produces a specific output (allocation-free).
    ///
    /// More efficient than `get_output_names().contains(&name)` as it
    /// doesn't allocate a Vec.
    pub fn has_output(&self, output_name: &str) -> bool {
        self.machine_readable
            .as_ref()
            .and_then(|mr| mr.execution.as_ref())
            .and_then(|exec| exec.output.as_ref())
            .is_some_and(|outputs| outputs.iter().any(|o| o.name == output_name))
    }

    /// Check if this article is publicly callable (has outputs)
    pub fn is_public(&self) -> bool {
        self.machine_readable
            .as_ref()
            .and_then(|mr| mr.execution.as_ref())
            .and_then(|exec| exec.output.as_ref())
            .is_some_and(|outputs| !outputs.is_empty())
    }

    /// Get inputs from this article's execution spec.
    pub fn get_inputs(&self) -> &[Input] {
        self.get_execution_spec()
            .and_then(|exec| exec.input.as_deref())
            .unwrap_or(&[])
    }

    /// Get parameters from this article's execution spec.
    pub fn get_parameters(&self) -> &[Parameter] {
        self.get_execution_spec()
            .and_then(|exec| exec.parameters.as_deref())
            .unwrap_or(&[])
    }

    /// Get outputs from this article's execution spec.
    pub fn get_outputs(&self) -> &[Output] {
        self.get_execution_spec()
            .and_then(|exec| exec.output.as_deref())
            .unwrap_or(&[])
    }

    /// The declaration of the output named `name`, if this article declares it.
    pub fn find_output(&self, name: &str) -> Option<&Output> {
        self.get_outputs().iter().find(|o| o.name == name)
    }

    /// The declaration of the parameter named `name`, if this article declares it.
    pub fn find_parameter(&self, name: &str) -> Option<&Parameter> {
        self.get_parameters().iter().find(|p| p.name == name)
    }

    /// Get open terms declared by this article.
    pub fn get_open_terms(&self) -> Option<&Vec<OpenTerm>> {
        self.machine_readable
            .as_ref()
            .and_then(|mr| mr.open_terms.as_ref())
    }

    /// Get implements declarations from this article.
    pub fn get_implements(&self) -> Option<&Vec<ImplementsDeclaration>> {
        self.machine_readable
            .as_ref()
            .and_then(|mr| mr.implements.as_ref())
    }

    /// Get hook declarations from this article.
    pub fn get_hooks(&self) -> Option<&Vec<HookDeclaration>> {
        self.machine_readable
            .as_ref()
            .and_then(|mr| mr.hooks.as_ref())
    }

    /// Get override declarations from this article.
    pub fn get_overrides(&self) -> Option<&Vec<OverrideDeclaration>> {
        self.machine_readable
            .as_ref()
            .and_then(|mr| mr.overrides.as_ref())
    }

    /// Get the markings declared by this article (schema v0.7.0).
    ///
    /// The engine reads these beside `untranslatables`: a marking drives the
    /// four RFC-012 modes exactly as an untranslatable entry does.
    pub fn get_markings(&self) -> Option<&Vec<Marking>> {
        self.machine_readable
            .as_ref()
            .and_then(|mr| mr.markings.as_ref())
    }

    /// Get the document properties this article declares (schema v0.7.0).
    pub fn get_declares(&self) -> Option<&Vec<Declaration>> {
        self.machine_readable
            .as_ref()
            .and_then(|mr| mr.declares.as_ref())
    }

    /// Everything this article produces, in the order written: one item for
    /// the object form of `produces`, none when it declares nothing.
    pub fn get_produced(&self) -> Vec<Produced<'_>> {
        self.get_execution_spec()
            .and_then(|exec| exec.produces.as_ref())
            .map(ProducesList::items)
            .unwrap_or_default()
    }

    /// Whether `produces` is written as a list (schema v0.8.1), so its
    /// outputs and parameters are divided over the items.
    pub fn produces_list(&self) -> bool {
        matches!(
            self.get_execution_spec().and_then(|e| e.produces.as_ref()),
            Some(ProducesList::Many(_))
        )
    }

    /// The names of the parameters that belong to `item`: in the list form
    /// those it lists under `parameters` (none when it lists none); for the
    /// object form every parameter of the article.
    pub fn parameters_of<'a>(&'a self, item: Produced<'a>) -> Vec<&'a str> {
        match item {
            Produced::Item(i) => i.parameters.iter().flatten().map(String::as_str).collect(),
            Produced::Object(_) => self
                .get_parameters()
                .iter()
                .map(|p| p.name.as_str())
                .collect(),
        }
    }
}

/// Aanhef of a law: the text that precedes article 1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Preamble {
    /// Preamble text in markdown, as published
    pub text: String,
    /// URL to the preamble in the official publication
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The schema allows the aanhef its own machine-readable section
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine_readable: Option<MachineReadable>,
}

/// Represents an article-based law document
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArticleBasedLaw {
    /// JSON Schema URL
    #[serde(rename = "$schema", default)]
    pub schema: Option<String>,
    /// Law identifier (slug for referencing).
    ///
    /// The schema does not list `$id` as required, so a schema-valid document
    /// may omit it and the model must still load it (completeness). An empty
    /// id means "unnamed law": it can be executed directly but nothing can
    /// reference it.
    #[serde(rename = "$id", default)]
    pub id: String,
    /// Unique UUID
    #[serde(default)]
    pub uuid: Option<String>,
    /// Regulatory layer type
    pub regulatory_layer: RegulatoryLayer,
    /// Publication date
    pub publication_date: String,
    /// Date from which law is valid
    #[serde(default)]
    pub valid_from: Option<String>,
    /// Last date on which the law is in force (inclusive). Set only when the law is
    /// terminated (it vervalt or wordt ingetrokken — a horizonbepaling or repeal by
    /// another instrument); absent means valid indefinitely until superseded by a
    /// newer version. Not about whether a successor exists. See RFC-019.
    #[serde(default)]
    pub valid_to: Option<String>,
    /// Law name (can be a reference like "#wet_naam")
    #[serde(default)]
    pub name: Option<String>,
    /// Competent authority
    #[serde(default)]
    pub competent_authority: Option<CompetentAuthority>,
    /// BWB identifier for national laws
    #[serde(default)]
    pub bwb_id: Option<String>,
    /// URL to official source
    #[serde(default)]
    pub url: Option<String>,
    /// Additional identifiers
    #[serde(default)]
    pub identifiers: Option<HashMap<String, String>>,
    /// Municipality code for gemeentelijke verordeningen
    #[serde(default)]
    pub gemeente_code: Option<String>,
    /// CBS province code for provinciale verordeningen
    #[serde(default)]
    pub provincie_code: Option<String>,
    /// Water board code for waterschapsverordeningen
    #[serde(default)]
    pub waterschap_code: Option<String>,
    /// CELEX number, required by the schema for `EU_VERORDENING`/`EU_RICHTLIJN`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub celex_nummer: Option<String>,
    /// European Legislation Identifier
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eli: Option<String>,
    /// Tractatenblad identifier, required by the schema for `VERDRAG`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tractatenblad_id: Option<String>,
    /// UN Treaty Series number
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unts_nummer: Option<String>,
    /// Staatscourant identifier
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stcrt_id: Option<String>,
    /// Issuing organisation
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organisation: Option<String>,
    /// Official title for local regulations
    #[serde(default)]
    pub officiele_titel: Option<String>,
    /// Year for versioned regulations (e.g., tariffs)
    #[serde(default)]
    pub jaar: Option<i32>,
    /// Legal basis references
    #[serde(default)]
    pub legal_basis: Option<Vec<LegalBasis>>,
    /// AWB-defined procedure lifecycles (RFC-008), up to schema v0.9.0. From
    /// v0.10.0 the transitions in the articles take their place
    /// (`procedure_transitions`, RFC-062); a stage list of an older version
    /// is still read, as a chain of acts.
    #[serde(default)]
    pub procedure: Option<Vec<ProcedureDefinition>>,
    /// Aanhef preceding article 1. Carries the "Gelet op"-chain, and the schema
    /// allows it a `machine_readable` section of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preamble: Option<Preamble>,
    /// Articles in the law
    #[serde(default)]
    pub articles: Vec<Article>,
    /// SHA-256 hash of the source YAML, for provenance (RFC-013).
    ///
    /// This is the one runtime-populated field on the document model: it is left
    /// empty by plain deserialization and filled in by the engine's loader
    /// (`regelrecht_engine::article::LawLoad`) at parse time. It lives on the
    /// document (rather than an engine-side wrapper) so the hash travels with the
    /// law value through every consumer, and is `#[serde(skip)]` so it never
    /// round-trips into the YAML.
    #[serde(skip)]
    pub content_hash: Option<String>,
}

impl ArticleBasedLaw {
    /// The authorities the regulation names as its holder in its root
    /// `competent_authority`, such as the body whose policy it is. Empty
    /// when it names none, or names a reference instead.
    pub fn holder(&self) -> &[NamedAuthority] {
        self.competent_authority
            .as_ref()
            .and_then(CompetentAuthority::named)
            .unwrap_or_default()
    }

    /// The stage lists this regelwerk defines, below schema v0.10.0
    /// (RFC-008).
    pub fn templates(&self) -> impl Iterator<Item = &ProcedureDefinition> {
        self.procedure.iter().flatten()
    }

    /// The transitions the articles of this regelwerk ground (schema
    /// v0.10.0, RFC-062), with the number of the article of each.
    pub fn transitions(&self) -> impl Iterator<Item = (&str, &ProcedureTransition)> {
        self.articles.iter().flat_map(|a| {
            a.machine_readable
                .as_ref()
                .and_then(|mr| mr.procedure_transitions.as_ref())
                .into_iter()
                .flatten()
                .map(move |t| (a.number.as_str(), t))
        })
    }

    /// Whether this version declares the kind of act `short` under
    /// `act_kinds` (RFC-062).
    pub fn declares_kind(&self, short: &str) -> bool {
        self.articles
            .iter()
            .filter_map(|a| a.machine_readable.as_ref())
            .flat_map(MachineReadable::declared_kinds)
            .any(|k| k.declared() == Some(short))
    }

    /// Whether this version declares `variant` of the kind of act `kind`,
    /// or of any kind where `kind` is `None`, under `act_kinds[].variants`
    /// (RFC-062). Kinds are compared by their full names
    /// ([`Self::kind_owner`]): a variant this regelwerk declares under its
    /// own BESLUIT is no variant of the BESLUIT of the Awb.
    pub fn declares_variant(&self, kind: Option<&str>, variant: &str) -> bool {
        let kind = kind.map(|k| (self.kind_owner(k), short_kind(k)));
        self.articles
            .iter()
            .filter_map(|a| a.machine_readable.as_ref())
            .flat_map(MachineReadable::declared_variants)
            .any(|(k, v)| {
                v == variant && kind.is_none_or(|kind| (self.kind_owner(k), short_kind(k)) == kind)
            })
    }

    /// The regelwerk that owns the kind of act `kind` as this regelwerk
    /// names it: the law of a full name; for a short name this regelwerk
    /// when it declares the kind, else the one regelwerk whose kind of that
    /// short name it extends under `act_kinds`; failing both, or when it
    /// extends two such kinds, this regelwerk. The loader holds a short
    /// name on schema v0.10.0 to a kind the regelwerk declares, so the
    /// fallback serves only a short name from elsewhere, such as the kind
    /// in a record's address; the engine's own `kind_owner` also reports
    /// the ambiguity.
    pub fn kind_owner<'a>(&'a self, kind: &'a str) -> &'a str {
        if let Some((owner, _)) = kind.rsplit_once('#') {
            return owner;
        }
        if self.declares_kind(kind) {
            return &self.id;
        }
        let extended: std::collections::BTreeSet<&str> = self
            .articles
            .iter()
            .filter_map(|a| a.machine_readable.as_ref())
            .flat_map(|mr| mr.act_kinds.iter().flatten())
            .filter_map(|k| {
                k.extends
                    .as_deref()?
                    .rsplit_once('#')
                    .filter(|(_, short)| *short == kind)
                    .map(|(owner, _)| owner)
            })
            .collect();
        match extended.into_iter().collect::<Vec<_>>().as_slice() {
            [owner] => owner,
            _ => &self.id,
        }
    }

    /// Whether this regelwerk declares schema v0.10.0 or later, from which
    /// the place of an item follows from the transitions and a hook names
    /// its act (RFC-062). Below it the engine translates the old forms
    /// where it reads them.
    pub fn derives_roles(&self) -> bool {
        self.schema_version()
            .and_then(crate::parse_schema_version)
            .is_some_and(|declared| declared >= (0, 10, 0))
    }

    /// Extract schema version (e.g., "v0.5.0") from the `$schema` URL.
    ///
    /// Looks for a `/vN.N.N` pattern (semver with v prefix) in the URL,
    /// skipping false matches like `/vendor/` or `/riva/`.
    pub fn schema_version(&self) -> Option<&str> {
        let url = self.schema.as_deref()?;
        let mut search_from = 0;
        loop {
            let pos = url[search_from..].find("/v")?;
            let abs_pos = search_from + pos;
            let version_start = abs_pos + 1;
            let rest = &url[version_start..];
            let end = rest.find('/').unwrap_or(rest.len());
            let candidate = &rest[..end];
            if candidate.starts_with('v') && Self::is_semver(&candidate[1..]) {
                return Some(candidate);
            }
            search_from = abs_pos + 2;
            if search_from >= url.len() {
                return None;
            }
        }
    }

    /// Check if a string looks like a semver version (N.N.N).
    fn is_semver(s: &str) -> bool {
        let mut parts = s.split('.');
        let valid = |p: &str| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit());
        matches!((parts.next(), parts.next(), parts.next(), parts.next()),
            (Some(a), Some(b), Some(c), None) if valid(a) && valid(b) && valid(c))
    }

    /// Find article that produces the given output.
    ///
    /// Uses allocation-free search via `Article::has_output()`.
    pub fn find_article_by_output(&self, output_name: &str) -> Option<&Article> {
        self.articles
            .iter()
            .find(|article| article.has_output(output_name))
    }

    /// Find article by article number
    pub fn find_article_by_number(&self, number: &str) -> Option<&Article> {
        self.articles
            .iter()
            .find(|article| article.number == number)
    }

    /// Get mapping of output names to articles
    pub fn get_all_outputs(&self) -> HashMap<String, &Article> {
        let mut outputs = HashMap::new();
        for article in &self.articles {
            for output_name in article.get_output_names() {
                outputs.insert(output_name.to_string(), article);
            }
        }
        outputs
    }

    /// Get all publicly callable articles
    pub fn get_public_articles(&self) -> Vec<&Article> {
        self.articles.iter().filter(|art| art.is_public()).collect()
    }
}
