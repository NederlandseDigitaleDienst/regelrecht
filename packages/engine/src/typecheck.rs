//! Static type check of a law: nullability (RFC-036) and general typing
//! (RFC-037).
//!
//! A law declares the type of every parameter, input and output, and since
//! schema v0.5.8 also whether the field may be absent (`nullable`). The
//! declarations are claims the law makes about the world it reads and the
//! outcome it produces, and most of them can be held against the law's own
//! actions before it ever runs: a field that is never absent cannot usefully
//! be tested for absence, a value that may be absent cannot be added up
//! without first asking whether it is there, and an `IF` that says nothing
//! for the unmatched case cannot feed an output that promised an answer.
//! Finding these in the editor and in `just validate` is cheaper than finding
//! them as an `AbsentOperand` on one citizen's case.
//!
//! The checker only reports what it can know from the declarations. Objects
//! are untyped, so a property path `$x.y` has unknown type; a `FOREACH`
//! binding has unknown type and unknown nullability; a `MIN`/`MAX` over a
//! collection may be empty and so may be absent, which the checker cannot
//! see. "Unknown" means: make no claim. A finding on a correct law is a bug in
//! the rule.
//!
//! The rules, each pinned by a test:
//!
//! - **N1** `EQUALS`/`NOT_EQUALS`/`IS_NULL`/`NOT_NULL` against a literal
//!   `null`: the other side must be a field that may be absent.
//! - **N2** A literal `null` is written only as the value of a nullable
//!   output (directly, or through the branches of an `IF`), or as an element
//!   of a container literal (an item of `LIST`, the body of a `FOREACH`
//!   without `combine`, a column of a `RECORD` since schema v0.8.22): an
//!   array or a row holding an absence is a value. The elements of an array
//!   are untyped, and a column of a row may hold null whatever its declared
//!   type (`arrayColumn`).
//! - **N3** An `IF` without `default` yields `null` when no case matches, so
//!   it is allowed only as the value of a nullable output.
//! - **N4** A value that may be absent enters arithmetic, ordering, logic, an
//!   `IF` condition or a date operation, or is assigned to an output that is
//!   never absent, only on a path where the law has established it is
//!   present. `EQUALS` and `IN` are not in that list: they are structural on
//!   an absence (RFC-036), so an absent subject is a defined `false` there,
//!   not an error. Nor is a `FOREACH` collection: a `null` collection
//!   iterates nothing (RFC-036). A path establishes presence through an
//!   absence test in a condition, through a boolean output that is such a
//!   test (`heeft_partner = NOT(EQUALS $partner null)`, referenced as
//!   `$heeft_partner`), and through a `FOREACH` filter for its body; a present
//!   field implies a present record.
//! - **N5** An input that takes another output must be nullable when that
//!   output is, and when the call that fetches it is skipped for a required
//!   parameter that may be null and that the target does not declare
//!   nullable. For a call to an article (RFC-045 §6), whose required
//!   parameters are known only at run time, any reference under
//!   `parameters` that may be null, and any `parameters_from`, counts so.
//!   An article that implements a required open term without a
//!   default may not declare its output for the term nullable, also where
//!   the law leaves the term to an authority per case
//!   (`decided_per_case_by`): the implementation's value is the term's.
//! - **T6** The operands of an operation match a row of the signature table
//!   (RFC-055, [`crate::signatures`]), the same table the engine holds the
//!   values against at run time. A string the rulework writes out in the form
//!   `YYYY-MM-DD` is a date where a row asks one, and one that is no day there
//!   is reported; a field declared `string` stays a string. T6 replaces
//!   RFC-037's rules T1 to T3. An operand whose type is not known fits every
//!   row, so the rule fires only on operands no row admits whatever the
//!   unknown ones turn out to be.
//!   A row that names its operands is held to what it names as well: `IN`
//!   gives its array as `value` or as `values`, one of the two, and a count
//!   of `DATE_ADD` or a part of `DATE` written out is a whole number.
//! - **T4** A value assigned to an output has the output's type: a literal
//!   and a `RECORD` (schema v0.8.22), which is an object, since RFC-037, and
//!   since RFC-055 every value whose type the checker knows, where an
//!   `amount` is no value for a `number` output. An input that reads another
//!   article's output has that output's type. A `RECORD` the
//!   article builds for an output with `columns` (the body of a `FOREACH`
//!   without `combine` or with `DISTINCT`, an item of a `LIST`, a branch of an
//!   `IF` among those) names exactly those columns, and a value whose type the
//!   checker knows (a literal, a declared name, a comparison) has the type
//!   of its column. A `date` and a `string` are two types (RFC-055): a string
//!   literal in a `date` field is a day written as `YYYY-MM-DD`.
//! - **T5** A call to an article (`source.article`, RFC-045 §6) without
//!   `output` yields a decision value, so the input is of type `decision`.
//!   What it merges (`parameters_from`) is an object, and a `$`-reference
//!   that names the article is a string, or a decision value that is
//!   called anew (RFC-045 §6). A fixed target the checker can
//!   consult takes a decision, and an `output` is one of that decision; a
//!   target of this law also exists. A target taken from a value is known
//!   only at run time: the checker then knows the input is a decision value
//!   and claims nothing about its fields (`$x.outputs.y`), as for rows.
//!
//! - **U1** The numbers of an operation are measured in what a row of
//!   RFC-055's tables takes (`amount`, one unit, or nothing), and a value
//!   fits the measure of the output it is assigned to: an output whose value
//!   has a unit declares that unit. The tables are in [`crate::signatures`];
//!   the submodule `measures` holds the rule. A unit nothing reads is
//!   refused where it is declared: `euro`, and any unit on a field that is
//!   no number. U1 replaces the unit pass of RFC-023, which ran with every
//!   action.
//! - **U2** A ratio above 10 written in the rulework is probably a
//!   percentage. A warning: it never refuses the rulework.
//! - **P1** An output that declares a `precision` has an expression that
//!   can keep it: no division, and no product with a number of more
//!   decimals, without `ROUND`, `CEIL` or `FLOOR` after it. The engine
//!   holds such a value against the precision when it runs; the checker
//!   says so at load where the expression shows it, also through an output
//!   computed earlier or read from another article, and is silent about
//!   what a caller or a data source fills. The submodule `precision` holds
//!   the rule.
//! - **P2** An output that ends in a division with no rounding after it. A
//!   warning: the legal text usually prescribes a rounding.
//!
//! Every finding refuses the rulework, except those under U2 and P2: these
//! are warnings, which ask the author to look and never refuse. The engine
//! holds the same at run time for what a value shows only then, such as a
//! number with more decimals than its field declares ([`crate::declared`]).

use crate::article::{
    Action, ActionOperation, ActionValue, Article, ArticleBasedLaw, CombineOp, Source,
    foreach_binding,
};
use crate::diagnostic::{Place, Severity};
use crate::signatures::{self, Gives, Kind, Measure, Signature, Unit};
use crate::types::{Operation, ParameterType, Value};
use measures::{Measured, Target};
pub(crate) use measures::{UnitOn, unread_unit};
use precision::Shown;
use regelrecht_law_model::{Column, Date, Definition};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

mod measures;
mod precision;

/// The rule a finding violates. The N rules are RFC-036's nullability rules,
/// the T rules RFC-037's general typing rules; T6 is RFC-055's, and replaces
/// RFC-037's T1 to T3. The U rules are RFC-055's rules for what a number is
/// measured in, and the P rules its rules for the decimals of a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rule {
    N1,
    N2,
    N3,
    N4,
    N5,
    T4,
    T5,
    T6,
    U1,
    U2,
    P1,
    P2,
}

impl Rule {
    /// The rule's short code, as written in the RFCs.
    pub fn code(self) -> &'static str {
        match self {
            Rule::N1 => "N1",
            Rule::N2 => "N2",
            Rule::N3 => "N3",
            Rule::N4 => "N4",
            Rule::N5 => "N5",
            Rule::T4 => "T4",
            Rule::T5 => "T5",
            Rule::T6 => "T6",
            Rule::U1 => "U1",
            Rule::U2 => "U2",
            Rule::P1 => "P1",
            Rule::P2 => "P2",
        }
    }
}

impl fmt::Display for Rule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

/// One violation, naming the law, the article, the place in the article and
/// the rule, with a message that says what to change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub law_id: String,
    pub article: String,
    /// Prints as `output 'x'`, `action 3`, `input 'x'` or `definition 'X'`.
    pub location: Place,
    pub rule: Rule,
    /// Whether the finding refuses the law or only warns.
    pub severity: Severity,
    pub message: String,
}

impl Finding {
    /// Whether the finding stops the law from loading.
    pub fn refuses(&self) -> bool {
        self.severity == Severity::Error
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} article {} {}: [{}] {}",
            self.law_id, self.article, self.location, self.rule, self.message
        )
    }
}

/// Check one law. The findings that refuse it ([`Finding::refuses`]) and the
/// ones that only warn come out together. `lookup` finds the laws the
/// checker may consult for N5 (the other laws of a directory being validated,
/// or the laws already loaded); a referenced law it cannot find is skipped
/// silently.
pub fn check_law<'l>(
    law: &'l ArticleBasedLaw,
    lookup: &dyn Fn(&str) -> Option<&'l ArticleBasedLaw>,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    for article in &law.articles {
        let mut checker = ArticleChecker::new(law, article, lookup, &mut findings);
        checker.check_article();
    }
    findings
}

/// Check one law without any other law available: N5 is then limited to the
/// law's own articles.
pub fn check_law_alone(law: &ArticleBasedLaw) -> Vec<Finding> {
    check_law(law, &|_| None)
}

/// The types a field can declare, with `number` and `amount` kept apart so a
/// message can name what the law wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ty {
    String,
    Number,
    Amount,
    Boolean,
    Date,
    Array,
    Object,
    /// A decision value `{basis, fields, findings, outputs}` (RFC-045 §6): an object
    /// whose fields the checker does not type, like any object.
    Decision,
}

impl Ty {
    fn of(declared: ParameterType) -> Ty {
        match declared {
            ParameterType::String => Ty::String,
            ParameterType::Number => Ty::Number,
            ParameterType::Boolean => Ty::Boolean,
            ParameterType::Amount => Ty::Amount,
            ParameterType::Date => Ty::Date,
            ParameterType::Array => Ty::Array,
            ParameterType::Object => Ty::Object,
            ParameterType::Decision => Ty::Decision,
        }
    }

    /// The type of a literal, or `None` for `null` and for a variable
    /// reference (a string starting with `$`).
    fn of_literal(value: &Value) -> Option<Ty> {
        match value {
            Value::Null | Value::Unknown(_) | Value::Untranslatable { .. } => None,
            Value::Bool(_) => Some(Ty::Boolean),
            Value::Int(_) | Value::Decimal(_) => Some(Ty::Number),
            Value::String(s) if is_reference(s) => None,
            Value::String(_) => Some(Ty::String),
            Value::Date(_) => Some(Ty::Date),
            Value::Array(_) => Some(Ty::Array),
            Value::Object(_) => Some(Ty::Object),
        }
    }

    fn is_numeric(self) -> bool {
        matches!(self, Ty::Number | Ty::Amount)
    }

    /// Whether a value of type `other` may be assigned to a field of this
    /// type: `number` and `amount` are both numbers, and a `decision` is an
    /// object at run time. That is having one [`Kind`].
    fn compatible(self, other: Ty) -> bool {
        self.kind() == other.kind()
    }

    /// What the type is in the signature table (RFC-055), where an `amount`
    /// is a number and a `decision` an object.
    fn kind(self) -> Kind {
        match self {
            Ty::String => Kind::String,
            Ty::Number | Ty::Amount => Kind::Number,
            Ty::Boolean => Kind::Boolean,
            Ty::Date => Kind::Date,
            Ty::Array => Kind::Array,
            Ty::Object | Ty::Decision => Kind::Object,
        }
    }

    /// The type a row of the signature table gives.
    fn of_kind(kind: Kind) -> Ty {
        match kind {
            Kind::String => Ty::String,
            Kind::Number => Ty::Number,
            Kind::Boolean => Ty::Boolean,
            Kind::Date => Ty::Date,
            Kind::Array => Ty::Array,
            Kind::Object => Ty::Object,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Ty::String => "string",
            Ty::Number => "number",
            Ty::Amount => "amount",
            Ty::Boolean => "boolean",
            Ty::Date => "date",
            Ty::Array => "array",
            Ty::Object => "object",
            Ty::Decision => "decision",
        }
    }
}

/// A string the rulework writes out: a string literal, or a definition that
/// holds one. Only such a string becomes a date where one is required
/// (RFC-055, conversion 1); a field declared `string` stays a string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Written {
    /// A day that exists, in the form `YYYY-MM-DD`.
    Day,
    /// Any other text, `2025-02-30` included.
    Text,
}

impl Written {
    /// What a literal writes out, or `None` when it is no string, or a
    /// variable reference.
    fn of(value: &Value) -> Option<Written> {
        match value {
            Value::String(text) if is_reference(text) => None,
            Value::String(text) if Date::is_date(text) => Some(Written::Day),
            Value::String(_) => Some(Written::Text),
            _ => None,
        }
    }
}

/// How a value fits the type a field declares (T4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fit {
    Yes,
    No,
    /// A string in a `date` field or a date in a `string` field, which were
    /// one type until RFC-055.
    DateAsText,
}

impl Fit {
    /// Whether a value of type `actual` fits a field declared `declared`.
    /// A string the rulework writes out as a day is a date in a `date` field.
    fn of(declared: Ty, actual: Ty, written: Option<Written>) -> Fit {
        match (declared, actual) {
            _ if declared.compatible(actual) => Fit::Yes,
            (Ty::Date, Ty::String) if written == Some(Written::Day) => Fit::Yes,
            (Ty::Date, Ty::String) | (Ty::String, Ty::Date) => Fit::DateAsText,
            _ => Fit::No,
        }
    }
}

/// What the declarations say about one name in the article.
#[derive(Debug, Clone, Copy)]
struct Symbol {
    ty: Option<Ty>,
    nullable: bool,
    /// Set for a definition that holds a string.
    written: Option<Written>,
    /// What a number is measured in.
    measured: Measured,
    /// Set for a definition that holds a list whose elements have one type.
    elements: Option<Elements>,
}

/// What the elements of a list a definition holds have in common: one type,
/// and for strings whether each is a day written out. An absence among them
/// says nothing about the others (RFC-036).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Elements {
    ty: Ty,
    written: Option<Written>,
}

impl Elements {
    /// The type the elements of `list` share, or `None` for a list without
    /// a typed element and for one whose elements differ
    /// ([`mixed_elements`] names those).
    fn of(list: &[Value]) -> Option<Elements> {
        let mut typed = list.iter().filter_map(|item| {
            let ty = Ty::of_literal(item)?;
            Some((ty, Written::of(item)))
        });
        let (ty, mut written) = typed.next()?;
        for (other, other_written) in typed {
            if other.kind() != ty.kind() {
                return None;
            }
            // One string that is no day makes the list one of text.
            if other_written != written {
                written = Some(Written::Text);
            }
        }
        Some(Elements { ty, written })
    }
}

/// The two types a list holds side by side, in the order they are written,
/// or `None` when its elements have one type. An absence has no type.
fn mixed_elements(list: &[Value]) -> Option<(Ty, Ty)> {
    let mut types = list.iter().filter_map(Ty::of_literal);
    let first = types.next()?;
    types
        .find(|other| other.kind() != first.kind())
        .map(|other| (first, other))
}

/// An operand as the signature table sees it.
#[derive(Debug, Clone)]
struct Operand {
    /// Its type, or `None` when the checker does not know it.
    ty: Option<Ty>,
    /// How a message names it.
    describe: String,
}

impl Operand {
    /// The operand with the type the checker knows for it, where no row
    /// asks a date.
    fn of(info: &Info) -> Operand {
        Operand {
            ty: info.ty,
            describe: info.describe.clone(),
        }
    }

    /// What the signature table holds against its rows.
    fn kind(&self) -> Option<Kind> {
        self.ty.map(Ty::kind)
    }
}

/// Whether an expression can be `null` on the current path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Nullness {
    /// Established present: a non-nullable field, a literal, an operation
    /// result that is never absent, or a nullable field inside its guard.
    Present,
    /// Established absent: inside the `then` of its own `EQUALS … null`.
    Absent,
    /// Declared nullable and not yet tested on this path.
    MayBeAbsent,
    /// The checker cannot know (a `FOREACH` binding, a property of a present
    /// record, a `MIN`/`MAX` that may run over nothing).
    Unknown,
}

/// What one `FOREACH` binds in its `filter` and `body`.
struct Binding {
    /// The element: its `as`, or `item` when it has none.
    name: String,
    /// Whether an object element's fields are also bound under their own
    /// names, which is the case only without `as` (RFC-049). Any bare name
    /// may then be a field of the data, so the checker claims nothing.
    fields: bool,
}

impl ArticleChecker<'_, '_> {
    /// Whether `name` is, or may be, bound by the innermost enclosing
    /// `FOREACH` or named by an outer one.
    fn is_bound(&self, name: &str) -> bool {
        self.bound.last().is_some_and(|b| b.fields) || self.bound.iter().any(|b| b.name == name)
    }
}

/// What the checker knows about one expression.
#[derive(Debug, Clone)]
struct Info {
    ty: Option<Ty>,
    nullness: Nullness,
    /// How to name the expression in a message: `'huur'` for a variable,
    /// `the IF` for an operation, `the literal` for a literal.
    describe: String,
    /// Set when the expression is a string the rulework writes out. The
    /// result of an operation never is: it is not converted (RFC-055).
    written: Option<Written>,
    /// What a number is measured in (RFC-055, rule U1).
    measured: Measured,
}

impl Info {
    fn present(ty: Option<Ty>, describe: &str) -> Info {
        Info {
            ty,
            nullness: Nullness::Present,
            describe: describe.to_string(),
            written: None,
            measured: Measured::default(),
        }
    }

    /// The number an operation gives, measured in `measured`. Where the
    /// measure is known it says whether the number is an amount.
    fn measured_in(self, measured: Measured) -> Info {
        let ty = match (self.ty, measured.measure) {
            (Some(Ty::Number | Ty::Amount), Some(Measure::Amount)) => Some(Ty::Amount),
            (Some(Ty::Number | Ty::Amount), Some(_)) => Some(Ty::Number),
            (ty, _) => ty,
        };
        Info {
            ty,
            measured,
            ..self
        }
    }

    /// A literal other than `null` and a reference.
    fn literal(value: &Value) -> Info {
        let describe = match value {
            Value::String(text) => format!("the literal '{text}'"),
            _ => "the literal".to_string(),
        };
        Info {
            written: Written::of(value),
            measured: Measured::literal(value),
            ..Info::present(Ty::of_literal(value), &describe)
        }
    }
}

/// The facts a path has established about variables, keyed by the reference
/// without its `$` (`huur`, `partner.geboortedatum`).
#[derive(Debug, Clone, Default)]
struct Facts {
    present: BTreeSet<String>,
    absent: BTreeSet<String>,
}

impl Facts {
    fn with(&self, other: &Facts) -> Facts {
        let mut merged = self.clone();
        merged.extend(other);
        merged
    }

    fn extend(&mut self, other: &Facts) {
        self.present.extend(other.present.iter().cloned());
        self.absent.extend(other.absent.iter().cloned());
    }

    fn is_empty(&self) -> bool {
        self.present.is_empty() && self.absent.is_empty()
    }

    /// A field that is present sits on a record that is present: `x.y`
    /// present marks `x` present too (RFC-036: a field of no record is no
    /// record). The converse does not hold, so `mark_absent` marks only the
    /// path itself.
    fn mark_present(&mut self, path: &str) {
        for (index, character) in path.char_indices() {
            if character == '.' {
                self.present.insert(path[..index].to_string());
            }
        }
        self.present.insert(path.to_string());
    }

    fn mark_absent(&mut self, path: &str) {
        self.absent.insert(path.to_string());
    }
}

/// What a boolean output tells about other variables, learned from the
/// action that computes it: `heeft_x = NOT(EQUALS $x null)` establishes `x`
/// present where `$heeft_x` holds and absent where it fails. This is the
/// corpus idiom for an absence test (`heeft_partner`), and a condition that
/// references such an output inherits its facts.
#[derive(Debug, Clone, Default)]
struct Derived {
    when_true: Facts,
    when_false: Facts,
}

/// Where an expression sits, for the rules that depend on it.
#[derive(Debug, Clone, Copy)]
struct Slot {
    /// The expression is (a branch of) the value of a nullable output, so a
    /// literal `null` and an `IF` without `default` are allowed (N2, N3).
    absence_allowed: bool,
    /// The expression is (a branch of) the value of an output that is never
    /// absent: a reference that may be absent on this path is an N4 there,
    /// since the assignment would break the output's promise at run time.
    assigned: bool,
    /// The declared output the expression is (a branch of) the value of: the
    /// value has its type and fits its measure (T4, U1).
    target: Option<Target>,
}

const ABSENCE_ALLOWED: Slot = Slot {
    absence_allowed: true,
    assigned: false,
    target: None,
};
const OPERAND: Slot = Slot {
    absence_allowed: false,
    assigned: false,
    target: None,
};
const STRICT_OUTPUT: Slot = Slot {
    absence_allowed: false,
    assigned: true,
    target: None,
};

fn is_reference(s: &str) -> bool {
    s.starts_with('$')
}

/// The path of a reference without its `$`, and its root name.
fn reference_path(s: &str) -> (&str, &str) {
    let path = &s[1..];
    let root = path.split('.').next().unwrap_or(path);
    (path, root)
}

/// The literal `null`, as an operand.
fn is_null_literal(value: &ActionValue) -> bool {
    matches!(value, ActionValue::Literal(Value::Null))
}

/// The literal `true`, as a `when:`.
fn is_true_literal(value: &ActionValue) -> bool {
    matches!(value, ActionValue::Literal(Value::Bool(true)))
}

/// The reference path an operand names, if it is a variable reference.
fn reference_of(value: &ActionValue) -> Option<&str> {
    match value {
        ActionValue::Literal(Value::String(s)) if is_reference(s) => Some(&s[1..]),
        _ => None,
    }
}

/// The checker for one article. `'l` is the lifetime of the laws (the one
/// being checked and the ones `lookup` may return), `'f` that of the call.
struct ArticleChecker<'l, 'f> {
    law: &'l ArticleBasedLaw,
    article: &'l Article,
    lookup: &'f dyn Fn(&str) -> Option<&'l ArticleBasedLaw>,
    symbols: BTreeMap<String, Symbol>,
    /// What each enclosing `FOREACH` binds; those names shadow the
    /// declarations and the checker claims nothing about them.
    bound: Vec<Binding>,
    /// Outputs computed by an earlier action of this article that are an
    /// absence test in disguise, with what they establish.
    derived: BTreeMap<String, Derived>,
    /// Outputs an earlier action of this article assigned; a second
    /// assignment makes the derived facts ambiguous and drops them.
    assigned: BTreeSet<String>,
    /// The output the current action assigns, if it declares one.
    output: Option<String>,
    /// What the expression of each output computed so far shows about its
    /// decimals (rule P1), for an action that reads the output.
    shown: BTreeMap<String, Shown>,
    /// Whether an input that reads an output of another article takes what
    /// that output's expression shows. Off in the checker that looks an
    /// output up for another one, so the lookup goes one article deep.
    follows_sources: bool,
    location: Place,
    findings: &'f mut Vec<Finding>,
}

impl<'l, 'f> ArticleChecker<'l, 'f> {
    fn new(
        law: &'l ArticleBasedLaw,
        article: &'l Article,
        lookup: &'f dyn Fn(&str) -> Option<&'l ArticleBasedLaw>,
        findings: &'f mut Vec<Finding>,
    ) -> Self {
        Self {
            law,
            article,
            lookup,
            symbols: environment(article),
            bound: Vec::new(),
            derived: BTreeMap::new(),
            assigned: BTreeSet::new(),
            output: None,
            shown: BTreeMap::new(),
            follows_sources: true,
            location: Place::Article,
            findings,
        }
    }

    /// Record a finding that refuses the law.
    fn report(&mut self, rule: Rule, message: String) {
        self.record(Severity::Error, rule, message);
    }

    /// Record a finding, unless the same finding is already there: one
    /// operand used twice in one operation is one mistake.
    fn record(&mut self, severity: Severity, rule: Rule, message: String) {
        let finding = Finding {
            law_id: self.law.id.clone(),
            article: self.article.number.clone(),
            location: self.location.clone(),
            rule,
            severity,
            message,
        };
        if !self.findings.contains(&finding) {
            self.findings.push(finding);
        }
    }

    /// The law a reference to `law_id` means: this law for its own id, else
    /// what `lookup` knows.
    fn law_named(&self, law_id: &str) -> Option<&'l ArticleBasedLaw> {
        if law_id == self.law.id {
            Some(self.law)
        } else {
            (self.lookup)(law_id)
        }
    }

    fn check_article(&mut self) {
        self.read_source_decimals();
        self.check_definitions();
        self.check_declared_units();
        self.check_source_measures();
        self.check_input_sources();
        self.check_implements();
        self.check_implemented_units();
        self.check_open_term_defaults();
        let Some(actions) = self
            .article
            .get_execution_spec()
            .and_then(|e| e.actions.as_ref())
        else {
            return;
        };
        // The order the engine runs the actions in, so a fact an output
        // establishes (an absence test) reaches every action that reads it,
        // wherever the file declares it. Outputs that read each other are a
        // cycle the engine reports when it runs; here they keep file order.
        let order = crate::demand::execution_order(actions, None)
            .unwrap_or_else(|_| (0..actions.len()).collect());
        for index in order {
            let action = &actions[index];
            self.location = Place::of_action(index, action.output.as_deref());
            self.output = action.output.clone();
            self.check_action(action);
        }
    }

    /// N5 for delegation (RFC-036): an article that implements a required
    /// open term without a default promises the delegating law a value. The
    /// engine takes the implementation's output as the term's value, and the
    /// delegating law reads the term as never absent, so the output may not
    /// be declared nullable. That holds for a term the law leaves to an
    /// authority per case (`decided_per_case_by`) too: where a regulation
    /// fills it, no finding takes the place of a null (RFC-048 §2). A term
    /// with a default is filled by the default when the implementation is
    /// silent, and an optional term without one is nullable itself; neither
    /// needs this.
    fn check_implements(&mut self) {
        let Some(implements) = self.article.get_implements() else {
            return;
        };
        for declaration in implements {
            let Some(output) = self.article.find_output(&declaration.open_term) else {
                continue;
            };
            if !output.is_nullable() {
                continue;
            }
            let Some(term) = self
                .law_named(&declaration.law)
                .and_then(|law| law.find_article_by_number(&declaration.article))
                .and_then(|article| article.get_open_terms())
                .and_then(|terms| terms.iter().find(|t| t.id == declaration.open_term))
            else {
                continue;
            };
            if term.required && !term.has_default() {
                self.location = Place::Output {
                    name: output.name.clone(),
                };
                self.report(
                    Rule::N5,
                    format!(
                        "'{}' implements the required term '{}' of {} article {}, which has no \
                         default, and may be null; produce a value for every case or give the \
                         term a default",
                        output.name, term.id, declaration.law, declaration.article
                    ),
                );
            }
        }
    }

    /// U1 for delegation (RFC-055): an output that implements an open term
    /// has the unit the term declares, when both declare one. A term declares
    /// a unit in `type_spec` since schema v0.9.0; without one, units are not
    /// compared. Only
    /// the units are compared here: that the output has the term's type is
    /// held when the term is filled ([`crate::declared::hold`]).
    fn check_implemented_units(&mut self) {
        let Some(implements) = self.article.get_implements() else {
            return;
        };
        for declaration in implements {
            let Some(output) = self.article.find_output(&declaration.open_term) else {
                continue;
            };
            let Some(term) = self
                .law_named(&declaration.law)
                .and_then(|law| law.find_article_by_number(&declaration.article))
                .and_then(|article| article.get_open_terms())
                .and_then(|terms| terms.iter().find(|t| t.id == declaration.open_term))
            else {
                continue;
            };
            let ours = Measured::declared(output.output_type, output.type_spec.as_ref()).measure;
            let theirs = Measured::open_term(term.term_type, term.type_spec.as_ref()).measure;
            if let (Some(Measure::Unit(ours)), Some(Measure::Unit(theirs))) = (ours, theirs)
                && ours != theirs
            {
                self.location = Place::Output {
                    name: output.name.clone(),
                };
                self.report(
                    Rule::U1,
                    format!(
                        "'{}' is in {} and implements the term '{}' of {} article {}, which is \
                         in {}",
                        output.name,
                        ours.name(),
                        term.id,
                        declaration.law,
                        declaration.article,
                        theirs.name()
                    ),
                );
            }
        }
    }

    /// The `default` of an open term that declares `type_spec` (schema
    /// v0.9.0), held as the value of an output is: it has the term's type
    /// (T4), its unit when the term declares one (U1), and no more decimals
    /// than its `precision` (P1). The default of a term without `type_spec`
    /// is held when it runs only, as it was before v0.9.0.
    ///
    /// A default runs apart from the article, with its parameters and its
    /// open terms and nothing else, so it is checked against those alone.
    ///
    /// Only the default's action that writes the term itself is checked, and
    /// its scope holds the article's parameters and open terms. A helper
    /// output another action of the default computes is therefore not in
    /// scope, so a reference to it is not seen as that output's type.
    fn check_open_term_defaults(&mut self) {
        let Some(terms) = self.article.get_open_terms() else {
            return;
        };
        let article = self.article;
        let visible = |name: &String| {
            article.get_parameters().iter().any(|p| &p.name == name)
                || terms.iter().any(|term| &term.id == name)
        };
        let scope: BTreeMap<String, Symbol> = self
            .symbols
            .iter()
            .filter(|(name, _)| visible(name))
            .map(|(name, symbol)| (name.clone(), *symbol))
            .collect();
        let whole = std::mem::replace(&mut self.symbols, scope);
        for term in terms {
            let Some(type_spec) = term.type_spec.as_ref() else {
                continue;
            };
            let actions = term.default.as_ref().and_then(|d| d.actions.as_deref());
            let slot = Slot {
                target: Some(Target::of_open_term(term.term_type, Some(type_spec))),
                ..ABSENCE_ALLOWED
            };
            for action in actions.unwrap_or_default() {
                if action.output.as_deref() != Some(term.id.as_str()) {
                    continue;
                }
                let Some(expression) = action_expression(action) else {
                    continue;
                };
                self.location = Place::Output {
                    name: term.id.clone(),
                };
                self.output = Some(term.id.clone());
                self.check_expr(&expression, &Facts::default(), slot);
            }
        }
        self.symbols = whole;
    }

    /// A definition is a constant the law writes, and a constant is never
    /// absent (N2). One that declares `type: date` holds a day (T4), and one
    /// that holds a list holds elements of one type (T6): `IN` compares a
    /// subject with each of them, and no subject has two types. An absence
    /// among the elements is an element (RFC-036).
    fn check_definitions(&mut self) {
        let Some(definitions) = self.article.get_definitions() else {
            return;
        };
        let mut names: Vec<&String> = definitions.keys().collect();
        names.sort();
        for name in names {
            if matches!(definitions[name].value(), Value::Null) {
                self.location = Place::Definition { name: name.clone() };
                self.report(
                    Rule::N2,
                    format!(
                        "definition '{name}' is null; a definition is a constant the law \
                         writes, and a constant is never absent"
                    ),
                );
            }
            if let Value::Array(list) = definitions[name].value()
                && let Some((first, other)) = mixed_elements(list)
            {
                self.location = Place::Definition { name: name.clone() };
                self.report(
                    Rule::T6,
                    format!(
                        "definition '{name}' is a list whose elements are {} and {}; the \
                         elements of a list have one type, so write them all as one",
                        first.name(),
                        other.name()
                    ),
                );
            }
            if let Definition::Structured {
                value,
                def_type: Some(ParameterType::Date),
                ..
            } = &definitions[name]
                && Written::of(value) == Some(Written::Text)
            {
                self.location = Place::Definition { name: name.clone() };
                self.report(
                    Rule::T4,
                    format!(
                        "definition '{name}' is declared date and holds text that is no day \
                         written as YYYY-MM-DD"
                    ),
                );
            }
        }
    }

    /// N5: an input that takes another article's output. T5 for an input
    /// that calls an article.
    fn check_input_sources(&mut self) {
        for input in self.article.get_inputs() {
            let Some(source) = &input.source else {
                continue;
            };
            if let Some(target) = &source.article {
                self.location = Place::Input {
                    name: input.name.clone(),
                };
                self.check_article_call(input, source, target);
                continue;
            }
            if input.is_nullable() {
                continue;
            }
            let (target_law, output_name) = match (&source.regulation, &source.output) {
                (Some(regulation), output) => {
                    let Some(law) = self.law_named(regulation) else {
                        continue;
                    };
                    (law, output.as_deref().unwrap_or(&input.name))
                }
                (None, Some(output)) => (self.law, output.as_str()),
                (None, None) => continue,
            };
            self.location = Place::Input {
                name: input.name.clone(),
            };
            let Some(target_article) = target_law.find_article_by_output(output_name) else {
                continue;
            };
            if target_article
                .find_output(output_name)
                .is_some_and(|output| output.is_nullable())
            {
                self.report(
                    Rule::N5,
                    format!(
                        "'{}' takes '{output_name}' from {}, which may be null; declare it \
                         nullable or guard in the source",
                        input.name, target_law.id
                    ),
                );
            }
            self.check_skip_on_null_parameter(source, target_article, &input.name, &target_law.id);
        }
    }

    /// T5 and N5: an input that calls the decision of an
    /// article (RFC-045 §6).
    fn check_article_call(&mut self, input: &crate::article::Input, source: &Source, target: &str) {
        let name = &input.name;
        if source.output.is_none() && input.input_type != ParameterType::Decision {
            self.report(
                Rule::T5,
                format!(
                    "'{name}' takes the decision of {target}, a decision value; declare it type \
                     decision, or name one output of the decision with `output`"
                ),
            );
        }
        let declared_root = |checker: &Self, reference: &str| -> Option<Ty> {
            let (path, root) = reference_path(reference);
            (path == root)
                .then(|| checker.symbols.get(root).and_then(|s| s.ty))
                .flatten()
        };
        for reference in source.parameters_from.iter().flatten() {
            if let Some(ty) = declared_root(self, reference)
                && ty != Ty::Object
            {
                let hint = if ty == Ty::Decision {
                    format!(" (the parameters of a decision are {reference}.fields)")
                } else {
                    String::new()
                };
                self.report(
                    Rule::T5,
                    format!(
                        "'{name}' merges {reference} into the parameters of {target}, but \
                             it is declared {}; parameters_from takes objects{hint}",
                        ty.name()
                    ),
                );
            }
        }
        if !input.is_nullable() {
            self.check_skip_on_null_article_parameters(source, name, target);
        }
        if is_reference(target) {
            // A null target is no call, and the input is null (RFC-036); a
            // path is null when its record is.
            let (_, root) = reference_path(target);
            if !input.is_nullable() && self.symbols.get(root).is_some_and(|s| s.nullable) {
                self.report(
                    Rule::N5,
                    format!(
                        "'{name}' is null when '{root}' is null, because no article is then \
                         called; declare '{name}' nullable or make '{root}' non-nullable"
                    ),
                );
            }
            match declared_root(self, target) {
                // A decision value is called anew with its own fields and
                // findings (RFC-045 §6); a required field it holds as null
                // skips the call, as `parameters_from` may.
                Some(Ty::Decision) if !input.is_nullable() => self.report(
                    Rule::N5,
                    format!(
                        "'{name}' calls the decision {target} anew, whose fields may leave a \
                         required parameter null, and the article is then not called; declare \
                         '{name}' nullable"
                    ),
                ),
                Some(Ty::String | Ty::Decision) | None => {}
                Some(ty) => self.report(
                    Rule::T5,
                    format!(
                        "'{name}' calls the article named by {target}, which is declared {}; \
                         an article is named by a string `<regulation>#<article>`, or called \
                         anew from a decision value",
                        ty.name()
                    ),
                ),
            }
            return;
        }
        let Some((regulation, number)) = target.split_once('#') else {
            return;
        };
        let Some(target_law) = self.law_named(regulation) else {
            return;
        };
        let Some(target_article) = target_law.find_article_by_number(number) else {
            // Another law may number this article in another version than
            // the one at hand; only this law's own numbering is certain.
            if regulation == self.law.id {
                self.report(
                    Rule::T5,
                    format!("'{name}' calls {target}, and this law has no article {number}"),
                );
            }
            return;
        };
        // The decision is checked in the version at hand, as N5 checks the
        // output of a `regulation` reference. Which item of the list form is
        // the decision follows from the template of its procedure, which
        // another regelwerk may define (RFC-062): the engine checks it when
        // it runs the call. The object form says it itself. Of a call to the
        // list form only the output is checked here: that the article has it.
        if target_article.produces_list() {
            if let Some(output) = &source.output {
                if target_article.find_output(output).is_none() {
                    self.report(
                        Rule::T5,
                        format!(
                            "'{name}' takes '{output}' from {target}, which has no such output"
                        ),
                    );
                    return;
                }
                self.check_nullable_call_output(input, target_article, output, name, target);
            } else if target_article
                .get_execution_spec()
                .is_some_and(|e| e.acts_form)
                && target_article
                    .get_produced()
                    .iter()
                    .all(|p| p.listed_outputs().is_none())
            {
                // From schema v0.10.0 an act computes the outputs it lists,
                // so whichever item the article concludes with computes
                // nothing, and a call to its decision would be empty
                // (RFC-062). Which item concludes follows from transitions
                // another regelwerk may hold, which this check does not
                // compose; where only some items list `outputs`, the run
                // refuses a call whose concluding item lists none.
                self.report(
                    Rule::T5,
                    format!(
                        "'{name}' calls the decision of {target}, but no act of it lists \
                         `outputs`; it computes nothing, so name the output to take"
                    ),
                );
            }
            return;
        }
        // Which item the article concludes with follows from the
        // transitions, which another regelwerk may hold; here an article of
        // one item concludes with it (RFC-062).
        let roles = regelrecht_law_model::ArticleRoles::new(target_article, false, |_| {
            regelrecht_law_model::Place {
                role: regelrecht_law_model::Role::Node,
                leads_on: false,
                leads_to_own_kind: false,
            }
        });
        let Some(decision) = roles.concluding() else {
            self.report(
                Rule::T5,
                format!("'{name}' calls the decision of {target}, which takes no decision"),
            );
            return;
        };
        if let Some(output) = &source.output {
            if !roles.outputs_of(decision).contains(&output.as_str()) {
                self.report(
                    Rule::T5,
                    format!("'{name}' takes '{output}' from {target}, which is no output of its decision"),
                );
                return;
            }
            self.check_nullable_call_output(input, target_article, output, name, target);
        }
    }

    /// N5 on a call to an article: an output of `target_article` that may be
    /// null, taken into an input that is not nullable.
    fn check_nullable_call_output(
        &mut self,
        input: &crate::article::Input,
        target_article: &Article,
        output: &str,
        name: &str,
        target: &str,
    ) {
        if !input.is_nullable()
            && target_article
                .find_output(output)
                .is_some_and(|o| o.is_nullable())
        {
            self.report(
                Rule::N5,
                format!(
                    "'{name}' takes '{output}' from {target}, which may be null; declare it \
                     nullable or guard in the source"
                ),
            );
        }
    }

    /// N5 for the skip rule (RFC-036) on a call to an article: a required
    /// parameter that is null skips the call, and the input is null. Which
    /// parameters the article requires is known only at run time (the target
    /// may be named by a value, and is the version in force on the date), so
    /// any nullable reference under `parameters` may skip it, and so may
    /// `parameters_from`, whose objects may lack or null any field.
    fn check_skip_on_null_article_parameters(&mut self, source: &Source, name: &str, target: &str) {
        for (parameter, argument) in source.parameters.iter().flatten() {
            if !is_reference(argument) {
                continue;
            }
            let (path, root) = reference_path(argument);
            if !self.symbols.get(root).is_some_and(|s| s.nullable) {
                continue;
            }
            let argument = if path == root {
                String::new()
            } else {
                format!(" (and so is '{path}')")
            };
            self.report(
                Rule::N5,
                format!(
                    "'{name}' is null when '{root}' is null{argument}, because {target} is then \
                     not called if its parameter '{parameter}' is required; declare '{name}' \
                     nullable or make '{root}' non-nullable"
                ),
            );
        }
        if source
            .parameters_from
            .as_ref()
            .is_some_and(|f| !f.is_empty())
        {
            self.report(
                Rule::N5,
                format!(
                    "'{name}' takes its parameters for {target} from parameters_from, which may \
                     leave a required parameter null, and {target} is then not called; declare \
                     '{name}' nullable"
                ),
            );
        }
    }

    /// The skip rule (RFC-036): a cross-law call whose required parameter is
    /// `null` is not made, and the input is `null`, unless the target
    /// declares that parameter nullable (it then said it can decide on
    /// nobody, and it is run). So a nullable variable passed for a required,
    /// non-nullable parameter of the target makes the input nullable,
    /// whatever the target's output says. A property path `$rec.bsn` is null
    /// when its record is (RFC-036), so the record's nullability counts for
    /// it; whether the field itself may be null on a present record is not
    /// known here.
    fn check_skip_on_null_parameter(
        &mut self,
        source: &Source,
        target_article: &Article,
        input_name: &str,
        target_id: &str,
    ) {
        let Some(parameters) = &source.parameters else {
            return;
        };
        if source.regulation.is_none() {
            return;
        }
        let mut nullable_keys: Vec<(&String, &str, &str)> = Vec::new();
        for (name, argument) in parameters {
            if !is_reference(argument) {
                continue;
            }
            let (path, root) = reference_path(argument);
            let Some(symbol) = self.symbols.get(root) else {
                continue;
            };
            let parameter = target_article.find_parameter(name);
            let required = parameter.is_none_or(|p| p.required != Some(false));
            let nullable = parameter.is_some_and(|p| p.is_nullable());
            if symbol.nullable && required && !nullable {
                nullable_keys.push((name, path, root));
            }
        }
        for (name, path, root) in nullable_keys {
            let argument = if path == root {
                String::new()
            } else {
                format!(" (and so is '{path}')")
            };
            self.report(
                Rule::N5,
                format!(
                    "'{input_name}' is null when '{root}' is null{argument}, because {target_id} \
                     is then not called (its parameter '{name}' is required and not nullable); \
                     declare '{input_name}' nullable or make '{root}' non-nullable"
                ),
            );
        }
    }

    fn check_action(&mut self, action: &Action) {
        let output = action
            .output
            .as_deref()
            .and_then(|name| self.article.find_output(name));
        // An undeclared output makes no promise about absence, so it is
        // checked as an operand: no literal null, no IF without default, but
        // no assignment rule either.
        let slot = match output {
            Some(o) if o.is_nullable() => ABSENCE_ALLOWED,
            Some(_) => STRICT_OUTPUT,
            None => OPERAND,
        };
        // The value of a declared output, and each branch of an IF that is
        // its value, has the output's type and fits its measure (T4, U1).
        let slot = Slot {
            target: output.map(|o| Target::of(o.output_type, o.type_spec.as_ref())),
            ..slot
        };
        let facts = Facts::default();

        let Some(expression) = action_expression(action) else {
            return;
        };

        let info = self.check_expr(&expression, &facts, slot);
        if let Some(name) = &action.output {
            let precision = output
                .and_then(|o| o.type_spec.as_ref())
                .and_then(|spec| spec.precision);
            self.note_shown(name, info.measured.shown.within(precision));
        }
        if let Some(columns) = output.and_then(|o| o.columns.as_deref()) {
            self.check_table_rows(&expression, columns);
        }
        // What this output tells a later action that decides on it.
        if let Some(name) = &action.output {
            let mut derived = Derived::default();
            self.facts_when_true(&expression, &mut derived.when_true);
            self.facts_when_false(&expression, &mut derived.when_false);
            let first_assignment = self.assigned.insert(name.clone());
            if first_assignment && !(derived.when_true.is_empty() && derived.when_false.is_empty())
            {
                self.derived.insert(name.clone(), derived);
            } else {
                self.derived.remove(name);
            }
        }
    }

    /// T4 and U1 for a value assigned to a declared output, directly or as a
    /// branch of the `IF` that is its value: it has the output's type and
    /// fits its measure.
    ///
    /// Every value whose type the checker knows is held: a literal, a
    /// `RECORD`, a reference and the result of an operation.
    fn check_stored(&mut self, expr: &ActionValue, info: &Info, target: Target) {
        let Some(actual) = info.ty else {
            // A reference to a name of no known type, as an output the
            // article does not declare, still shows its decimals. An
            // operation without a type has its own finding already.
            if matches!(expr, ActionValue::Literal(_)) {
                self.check_precision(expr, target, info);
            }
            return;
        };
        let declared = target.ty;
        let fit = Fit::of(declared, actual, info.written);
        let assigns = if target.branch {
            "a branch assigns"
        } else {
            "is assigned"
        };
        match expr {
            ActionValue::Literal(Value::String(text)) if is_reference(text) => self.report_fit(
                fit,
                format!(
                    "output is declared {} but {assigns} {}, which is {}",
                    declared.name(),
                    info.describe,
                    with_article(actual)
                ),
            ),
            ActionValue::Literal(_) => self.report_fit(
                fit,
                format!(
                    "output is declared {} but {assigns} a {} literal",
                    declared.name(),
                    actual.name()
                ),
            ),
            ActionValue::Operation(op) if matches!(op.as_ref(), ActionOperation::Record { .. }) => {
                self.report_fit(
                    fit,
                    format!(
                        "output is declared {} but {assigns} a RECORD",
                        declared.name()
                    ),
                );
            }
            ActionValue::Operation(_) => self.report_fit(
                fit,
                format!(
                    "output is declared {} but {assigns} {}, which gives {}",
                    declared.name(),
                    info.describe,
                    with_article(actual)
                ),
            ),
        }
        if fit == Fit::Yes {
            self.stored(target, info);
            self.check_precision(expr, target, info);
        }
    }

    /// T4: a value that does not fit the field it is written for. A string
    /// where a date is declared, or the other way round, says so: `date` and
    /// `string` are two types, and a string literal there is text that is no
    /// day.
    fn report_fit(&mut self, fit: Fit, message: String) {
        match fit {
            Fit::Yes => {}
            Fit::No => self.report(Rule::T4, message),
            Fit::DateAsText => self.report(
                Rule::T4,
                format!(
                    "{message}; a date is a day written as YYYY-MM-DD, and a string is no date"
                ),
            ),
        }
    }

    /// T4 for an output with `columns`: the rows `expr` builds as the
    /// elements of the table. Only rows written out in the article are
    /// checked; a table taken from a reference is not.
    fn check_table_rows(&mut self, expr: &ActionValue, columns: &[Column]) {
        let ActionValue::Operation(op) = expr else {
            return;
        };
        match op.as_ref() {
            ActionOperation::Foreach {
                as_name,
                body,
                combine: None | Some(CombineOp::Distinct),
                ..
            } => {
                // The binding shadows the declarations in the body, as in
                // `check_operation`, so a field of the element makes no claim.
                self.bound.push(Binding {
                    name: foreach_binding(as_name.as_deref()).to_string(),
                    fields: as_name.is_none(),
                });
                self.check_element_rows(body, columns);
                self.bound.pop();
            }
            ActionOperation::List { items } => {
                for item in items {
                    self.check_element_rows(item, columns);
                }
            }
            ActionOperation::If { cases, default } => {
                for branch in cases.iter().map(|case| &case.then).chain(default.iter()) {
                    self.check_table_rows(branch, columns);
                }
            }
            _ => {}
        }
    }

    /// T4 for one element of a table: a `RECORD`, or an `IF` whose branches
    /// are.
    fn check_element_rows(&mut self, expr: &ActionValue, columns: &[Column]) {
        let ActionValue::Operation(op) = expr else {
            return;
        };
        match op.as_ref() {
            ActionOperation::Record { fields } => self.check_row(fields, columns),
            ActionOperation::If { cases, default } => {
                for branch in cases.iter().map(|case| &case.then).chain(default.iter()) {
                    self.check_element_rows(branch, columns);
                }
            }
            _ => {}
        }
    }

    /// T4 for the fields of one `RECORD` against the columns of its table.
    fn check_row(&mut self, fields: &BTreeMap<String, ActionValue>, columns: &[Column]) {
        let output = self.output.clone().unwrap_or_default();
        for name in fields.keys() {
            if !columns.iter().any(|column| &column.name == name) {
                self.report(
                    Rule::T4,
                    format!("a row has the column '{name}', which '{output}' does not declare"),
                );
            }
        }
        for column in columns {
            let Some(expr) = fields.get(&column.name) else {
                self.report(
                    Rule::T4,
                    format!(
                        "a row lacks the column '{}' of '{output}'; write null for a \
                         column without a value",
                        column.name
                    ),
                );
                continue;
            };
            let declared = Ty::of(column.column_type);
            if let Some((actual, written)) = self.static_type(expr) {
                self.report_fit(
                    Fit::of(declared, actual, written),
                    format!(
                        "column '{}' is declared {} but is given a value of type {}",
                        column.name,
                        declared.name(),
                        actual.name()
                    ),
                );
            }
        }
    }

    /// The type of `expr` as far as it is known without following the
    /// path: a literal, a declared name, or an operation whose
    /// result type does not depend on its operands. With it, whether the
    /// expression is a string the rulework writes out. `None` claims nothing.
    fn static_type(&self, expr: &ActionValue) -> Option<(Ty, Option<Written>)> {
        match expr {
            ActionValue::Literal(Value::String(s)) if is_reference(s) => {
                let info = self.reference(s, &Facts::default());
                info.ty.map(|ty| (ty, info.written))
            }
            ActionValue::Literal(value) => Ty::of_literal(value).map(|ty| (ty, Written::of(value))),
            ActionValue::Operation(op) => match op.as_ref() {
                ActionOperation::Equals { .. }
                | ActionOperation::NotEquals { .. }
                | ActionOperation::GreaterThan { .. }
                | ActionOperation::LessThan { .. }
                | ActionOperation::GreaterThanOrEqual { .. }
                | ActionOperation::LessThanOrEqual { .. }
                | ActionOperation::And { .. }
                | ActionOperation::Or { .. }
                | ActionOperation::Not { .. }
                | ActionOperation::In { .. }
                | ActionOperation::NotIn { .. }
                | ActionOperation::IsNull { .. }
                | ActionOperation::NotNull { .. } => Some((Ty::Boolean, None)),
                ActionOperation::List { .. }
                | ActionOperation::Foreach {
                    combine: None | Some(CombineOp::Distinct),
                    ..
                } => Some((Ty::Array, None)),
                ActionOperation::Record { .. } => Some((Ty::Object, None)),
                _ => None,
            },
        }
    }

    /// Check an expression on a path with `facts`, in `slot`, and say what is
    /// known about its result.
    fn check_expr(&mut self, expr: &ActionValue, facts: &Facts, slot: Slot) -> Info {
        let info = self.check_value(expr, facts, slot);
        // The branches of an IF are each held against the output themselves.
        let is_choice = matches!(
            expr,
            ActionValue::Operation(op) if matches!(op.as_ref(), ActionOperation::If { .. })
        );
        if let Some(target) = slot.target
            && !is_choice
        {
            self.check_stored(expr, &info, target);
        }
        info
    }

    /// What [`Self::check_expr`] checks of the expression itself.
    fn check_value(&mut self, expr: &ActionValue, facts: &Facts, slot: Slot) -> Info {
        match expr {
            ActionValue::Literal(Value::Null) => {
                if !slot.absence_allowed {
                    self.report(
                        Rule::N2,
                        "a literal null may only be the value of a nullable output (directly \
                         or as a branch of its IF); here it would be calculated with, decided \
                         on or assigned to an output that is never absent"
                            .to_string(),
                    );
                }
                Info {
                    ty: None,
                    nullness: Nullness::Absent,
                    describe: "the literal null".to_string(),
                    written: None,
                    measured: Measured::default(),
                }
            }
            ActionValue::Literal(Value::String(s)) if is_reference(s) => {
                let info = self.reference(s, facts);
                if slot.assigned {
                    self.check_assignment(&info);
                }
                info
            }
            ActionValue::Literal(value) => Info::literal(value),
            ActionValue::Operation(op) => self.check_operation(op, facts, slot),
        }
    }

    /// N4 on assignment: a reference that may be absent on this path, written
    /// as (a branch of) the value of an output that is never absent, would
    /// make that output `null` at run time (`NullOutput`, RFC-036). The
    /// checker refuses it where it is written.
    fn check_assignment(&mut self, info: &Info) {
        let output = self.output.clone().unwrap_or_default();
        match info.nullness {
            Nullness::MayBeAbsent => self.report(
                Rule::N4,
                format!(
                    "{} may be absent and is assigned to '{output}', which is never absent; \
                     test for absence first (EQUALS … null) or declare '{output}' nullable",
                    info.describe
                ),
            ),
            Nullness::Absent => self.report(
                Rule::N4,
                format!(
                    "{} is absent on this path (the enclosing condition tested it with \
                     EQUALS … null) and is assigned to '{output}', which is never absent",
                    info.describe
                ),
            ),
            Nullness::Present | Nullness::Unknown => {}
        }
    }

    /// What the declarations and the path facts say about a reference.
    fn reference(&self, reference: &str, facts: &Facts) -> Info {
        let (path, root) = reference_path(reference);
        let describe = format!("'{path}'");
        if root == "referencedate" {
            let ty = if path == root {
                Some(Ty::Date)
            } else {
                match &path[root.len() + 1..] {
                    "year" | "month" | "day" => Some(Ty::Number),
                    "iso" => Some(Ty::Date),
                    _ => None,
                }
            };
            let part = Info::present(ty, &describe);
            return if ty == Some(Ty::Number) {
                part.measured_in(Measured::plain())
            } else {
                part
            };
        }
        if self.is_bound(root) {
            return Info {
                ty: None,
                nullness: Nullness::Unknown,
                describe,
                written: None,
                measured: Measured::default(),
            };
        }
        // An output an earlier action computed shows what its expression
        // showed.
        let computed = (path == root)
            .then(|| self.shown.get(root).copied())
            .flatten();
        let Some(symbol) = self.symbols.get(root).copied() else {
            return Info {
                ty: None,
                nullness: Nullness::Unknown,
                describe,
                written: None,
                measured: Measured::default().showing(computed.unwrap_or_default()),
            };
        };
        let nullness = if facts.absent.contains(path) {
            Nullness::Absent
        } else if facts.present.contains(path) {
            Nullness::Present
        } else if path != root {
            // A property of a record: objects are untyped, so nothing is
            // known about the field itself. What is known is the record: a
            // field of an absent record is absent (RFC-036).
            if facts.absent.contains(root) {
                Nullness::Absent
            } else if facts.present.contains(root) || !symbol.nullable {
                Nullness::Unknown
            } else {
                Nullness::MayBeAbsent
            }
        } else if symbol.nullable {
            Nullness::MayBeAbsent
        } else {
            Nullness::Present
        };
        let (ty, written, measured) = if path == root {
            let measured = match computed {
                Some(shown) => symbol.measured.showing(shown),
                None => symbol.measured,
            };
            (symbol.ty, symbol.written, measured)
        } else {
            (None, None, Measured::default())
        };
        Info {
            ty,
            nullness,
            describe,
            written,
            measured,
        }
    }

    /// N4: an operand that must be present on this path.
    fn require_present(&mut self, info: &Info, operation: &str) {
        match info.nullness {
            Nullness::MayBeAbsent => self.report(
                Rule::N4,
                format!(
                    "{} may be absent and is used in {operation} without an absence test; \
                     test for absence first (EQUALS … null) or declare the field non-nullable",
                    info.describe
                ),
            ),
            Nullness::Absent => self.report(
                Rule::N4,
                format!(
                    "{} is absent on this path (the enclosing condition tested it with \
                     EQUALS … null) and is used in {operation}",
                    info.describe
                ),
            ),
            Nullness::Present | Nullness::Unknown => {}
        }
    }

    /// T6: operands that match no row. The message opens in the form of the
    /// engine's error at run time (`ADD is not defined for (date, string)`),
    /// with `?` for an operand whose kind is not known, and then says which
    /// operand is what. The kinds are the ones the checker holds against the
    /// table, so a day written out where a date is asked shows as a date.
    fn unsupported(&mut self, name: &str, operands: &[Operand]) {
        let kinds: Vec<&str> = operands
            .iter()
            .map(|operand| operand.kind().map_or("?", Kind::name))
            .collect();
        let known: Vec<String> = operands
            .iter()
            .filter_map(|operand| {
                let ty = operand.ty?;
                Some(format!("{} is {}", operand.describe, with_article(ty)))
            })
            .collect();
        let detail = if known.is_empty() {
            String::new()
        } else {
            format!(": {}", known.join(", "))
        };
        self.report(
            Rule::T6,
            format!("{name} is not defined for ({}){detail}", kinds.join(", ")),
        );
    }

    /// T6 for operands given by position: `operands` held against `rows`.
    /// What the rows that admit them give, or `None` when that depends on an
    /// operand whose kind is not known, or when no row admits them.
    fn hold(&mut self, rows: &[Signature], name: &str, operands: &[Operand]) -> Option<Gives> {
        let kinds: Vec<Option<Kind>> = operands.iter().map(Operand::kind).collect();
        if signatures::admits(rows, &kinds) {
            return signatures::given(rows, &kinds);
        }
        self.unsupported(name, operands);
        None
    }

    /// T6 for one operand a row names (the date of `DATE_ADD`, its counts).
    fn require(&mut self, name: &str, operand: Operand, kind: Kind) {
        if operand.kind().is_some_and(|known| known != kind) {
            self.unsupported(name, &[operand]);
        }
    }

    /// T6 for a count a date operation names (a count of `DATE_ADD`, a part
    /// of `DATE`): one the rulework writes out is a whole number. The engine
    /// refuses `1.5` at run time and never cuts it off; a count that is
    /// computed is held there.
    fn whole(&mut self, name: &str, part: &str, count: &ActionValue) {
        let ActionValue::Literal(Value::Decimal(number)) = count else {
            return;
        };
        if !number.is_integer() {
            self.report(
                Rule::T6,
                format!("{name} '{part}' takes a whole number, and {number} is not one"),
            );
        }
    }

    /// The operand where a row asks a date (RFC-055, conversion 1): a string
    /// the rulework writes out as a day is a date there. One that is no day
    /// is the engine's `InvalidDate` at run time; it is reported here, and
    /// the operand then counts as unknown, so it is not reported again as a
    /// string. A field declared `string` stays a string.
    fn dated(&mut self, info: &Info, name: &str) -> Operand {
        let ty = match info.written {
            Some(Written::Day) => Some(Ty::Date),
            Some(Written::Text) => {
                self.report(
                    Rule::T6,
                    format!(
                        "{name} takes a date, and {} is no day that exists written as YYYY-MM-DD",
                        info.describe
                    ),
                );
                None
            }
            None => info.ty,
        };
        Operand {
            ty,
            describe: info.describe.clone(),
        }
    }

    /// The two operands of a comparison, once a date has made a date of the
    /// string written out beside it. An ordering has no row for strings, so
    /// there a written day is a date whatever stands beside it; `EQUALS`
    /// also compares two strings, so there it takes a date on the other
    /// side. The engine decides the same on the values (`comparison_kinds`).
    fn beside(&mut self, left: &Info, right: &Info, name: &str, ordering: bool) -> [Operand; 2] {
        let is_date = |info: &Info| info.ty == Some(Ty::Date);
        let is_day = |info: &Info| info.written == Some(Written::Day);
        if is_date(left) || is_date(right) || (ordering && (is_day(left) || is_day(right))) {
            [self.dated(left, name), self.dated(right, name)]
        } else {
            [Operand::of(left), Operand::of(right)]
        }
    }

    /// An operand that is calculated with, ordered, decided on, or otherwise
    /// needed as a present value.
    fn operand(&mut self, expr: &ActionValue, facts: &Facts, operation: &str) -> Info {
        let info = self.check_expr(expr, facts, OPERAND);
        // A literal null here is already reported under N2.
        if !is_null_literal(expr) {
            self.require_present(&info, operation);
        }
        info
    }

    /// An operation whose rows give its operands by position (T6, N4):
    /// arithmetic, rounding, `NOT`, `DATE` and, with `dates`, the operations
    /// that take dates only (`AGE`, `DAY_OF_WEEK`).
    fn positional(
        &mut self,
        operation: Operation,
        values: &[&ActionValue],
        facts: &Facts,
        dates: bool,
    ) -> Info {
        let name = operation.name();
        let infos: Vec<Info> = values
            .iter()
            .map(|value| self.operand(value, facts, name))
            .collect();
        let operands: Vec<Operand> = infos
            .iter()
            .map(|info| {
                if dates {
                    self.dated(info, name)
                } else {
                    Operand::of(info)
                }
            })
            .collect();
        let gives = self.hold(signatures::signatures(operation), name, &operands);
        let shown: Vec<Shown> = infos.iter().map(|info| info.measured.shown).collect();
        let measured = self
            .measure(
                signatures::measures(operation),
                name,
                &infos.iter().collect::<Vec<_>>(),
            )
            .showing(Shown::of_operation(operation, &shown));
        Info::present(result_type(gives, &infos), &format!("the {name}")).measured_in(measured)
    }

    /// `PERCENTAGE_OF` (T6, U1): two numbers, of which the first is a
    /// percentage. The result is what `of` is, an amount when that is one.
    fn percentage_of(&mut self, percentage: &ActionValue, of: &ActionValue, facts: &Facts) -> Info {
        let operation = Operation::PercentageOf;
        let name = operation.name();
        let percentage = self.operand(percentage, facts, name);
        let of = self.operand(of, facts, name);
        let gives = self.hold(
            signatures::signatures(operation),
            name,
            &[Operand::of(&percentage), Operand::of(&of)],
        );
        let shown = Shown::of_operation(operation, &[percentage.measured.shown, of.measured.shown]);
        let measured = self
            .measure(signatures::measures(operation), name, &[&percentage, &of])
            .showing(shown);
        Info::present(
            result_type(gives, std::slice::from_ref(&of)),
            &format!("the {name}"),
        )
        .measured_in(measured)
    }

    /// `ROUND`, `CEIL` or `FLOOR` of `value` to `precision` decimals: a
    /// number that has no more decimals than that, whatever `value` had.
    fn rounding(
        &mut self,
        operation: Operation,
        value: &ActionValue,
        precision: i64,
        facts: &Facts,
    ) -> Info {
        let info = self.positional(operation, &[value], facts, false);
        Info {
            measured: info
                .measured
                .showing(info.measured.shown.rounded(precision)),
            ..info
        }
    }

    /// An ordering (T6, N4): two numbers or two dates.
    fn ordering(
        &mut self,
        operation: Operation,
        subject: &ActionValue,
        value: &ActionValue,
        facts: &Facts,
    ) -> Info {
        let name = operation.name();
        let left = self.operand(subject, facts, name);
        let right = self.operand(value, facts, name);
        let operands = self.beside(&left, &right, name, true);
        self.hold(signatures::signatures(operation), name, &operands);
        self.measure(signatures::measures(operation), name, &[&left, &right]);
        Info::present(Some(Ty::Boolean), &format!("the {name}"))
    }

    /// `AND` and `OR` (T6, N4 flow): boolean conditions, each checked with
    /// what the earlier ones established.
    fn conditions(
        &mut self,
        operation: Operation,
        conditions: &[ActionValue],
        facts: &Facts,
    ) -> Info {
        let name = operation.name();
        let mut path = facts.clone();
        let mut operands = Vec::with_capacity(conditions.len());
        for condition in conditions {
            let info = self.operand(condition, &path, name);
            operands.push(Operand::of(&info));
            // AND stops at the first false, so later conditions run only
            // when the earlier ones held; OR stops at the first true, so
            // later conditions run only when the earlier ones failed
            // (RFC-036). That is what makes the guard idiom work, and the
            // checker follows the same order.
            let mut learned = Facts::default();
            if operation == Operation::And {
                self.facts_when_true(condition, &mut learned);
            } else {
                self.facts_when_false(condition, &mut learned);
            }
            path = path.with(&learned);
        }
        self.hold(signatures::signatures(operation), name, &operands);
        Info::present(Some(Ty::Boolean), &format!("the {name}"))
    }

    /// `IN` and `NOT_IN` (T6): a subject and an array of its type.
    ///
    /// Membership is structural: `IN(null, [650])` is a definite false
    /// (RFC-036), the same way `EQUALS` decides on an absence. The subject
    /// therefore need not be established present, and a `null` among the
    /// `values` is an element of a list, a membership test for absence (N2).
    /// An element is held against the subject as `EQUALS` holds its two
    /// operands, which is how the engine compares them. An array given as
    /// `value` has to be one; where it is a definition that holds a list,
    /// the type its elements share is held against the subject in the same
    /// way. Of any other array the checker does not know the elements.
    fn membership(
        &mut self,
        name: &str,
        subject: &ActionValue,
        value: Option<&ActionValue>,
        values: Option<&[ActionValue]>,
        facts: &Facts,
    ) -> Info {
        let subject = self.check_expr(subject, facts, OPERAND);
        // The engine refuses both forms at run time, in these words.
        match (value, values) {
            (Some(_), Some(_)) => self.report(
                Rule::T6,
                format!("{name} takes 'values' or 'value', not both"),
            ),
            (None, None) => self.report(Rule::T6, format!("{name} requires 'values' or 'value'")),
            _ => {}
        }
        if let Some(value) = value {
            let array = self.check_expr(value, facts, OPERAND);
            if array.ty.is_some_and(|ty| ty != Ty::Array) {
                self.unsupported(name, &[Operand::of(&subject), Operand::of(&array)]);
            }
            if let Some(element) = self.element_of(value) {
                let pair = self.beside(&subject, &element, name, false);
                self.hold(signatures::signatures(Operation::Equals), name, &pair);
            }
        }
        for item in values.into_iter().flatten() {
            let element = self.check_expr(item, facts, ABSENCE_ALLOWED);
            if is_null_literal(item) {
                continue;
            }
            let pair = self.beside(&subject, &element, name, false);
            self.hold(signatures::signatures(Operation::Equals), name, &pair);
            self.measure(
                signatures::measures(Operation::In),
                name,
                &[&subject, &element],
            );
        }
        Info::present(Some(Ty::Boolean), &format!("the {name}"))
    }

    /// An element of the list `array` names, when that is a definition whose
    /// elements have one type. Nothing declares what any other array holds.
    fn element_of(&self, array: &ActionValue) -> Option<Info> {
        let name = reference_of(array)?;
        if self.is_bound(name) {
            return None;
        }
        let elements = self.symbols.get(name)?.elements?;
        Some(Info {
            written: elements.written,
            ..Info::present(Some(elements.ty), &format!("an element of '{name}'"))
        })
    }

    /// `FOREACH` (T6, N4 flow): a boolean `filter`, and a body of the type
    /// its `combine` reduces. The collection is not held against a type: one
    /// that is no array is iterated once (RFC-055, conversion 4).
    fn iteration(
        &mut self,
        collection: &ActionValue,
        as_name: Option<&str>,
        body: &ActionValue,
        filter: Option<&ActionValue>,
        combine: Option<CombineOp>,
        facts: &Facts,
    ) -> Info {
        // A null collection iterates nothing (RFC-036), so the collection
        // need not be established present.
        let iterated = self.check_expr(collection, facts, OPERAND);
        self.refuse_decision("FOREACH", &iterated);
        self.bound.push(Binding {
            name: foreach_binding(as_name).to_string(),
            fields: as_name.is_none(),
        });
        // The body runs only for the elements the filter lets through, so
        // what the filter established holds in the body.
        let mut body_facts = facts.clone();
        if let Some(filter) = filter {
            let info = self.operand(filter, facts, "FOREACH filter");
            self.hold(
                signatures::condition(),
                "FOREACH filter",
                &[Operand::of(&info)],
            );
            self.facts_when_true(filter, &mut body_facts);
        }
        // Without `combine` or with DISTINCT the FOREACH builds an array,
        // and its elements may be absences like the items of a LIST; ONLY
        // hands the element on as it is. With another combine the body is
        // calculated with or decided on.
        let body_info = match combine {
            None | Some(CombineOp::Only | CombineOp::Distinct) => {
                self.check_expr(body, &body_facts, ABSENCE_ALLOWED)
            }
            Some(_) => self.operand(body, &body_facts, "FOREACH body"),
        };
        self.bound.pop();
        let Some(combine) = combine else {
            return Info::present(Some(Ty::Array), "the FOREACH");
        };
        // The body stands for every element the reduction takes.
        let gives = match combine {
            CombineOp::Only | CombineOp::Distinct => None,
            CombineOp::Add | CombineOp::Min | CombineOp::Max | CombineOp::And | CombineOp::Or => {
                self.hold(
                    signatures::combine_signatures(combine),
                    &format!("FOREACH combine {}", combine.as_str()),
                    &[Operand::of(&body_info)],
                )
            }
        };
        let reduced = result_type(gives, std::slice::from_ref(&body_info));
        // The reduction has the measure of the elements it takes.
        let measured = self.measure(
            signatures::combine_measures(combine),
            &format!("FOREACH combine {}", combine.as_str()),
            &[&body_info],
        );
        match combine {
            CombineOp::Distinct => Info::present(Some(Ty::Array), "the FOREACH"),
            CombineOp::Add | CombineOp::And | CombineOp::Or => {
                Info::present(reduced, "the FOREACH").measured_in(measured)
            }
            // The lowest or highest of nothing is absent, and whether the
            // collection is empty is not something the checker can know.
            CombineOp::Min | CombineOp::Max => Info {
                nullness: Nullness::Unknown,
                ..Info::present(reduced, "the FOREACH").measured_in(measured)
            },
            // The one element the filter left, of the body's type; absent
            // when it left none.
            CombineOp::Only => Info {
                nullness: Nullness::Unknown,
                ..Info::present(body_info.ty, "the FOREACH").measured_in(measured)
            },
        }
    }

    /// T6 for a decision where an operation takes none: a decision is read
    /// through its fields, passed on, called anew and compared, and no other
    /// operation takes it as a whole (RFC-055, "Decisions").
    fn refuse_decision(&mut self, name: &str, operand: &Info) {
        if operand.ty == Some(Ty::Decision) {
            self.unsupported(name, &[Operand::of(operand)]);
        }
    }

    /// One operand that has to be a date (T6, N4).
    fn date_operand(&mut self, name: &str, date: &ActionValue, facts: &Facts) {
        let info = self.operand(date, facts, name);
        let operand = self.dated(&info, name);
        self.require(name, operand, Kind::Date);
    }

    fn check_operation(&mut self, op: &ActionOperation, facts: &Facts, slot: Slot) -> Info {
        let name = op.operation_name();
        match op {
            ActionOperation::Add { values } => {
                self.positional(Operation::Add, &each(values), facts, false)
            }
            ActionOperation::Subtract { values } => {
                self.positional(Operation::Subtract, &each(values), facts, false)
            }
            ActionOperation::Multiply { values } => {
                self.positional(Operation::Multiply, &each(values), facts, false)
            }
            ActionOperation::Divide { values } => {
                self.positional(Operation::Divide, &each(values), facts, false)
            }
            ActionOperation::Max { values } => {
                self.positional(Operation::Max, &each(values), facts, false)
            }
            ActionOperation::Min { values } => {
                self.positional(Operation::Min, &each(values), facts, false)
            }
            ActionOperation::Round { value, precision } => {
                self.rounding(Operation::Round, value, *precision, facts)
            }
            ActionOperation::Ceil { value, precision } => {
                self.rounding(Operation::Ceil, value, *precision, facts)
            }
            ActionOperation::Floor { value, precision } => {
                self.rounding(Operation::Floor, value, *precision, facts)
            }
            ActionOperation::GreaterThan { subject, value } => {
                self.ordering(Operation::GreaterThan, subject, value, facts)
            }
            ActionOperation::LessThan { subject, value } => {
                self.ordering(Operation::LessThan, subject, value, facts)
            }
            ActionOperation::GreaterThanOrEqual { subject, value } => {
                self.ordering(Operation::GreaterThanOrEqual, subject, value, facts)
            }
            ActionOperation::LessThanOrEqual { subject, value } => {
                self.ordering(Operation::LessThanOrEqual, subject, value, facts)
            }
            ActionOperation::Equals { subject, value }
            | ActionOperation::NotEquals { subject, value } => {
                self.equality(subject, value, facts, name);
                Info::present(Some(Ty::Boolean), &format!("the {name}"))
            }
            ActionOperation::IsNull { subject } | ActionOperation::NotNull { subject } => {
                let info = self.check_expr(subject, facts, OPERAND);
                self.absence_test(&info, subject, facts, name);
                Info::present(Some(Ty::Boolean), &format!("the {name}"))
            }
            ActionOperation::And { conditions } => {
                self.conditions(Operation::And, conditions, facts)
            }
            ActionOperation::Or { conditions } => self.conditions(Operation::Or, conditions, facts),
            ActionOperation::Not { value } => {
                self.positional(Operation::Not, &[value], facts, false)
            }
            ActionOperation::If { cases, default } => {
                self.conditional(cases, default.as_ref(), facts, slot)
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
            } => self.membership(name, subject, value.as_ref(), values.as_deref(), facts),
            ActionOperation::Record { fields } => {
                // A container like a LIST: a column may hold null
                // (`arrayColumn`), and a row is never itself absent.
                for field in fields.values() {
                    let column = self.check_expr(field, facts, ABSENCE_ALLOWED);
                    self.refuse_decision("RECORD", &column);
                }
                Info::present(Some(Ty::Object), "the RECORD")
            }
            ActionOperation::List { items } => {
                // A container literal: an element may be an absence (RFC-036
                // compares containers element by element, and a null inside
                // one is a value), and elements are untyped.
                for item in items {
                    self.check_expr(item, facts, ABSENCE_ALLOWED);
                }
                Info::present(Some(Ty::Array), "the LIST")
            }
            ActionOperation::Foreach {
                collection,
                as_name,
                body,
                filter,
                combine,
            } => self.iteration(
                collection,
                as_name.as_deref(),
                body,
                filter.as_ref(),
                *combine,
                facts,
            ),
            ActionOperation::Age {
                date_of_birth,
                reference_date,
            } => self.positional(
                Operation::Age,
                &[date_of_birth, reference_date],
                facts,
                true,
            ),
            ActionOperation::DateAdd {
                date,
                years,
                months,
                weeks,
                days,
            } => {
                self.date_operand(name, date, facts);
                let counts = [
                    (Unit::Years, years),
                    (Unit::Months, months),
                    (Unit::Weeks, weeks),
                    (Unit::Days, days),
                ];
                for (part, count) in counts {
                    if let Some(count) = count {
                        let info = self.operand(count, facts, name);
                        self.require(
                            &format!("{name} '{}'", part.name()),
                            Operand::of(&info),
                            Kind::Number,
                        );
                        self.whole(name, part.name(), count);
                        self.count(name, part, &info);
                    }
                }
                Info::present(Some(Ty::Date), "the DATE_ADD")
            }
            ActionOperation::Date { year, month, day } => {
                for (part, value) in [("year", year), ("month", month), ("day", day)] {
                    self.whole(name, part, value);
                }
                self.positional(Operation::Date, &[year, month, day], facts, false)
            }
            ActionOperation::DayOfWeek { date } => {
                self.positional(Operation::DayOfWeek, &[date], facts, true)
            }
            ActionOperation::DateDiff { from, to, unit } => {
                let from = self.operand(from, facts, name);
                let to = self.operand(to, facts, name);
                let dates = [self.dated(&from, name), self.dated(&to, name)];
                if dates
                    .iter()
                    .any(|date| date.kind().is_some_and(|kind| kind != Kind::Date))
                {
                    self.unsupported(name, &dates);
                }
                // The difference is in the unit `in` names, when that is
                // written out.
                let counted_in = match unit {
                    ActionValue::Literal(Value::String(name)) => signatures::named_unit(name),
                    _ => None,
                };
                let unit = self.check_expr(unit, facts, OPERAND);
                self.require("DATE_DIFF 'in'", Operand::of(&unit), Kind::String);
                Info::present(Some(Ty::Number), "the DATE_DIFF")
                    .measured_in(Measured::of(counted_in))
            }
            // RFC-032: DATE_PART reads one calendar component as a number,
            // START_OF truncates a date and stays a date.
            ActionOperation::DatePart { date, .. } => {
                self.date_operand(name, date, facts);
                let measured = self.measure(signatures::measures(Operation::DatePart), name, &[]);
                Info::present(Some(Ty::Number), "the DATE_PART").measured_in(measured)
            }
            ActionOperation::StartOf { date, .. } => {
                self.date_operand(name, date, facts);
                Info::present(Some(Ty::Date), "the START_OF")
            }
            ActionOperation::PercentageOf { percentage, of } => {
                self.percentage_of(percentage, of, facts)
            }
        }
    }

    /// `EQUALS` and `NOT_EQUALS` (N1, T6). Either side may be a literal
    /// `null`: that is the absence test, and the other side must then be a
    /// field that may be absent. Otherwise both sides are compared as values
    /// of one type, and an absent value may take part: `EQUALS` is
    /// structural.
    fn equality(&mut self, subject: &ActionValue, value: &ActionValue, facts: &Facts, name: &str) {
        match (is_null_literal(subject), is_null_literal(value)) {
            (true, true) => {
                self.report(
                    Rule::N1,
                    format!("{name} compares null with null, which decides nothing"),
                );
            }
            (true, false) | (false, true) => {
                let other = if is_null_literal(subject) {
                    value
                } else {
                    subject
                };
                let info = self.check_expr(other, facts, OPERAND);
                self.absence_test(&info, other, facts, name);
            }
            (false, false) => {
                let left = self.check_expr(subject, facts, OPERAND);
                let right = self.check_expr(value, facts, OPERAND);
                let operands = self.beside(&left, &right, name, false);
                self.hold(signatures::signatures(Operation::Equals), name, &operands);
                self.measure(
                    signatures::measures(Operation::Equals),
                    name,
                    &[&left, &right],
                );
            }
        }
    }

    /// N1: the subject of an absence test must be something that can be
    /// absent. A field the law declares never absent, a literal, or an
    /// operation that always yields a value cannot be. A nullable field that
    /// an enclosing condition already established present cannot be either,
    /// but there the test is redundant rather than wrong, and the message
    /// says so.
    fn absence_test(&mut self, info: &Info, subject: &ActionValue, facts: &Facts, name: &str) {
        if info.nullness != Nullness::Present {
            return;
        }
        let guarded = reference_of(subject).is_some_and(|path| facts.present.contains(path));
        let message = if guarded {
            format!(
                "{} is already established present on this path (an enclosing condition tested \
                 it with EQUALS … null), so comparing it with null in {name} cannot be true; \
                 the test is redundant",
                info.describe
            )
        } else {
            format!(
                "{} is not nullable, so comparing it with null in {name} cannot be true; \
                 declare `nullable: true` or remove the test",
                info.describe
            )
        };
        self.report(Rule::N1, message);
    }

    /// `IF` (N3, N4 flow, T6). Each `when` is checked with what the earlier
    /// cases established by failing, each `then` with what its own `when`
    /// established by holding, the `default` with everything that failed.
    fn conditional(
        &mut self,
        cases: &[crate::article::Case],
        default: Option<&ActionValue>,
        facts: &Facts,
        slot: Slot,
    ) -> Info {
        let mut path = facts.clone();
        let mut branches: Vec<Info> = Vec::new();
        // An outcome of an IF that is an output's value is assigned to it.
        let outcome = Slot {
            target: slot.target.map(Target::of_branch),
            ..slot
        };
        for case in cases {
            let info = self.operand(&case.when, &path, "IF condition");
            self.hold(signatures::condition(), "IF when", &[Operand::of(&info)]);
            let mut holds = Facts::default();
            self.facts_when_true(&case.when, &mut holds);
            branches.push(self.check_expr(&case.then, &path.with(&holds), outcome));
            let mut fails = Facts::default();
            self.facts_when_false(&case.when, &mut fails);
            path = path.with(&fails);
        }
        let exhaustive = cases.last().is_some_and(|case| is_true_literal(&case.when));
        let mut nullness = Nullness::Present;
        match default {
            Some(default) => branches.push(self.check_expr(default, &path, outcome)),
            None if exhaustive => {}
            None => {
                if !slot.absence_allowed {
                    self.report(
                        Rule::N3,
                        "IF without default (or with `default: null`) may yield null; add a \
                         default or declare the output nullable"
                            .to_string(),
                    );
                }
                nullness = Nullness::MayBeAbsent;
            }
        }
        let ty = self.outcomes(&branches);
        // The outcomes have one measure, as the operands of a comparison
        // have. An outcome that is absent has none and says nothing.
        let chosen: Vec<&Info> = branches
            .iter()
            .filter(|branch| branch.nullness != Nullness::Absent)
            .collect();
        let shown: Vec<Shown> = chosen.iter().map(|branch| branch.measured.shown).collect();
        let measured = self
            .measure(signatures::measures(Operation::If), "IF", &chosen)
            .showing(Shown::either(&shown));
        let mut describe = "the IF".to_string();
        for branch in &branches {
            match branch.nullness {
                Nullness::Present => {}
                Nullness::Unknown => {
                    if nullness == Nullness::Present {
                        nullness = Nullness::Unknown;
                    }
                }
                Nullness::Absent | Nullness::MayBeAbsent => {
                    nullness = Nullness::MayBeAbsent;
                    describe = format!("the IF, whose branch {} may be absent,", branch.describe);
                }
            }
        }
        Info {
            ty,
            nullness,
            describe,
            written: None,
            measured: Measured::default(),
        }
        .measured_in(measured)
    }

    /// T6 for the outcomes of an `IF`, which have one type, and that type
    /// when the checker knows it. An outcome whose type is not known (a
    /// `null`, a field of a record) is left out. Beside an outcome that is a
    /// date, a string the rulework writes out as a day is one too.
    fn outcomes(&mut self, branches: &[Info]) -> Option<Ty> {
        let any_date = branches.iter().any(|branch| branch.ty == Some(Ty::Date));
        let typed: Vec<(Ty, Operand)> = branches
            .iter()
            .filter_map(|branch| {
                let ty = match (branch.ty?, branch.written) {
                    (Ty::String, Some(Written::Day)) if any_date => Ty::Date,
                    (ty, _) => ty,
                };
                let operand = Operand {
                    ty: Some(ty),
                    describe: branch.describe.clone(),
                };
                Some((ty, operand))
            })
            .collect();
        let (first, _) = typed.first()?;
        if typed.iter().any(|(ty, _)| ty.kind() != first.kind()) {
            let operands: Vec<Operand> = typed.into_iter().map(|(_, operand)| operand).collect();
            self.unsupported("IF", &operands);
            return None;
        }
        if typed.iter().all(|(ty, _)| ty == first) {
            Some(*first)
        } else if first.is_numeric() {
            // A plain number among amounts: the outcome is an amount.
            Some(Ty::Amount)
        } else {
            // An object among decisions: no claim which.
            None
        }
    }

    /// The facts a boolean output computed earlier in this article carries,
    /// when a condition references it as `$name`. A `FOREACH` binding of the
    /// same name shadows the output.
    fn derived_facts(&self, condition: &ActionValue) -> Option<&Derived> {
        let path = reference_of(condition)?;
        if path.contains('.') || self.is_bound(path) {
            return None;
        }
        self.derived.get(path)
    }

    /// The variables a condition establishes as present or absent when it
    /// holds.
    fn facts_when_true(&self, condition: &ActionValue, out: &mut Facts) {
        let ActionValue::Operation(op) = condition else {
            if let Some(derived) = self.derived_facts(condition) {
                out.extend(&derived.when_true);
            }
            return;
        };
        match op.as_ref() {
            ActionOperation::Equals { subject, value } => {
                if let Some(path) = null_tested(subject, value) {
                    out.mark_absent(path);
                }
            }
            ActionOperation::NotEquals { subject, value } => {
                if let Some(path) = null_tested(subject, value) {
                    out.mark_present(path);
                }
            }
            ActionOperation::IsNull { subject } => {
                if let Some(path) = reference_of(subject) {
                    out.mark_absent(path);
                }
            }
            ActionOperation::NotNull { subject } => {
                if let Some(path) = reference_of(subject) {
                    out.mark_present(path);
                }
            }
            ActionOperation::Not { value } => self.facts_when_false(value, out),
            ActionOperation::And { conditions } => {
                for condition in conditions {
                    self.facts_when_true(condition, out);
                }
            }
            _ => {}
        }
    }

    /// The variables a condition establishes as present or absent when it
    /// fails.
    fn facts_when_false(&self, condition: &ActionValue, out: &mut Facts) {
        let ActionValue::Operation(op) = condition else {
            if let Some(derived) = self.derived_facts(condition) {
                out.extend(&derived.when_false);
            }
            return;
        };
        match op.as_ref() {
            ActionOperation::Equals { subject, value } => {
                if let Some(path) = null_tested(subject, value) {
                    out.mark_present(path);
                }
            }
            ActionOperation::NotEquals { subject, value } => {
                if let Some(path) = null_tested(subject, value) {
                    out.mark_absent(path);
                }
            }
            ActionOperation::IsNull { subject } => {
                if let Some(path) = reference_of(subject) {
                    out.mark_present(path);
                }
            }
            ActionOperation::NotNull { subject } => {
                if let Some(path) = reference_of(subject) {
                    out.mark_absent(path);
                }
            }
            ActionOperation::Not { value } => self.facts_when_true(value, out),
            ActionOperation::Or { conditions } => {
                for condition in conditions {
                    self.facts_when_false(condition, out);
                }
            }
            _ => {}
        }
    }
}

/// The operands of an operation that takes a list of them.
fn each(values: &[ActionValue]) -> Vec<&ActionValue> {
    values.iter().collect()
}

/// The type of what an operation gives: the kind its row names, where an
/// `amount` among the operands makes a number an amount. `None` when the row
/// gives the type of an operand, or when no single row is known to apply.
fn result_type(gives: Option<Gives>, operands: &[Info]) -> Option<Ty> {
    match gives? {
        Gives::Kind(Kind::Number) if operands.iter().any(|o| o.ty == Some(Ty::Amount)) => {
            Some(Ty::Amount)
        }
        Gives::Kind(kind) => Some(Ty::of_kind(kind)),
        Gives::Operand => None,
    }
}

/// A type with its article, for a sentence: `a number`, `an amount`.
fn with_article(ty: Ty) -> String {
    let article = match ty {
        Ty::Amount | Ty::Array | Ty::Object => "an",
        Ty::String | Ty::Number | Ty::Boolean | Ty::Date | Ty::Decision => "a",
    };
    format!("{article} {}", ty.name())
}

/// The expression an action computes, or `None` for a malformed inline
/// action: that is the evaluator's error to report, and the checker claims
/// nothing about it.
fn action_expression(action: &Action) -> Option<ActionValue> {
    match &action.operation {
        Some(operation) => crate::engine::action_to_operation(action, operation)
            .ok()
            .map(|op| ActionValue::Operation(Box::new(op))),
        // `value: null` at the action level deserializes to no value at
        // all, and the evaluator then yields `null`: it is the literal null
        // written in the only way YAML allows here.
        None => Some(
            action
                .value
                .clone()
                .unwrap_or(ActionValue::Literal(Value::Null)),
        ),
    }
}

/// The reference an `EQUALS`/`NOT_EQUALS` tests against a literal `null`.
fn null_tested<'v>(subject: &'v ActionValue, value: &'v ActionValue) -> Option<&'v str> {
    if is_null_literal(value) {
        reference_of(subject)
    } else if is_null_literal(subject) {
        reference_of(value)
    } else {
        None
    }
}

/// The declarations of an article as a symbol table: parameters, inputs,
/// outputs, definitions (constants, never absent) and open terms. An optional
/// open term without a `default` resolves to `null` when nothing implements
/// it (RFC-003), so it is nullable; a term with a default is filled by that
/// default, also when an implementation is silent for the case, so it is not.
/// A name declared twice (an input that is also an output) is nullable when
/// either declaration says so.
fn environment(article: &Article) -> BTreeMap<String, Symbol> {
    let mut symbols: BTreeMap<String, Symbol> = BTreeMap::new();
    let mut declare = |name: &str, symbol: Symbol| {
        symbols
            .entry(name.to_string())
            .and_modify(|existing| {
                existing.nullable |= symbol.nullable;
                if existing.ty.is_none() {
                    existing.ty = symbol.ty;
                    existing.written = symbol.written;
                    existing.measured = symbol.measured;
                }
            })
            .or_insert(symbol);
    };
    let declared = |declared: ParameterType, nullable: bool, measured: Measured| Symbol {
        ty: Some(Ty::of(declared)),
        nullable,
        written: None,
        measured,
        elements: None,
    };
    for parameter in article.get_parameters() {
        declare(
            &parameter.name,
            declared(
                parameter.param_type,
                parameter.is_nullable(),
                Measured::declared(parameter.param_type, parameter.type_spec.as_ref()),
            ),
        );
    }
    for input in article.get_inputs() {
        declare(
            &input.name,
            declared(
                input.input_type,
                input.is_nullable(),
                Measured::declared(input.input_type, input.type_spec.as_ref()),
            ),
        );
    }
    for output in article.get_outputs() {
        declare(
            &output.name,
            declared(
                output.output_type,
                output.is_nullable(),
                Measured::declared(output.output_type, output.type_spec.as_ref()),
            ),
        );
    }
    if let Some(definitions) = article.get_definitions() {
        for (name, definition) in definitions {
            declare(name, definition_symbol(definition));
        }
    }
    if let Some(terms) = article.get_open_terms() {
        for term in terms {
            declare(
                &term.id,
                declared(
                    term.term_type,
                    !term.required && !term.has_default(),
                    Measured::open_term(term.term_type, term.type_spec.as_ref()),
                ),
            );
        }
    }
    symbols
}

/// What a definition says about its name: the type of the literal it holds,
/// or the type it declares where the literal can be one (a number declared
/// `amount`, a day declared `date`). A string it holds without declaring it
/// a date is written out, and is a date where one is required (RFC-055,
/// conversion 1). A constant is never absent.
fn definition_symbol(definition: &Definition) -> Symbol {
    let value = definition.value();
    let literal = Ty::of_literal(value);
    let written = Written::of(value);
    let declared = match definition {
        Definition::Structured { def_type, .. } => def_type.map(Ty::of),
        Definition::Simple(_) => None,
    };
    let (ty, written) = match (declared, literal) {
        (Some(Ty::Date), Some(Ty::String)) if written == Some(Written::Day) => {
            (Some(Ty::Date), None)
        }
        // Text that is no day in a definition declared a date is reported at
        // the definition (T4), and makes no claim where it is used.
        (Some(Ty::Date), Some(Ty::String)) => (None, None),
        (Some(declared), Some(actual)) if declared.compatible(actual) => (Some(declared), written),
        _ => (literal, written),
    };
    let elements = match value {
        Value::Array(list) => Elements::of(list),
        _ => None,
    };
    Symbol {
        ty,
        nullable: false,
        written,
        measured: Measured::definition(definition),
        elements,
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;
    use crate::article::LawLoad;

    /// A one-article law around the given declarations and actions.
    pub(super) fn law(id: &str, execution: &str) -> ArticleBasedLaw {
        let indented: String = execution
            .lines()
            .map(|line| format!("        {line}\n"))
            .collect();
        let yaml = format!(
            "$id: {id}\nregulatory_layer: WET\npublication_date: '2025-01-01'\narticles:\n  - number: '1'\n    text: t\n    machine_readable:\n      execution:\n{indented}"
        );
        ArticleBasedLaw::from_yaml_str(&yaml).unwrap_or_else(|e| panic!("{e}\n{yaml}"))
    }

    pub(super) fn rules(findings: &[Finding]) -> Vec<Rule> {
        findings.iter().map(|f| f.rule).collect()
    }

    pub(super) fn check(execution: &str) -> Vec<Finding> {
        check_law_alone(&law("t", execution))
    }

    fn assert_clean(execution: &str) {
        let findings = check(execution);
        assert!(findings.is_empty(), "unexpected findings: {findings:#?}");
    }

    #[test]
    fn a_reference_is_no_text_the_rulework_writes_out() {
        let written = |text: &str| Written::of(&Value::String(text.to_string()));
        assert_eq!(written("2025-01-01"), Some(Written::Day));
        assert_eq!(written("binnenkort"), Some(Written::Text));
        // `$` names a field, whose type the checker takes from its
        // declaration; it is neither a day nor text that is no day.
        assert_eq!(written("$peildatum"), None);
        assert_eq!(written("$2025"), None);
    }

    /// As [`check`], for an article that also has `definitions`.
    pub(super) fn check_defined(definitions: &str, execution: &str) -> Vec<Finding> {
        let indent = |text: &str| -> String {
            text.lines()
                .filter(|line| !line.is_empty())
                .map(|line| format!("        {line}\n"))
                .collect()
        };
        let yaml = format!(
            "$id: t\nregulatory_layer: WET\npublication_date: '2025-01-01'\narticles:\n  - number: '1'\n    text: t\n    machine_readable:\n      definitions:\n{}      execution:\n{}",
            indent(definitions),
            indent(execution)
        );
        let law = ArticleBasedLaw::from_yaml_str(&yaml).unwrap_or_else(|e| panic!("{e}\n{yaml}"));
        check_law_alone(&law)
    }

    fn assert_only(execution: &str, rule: Rule, needle: &str) -> Finding {
        only(check(execution), rule, needle)
    }

    /// The one finding among `findings`, which is under `rule` and says
    /// `needle`.
    fn only(findings: Vec<Finding>, rule: Rule, needle: &str) -> Finding {
        assert_eq!(rules(&findings), vec![rule], "{findings:#?}");
        let finding = findings.into_iter().next().unwrap();
        assert!(
            finding.message.contains(needle),
            "message {:?} does not contain {needle:?}",
            finding.message
        );
        finding
    }

    // -- N1 -----------------------------------------------------------------

    const N1_FAIL: &str = r#"
input:
  - name: huur
    type: amount
    source: {}
output:
  - name: geen_huur
    type: boolean
actions:
  - output: geen_huur
    value:
      operation: EQUALS
      subject: $huur
      value: null
"#;

    #[test]
    fn n1_absence_test_on_a_non_nullable_field_is_an_error() {
        let finding = assert_only(N1_FAIL, Rule::N1, "'huur' is not nullable");
        assert_eq!(finding.location.to_string(), "output 'geen_huur'");
        assert_eq!(finding.article, "1");
        assert_eq!(finding.law_id, "t");
        // The nested EQUALS behind NOT, and NOT_EQUALS, IS_NULL and NOT_NULL, are
        // the same test.
        for variant in [
            "operation: NOT_EQUALS\n      subject: $huur\n      value: null",
            "operation: IS_NULL\n      subject: $huur",
            "operation: NOT_NULL\n      subject: $huur",
            "operation: NOT\n      value:\n        operation: EQUALS\n        subject: $huur\n        value: null",
        ] {
            let yaml = N1_FAIL.replace(
                "operation: EQUALS\n      subject: $huur\n      value: null",
                variant,
            );
            assert_eq!(rules(&check(&yaml)), vec![Rule::N1], "{variant}");
        }
    }

    #[test]
    fn n1_absence_test_on_a_nullable_field_or_a_property_path_is_fine() {
        assert_clean(&N1_FAIL.replace("type: amount\n", "type: amount\n    nullable: true\n"));
        // A property of a record: objects are untyped, no claim.
        assert_clean(&N1_FAIL.replace("subject: $huur", "subject: $huur.bedrag"));
        // The literal null may sit on the subject side as well.
        assert_clean(
            &N1_FAIL
                .replace(
                    "subject: $huur\n      value: null",
                    "subject: null\n      value: $huur",
                )
                .replace("type: amount\n", "type: amount\n    nullable: true\n"),
        );
    }

    #[test]
    fn n1_a_literal_or_a_definition_is_never_absent() {
        assert_only(
            &N1_FAIL.replace("subject: $huur", "subject: 650"),
            Rule::N1,
            "the literal is not nullable",
        );
        let with_definition = r#"
$id: t
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      definitions:
        GRENS: 650
      execution:
        output:
          - name: geen_grens
            type: boolean
        actions:
          - output: geen_grens
            value:
              operation: EQUALS
              subject: $GRENS
              value: null
"#;
        // The environment entry for the definition is what makes this a claim.
        let findings = check_law_alone(&ArticleBasedLaw::from_yaml_str(with_definition).unwrap());
        assert_eq!(rules(&findings), vec![Rule::N1], "{findings:#?}");
        assert!(findings[0].message.contains("'GRENS' is not nullable"));
        assert_only(
            &N1_FAIL.replace("subject: $huur", "subject: $referencedate"),
            Rule::N1,
            "'referencedate' is not nullable",
        );
    }

    // -- N2 -----------------------------------------------------------------

    #[test]
    fn n2_null_literal_only_as_the_value_of_a_nullable_output() {
        let direct = r#"
output:
  - name: klasse
    type: string
    nullable: true
actions:
  - output: klasse
    value: null
"#;
        assert_clean(direct);
        assert_only(
            &direct.replace("    nullable: true\n", ""),
            Rule::N2,
            "literal null may only be the value of a nullable output",
        );
        let branch = r#"
input:
  - name: huur
    type: amount
    source: {}
output:
  - name: klasse
    type: string
    nullable: true
actions:
  - output: klasse
    value:
      operation: IF
      cases:
        - when:
            operation: GREATER_THAN
            subject: $huur
            value: 500
          then: hoog
      default:
        operation: IF
        cases:
          - when:
              operation: GREATER_THAN
              subject: $huur
              value: 100
            then: laag
        default: null
"#;
        assert_clean(branch);
        // `default: null` deserializes to no default at all, so the nested IF
        // is one without default: N3 reports it, with the same remedy.
        assert_only(
            &branch.replace("    nullable: true\n", ""),
            Rule::N3,
            "IF without default (or with `default: null`)",
        );
        // `then: null` is a literal null in a branch.
        assert_only(
            &branch
                .replace("    nullable: true\n", "")
                .replace("then: hoog", "then: null")
                .replace("default: null", "default: laag"),
            Rule::N2,
            "literal null",
        );
    }

    #[test]
    fn n2_null_literal_as_an_operand_or_a_definition_is_an_error() {
        let operand = r#"
input:
  - name: huur
    type: amount
    source: {}
output:
  - name: totaal
    type: amount
actions:
  - output: totaal
    operation: ADD
    values:
      - $huur
      - null
"#;
        assert_only(operand, Rule::N2, "literal null");
        let definition = r#"
$id: t
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      definitions:
        GRENS: null
      execution:
        output:
          - name: x
            type: number
        actions:
          - output: x
            value: 1
"#;
        let findings = check_law_alone(&ArticleBasedLaw::from_yaml_str(definition).unwrap());
        assert_eq!(rules(&findings), vec![Rule::N2], "{findings:#?}");
        assert!(findings[0].message.contains("definition 'GRENS' is null"));
        assert_eq!(findings[0].location.to_string(), "definition 'GRENS'");
    }

    #[test]
    fn n2_null_inside_a_container_literal_is_a_value() {
        // An array holding an absence is a value (RFC-036 compares containers
        // element by element): a LIST item, a member of IN's list or the body
        // of a FOREACH without combine may be null, whatever the output
        // declares. With a combine the body is calculated with, and the null
        // is an operand.
        let base = r#"
input:
  - name: kinderen
    type: array
    source: {}
output:
  - name: data
    type: array
actions:
  - output: data
"#;
        assert_clean(&format!(
            "{base}    value:\n      operation: LIST\n      items:\n        - null\n        - 1\n"
        ));
        // `IN $x [null, 650]` is a membership test for absence.
        assert_clean(
            &format!(
                "{base}    operation: IN\n    subject: $huur\n    values:\n      - 650\n      - null\n"
            )
            .replace("name: kinderen\n    type: array", "name: huur\n    type: amount\n    nullable: true")
            .replace("type: array\nactions", "type: boolean\nactions"),
        );
        assert_clean(&format!(
            "{base}    value:\n      operation: FOREACH\n      collection: $kinderen\n      as: k\n      body: null\n"
        ));
        assert_only(
            &format!(
                "{base}    value:\n      operation: FOREACH\n      collection: $kinderen\n      as: k\n      body: null\n      combine: ADD\n"
            )
            .replace("type: array\nactions", "type: number\nactions"),
            Rule::N2,
            "literal null",
        );
    }

    // -- N3 -----------------------------------------------------------------

    const N3_LAW: &str = r#"
input:
  - name: huur
    type: amount
    source: {}
output:
  - name: klasse
    type: string
actions:
  - output: klasse
    value:
      operation: IF
      cases:
        - when:
            operation: GREATER_THAN
            subject: $huur
            value: 500
          then: hoog
"#;

    #[test]
    fn n3_if_without_default_needs_a_nullable_output() {
        assert_only(N3_LAW, Rule::N3, "may yield null; add a default");
        assert_clean(&N3_LAW.replace("type: string\n", "type: string\n    nullable: true\n"));
        assert_clean(&N3_LAW.replace("then: hoog\n", "then: hoog\n      default: laag\n"));
        // A final `when: true` is a default written differently.
        assert_clean(&N3_LAW.replace(
            "then: hoog\n",
            "then: hoog\n        - when: true\n          then: laag\n",
        ));
    }

    #[test]
    fn n3_if_without_default_nested_in_an_operation_is_an_error_even_for_a_nullable_output() {
        let nested = N3_LAW
            .replace("type: string\n", "type: string\n    nullable: true\n")
            .replace(
                "    value:\n      operation: IF\n",
                "    operation: ADD\n    values:\n     - 1\n     - operation: IF\n",
            )
            .replace("      cases:\n        - when:\n            operation: GREATER_THAN\n            subject: $huur\n            value: 500\n          then: hoog\n",
                     "       cases:\n         - when:\n             operation: GREATER_THAN\n             subject: $huur\n             value: 500\n           then: 5\n");
        let findings = check(&nested);
        assert!(
            rules(&findings).contains(&Rule::N3),
            "expected N3 in {findings:#?}"
        );
    }

    // -- N4 -----------------------------------------------------------------

    /// The nullable rent, used in `ADD` under the given guard expression
    /// (`{guard}` is substituted into the IF's `when`).
    fn n4_law(actions: &str) -> String {
        format!(
            r#"
input:
  - name: huur
    type: amount
    nullable: true
    source: {{}}
  - name: partner
    type: object
    nullable: true
    source: {{}}
output:
  - name: uitkomst
    type: amount
actions:
{actions}"#
        )
    }

    #[test]
    fn n4_nullable_operand_without_a_guard_is_an_error() {
        let unguarded = n4_law(
            "  - output: uitkomst\n    operation: ADD\n    values:\n      - $huur\n      - 0\n",
        );
        let finding = assert_only(
            &unguarded,
            Rule::N4,
            "'huur' may be absent and is used in ADD",
        );
        assert_eq!(finding.location.to_string(), "output 'uitkomst'");
        // A property of a nullable record may be absent too (a field of no
        // record is no record).
        let property = n4_law(
            "  - output: uitkomst\n    operation: ADD\n    values:\n      - $partner.inkomen\n      - 100\n",
        );
        assert_only(&property, Rule::N4, "'partner.inkomen' may be absent");
        // Every operand position that needs a present value.
        for (op, body) in [
            (
                "GREATER_THAN",
                "    operation: GREATER_THAN\n    subject: $huur\n    value: 100\n",
            ),
            ("NOT", "    operation: NOT\n    value: $huur\n"),
            (
                "AND",
                "    operation: AND\n    conditions:\n      - true\n      - $huur\n",
            ),
            (
                "ROUND",
                "    operation: ROUND\n    value: $huur\n    precision: 0\n",
            ),
            (
                "IF condition",
                "    value:\n      operation: IF\n      cases:\n        - when: $huur\n          then: 1\n      default: 2\n",
            ),
            (
                "AGE",
                "    value:\n      operation: AGE\n      date_of_birth: $huur\n      reference_date: $referencedate\n",
            ),
        ] {
            let yaml = n4_law(&format!("  - output: uitkomst\n{body}"));
            let findings = check(&yaml);
            assert!(
                findings
                    .iter()
                    .any(|f| f.rule == Rule::N4 && f.message.contains(op)),
                "{op}: {findings:#?}"
            );
        }
        // A FOREACH over a nullable collection is not in the list: a null
        // collection iterates nothing (RFC-036).
        assert_clean(&n4_law(
            "  - output: uitkomst\n    value:\n      operation: FOREACH\n      collection: $partner\n      as: x\n      body: 1\n      combine: ADD\n",
        ));
    }

    #[test]
    fn n4_assigning_a_nullable_value_to_a_non_nullable_output_is_an_error() {
        // The bare pass-through `value: $huur` would make `uitkomst` null at
        // run time (NullOutput); the checker refuses it where it is written.
        let finding = assert_only(
            &n4_law("  - output: uitkomst\n    value: $huur\n"),
            Rule::N4,
            "'huur' may be absent and is assigned to 'uitkomst', which is never absent",
        );
        assert_eq!(finding.location.to_string(), "output 'uitkomst'");
        // The same through a branch of the output's IF, guarded or not.
        let branch = |when: &str| {
            n4_law(&format!(
                "  - output: uitkomst\n    value:\n      operation: IF\n      cases:\n        - when:\n{when}          then: $huur\n      default: 0\n"
            ))
        };
        assert_only(
            &branch(
                "            operation: GREATER_THAN\n            subject: 1\n            value: 0\n",
            ),
            Rule::N4,
            "is assigned to 'uitkomst'",
        );
        assert_clean(&branch(
            "            operation: NOT\n            value:\n              operation: EQUALS\n              subject: $huur\n              value: null\n",
        ));
        assert_only(
            &branch(
                "            operation: EQUALS\n            subject: $huur\n            value: null\n",
            ),
            Rule::N4,
            "'huur' is absent on this path",
        );
        // To a nullable output the pass-through is fine, and a property of a
        // record makes no claim.
        assert_clean(&n4_law("  - output: uitkomst\n    value: $huur\n").replace(
            "type: amount\nactions",
            "type: amount\n    nullable: true\nactions",
        ));
        assert_clean(&n4_law(
            "  - output: uitkomst\n    value:\n      operation: IF\n      cases:\n        - when:\n            operation: NOT\n            value:\n              operation: EQUALS\n              subject: $partner\n              value: null\n          then: $partner.inkomen\n      default: 0\n",
        ));
    }

    #[test]
    fn n4_flow_e_the_fact_reaches_a_decision_declared_before_the_absence_test() {
        // The engine runs an action after the outputs it reads, so the fact
        // of `heeft_huur` reaches `uitkomst` also where the file declares the
        // decision first.
        let law = n4_law(
            r#"  - output: uitkomst
    value:
      operation: IF
      cases:
        - when: $heeft_huur
          then:
            operation: ADD
            values:
              - $huur
              - 0
      default: 0
  - output: heeft_huur
    operation: NOT
    value:
      operation: EQUALS
      subject: $huur
      value: null
"#,
        )
        .replace(
            "output:\n  - name: uitkomst",
            "output:\n  - name: heeft_huur\n    type: boolean\n  - name: uitkomst",
        );
        assert_clean(&law);
    }

    #[test]
    fn n4_flow_e_a_boolean_output_that_is_an_absence_test_carries_its_facts() {
        // The corpus idiom: `heeft_huur = NOT(EQUALS $huur null)`, then a
        // decision on `$heeft_huur`. The output carries the fact into every
        // condition that references it, also negated and inside AND.
        let idiom = |decision: &str| {
            n4_law(&format!(
                r#"  - output: heeft_huur
    operation: NOT
    value:
      operation: EQUALS
      subject: $huur
      value: null
  - output: uitkomst
    value:
{decision}"#
            ))
            .replace(
                "output:\n  - name: uitkomst",
                "output:\n  - name: heeft_huur\n    type: boolean\n  - name: uitkomst",
            )
        };
        assert_clean(&idiom(
            "      operation: IF\n      cases:\n        - when: $heeft_huur\n          then:\n            operation: ADD\n            values:\n              - $huur\n              - 0\n      default: 0\n",
        ));
        assert_clean(&idiom(
            "      operation: IF\n      cases:\n        - when:\n            operation: NOT\n            value: $heeft_huur\n          then: 0\n      default:\n        operation: ADD\n        values:\n          - $huur\n          - 0\n",
        ));
        assert_clean(&idiom(
            "      operation: IF\n      cases:\n        - when:\n            operation: AND\n            conditions:\n              - $heeft_huur\n              - operation: GREATER_THAN\n                subject: $huur\n                value: 500\n          then: $huur\n      default: 0\n",
        ));
        // Where the output says "absent", the variable is absent.
        assert_only(
            &idiom(
                "      operation: IF\n      cases:\n        - when: $heeft_huur\n          then: 0\n      default:\n        operation: ADD\n        values:\n          - $huur\n          - 0\n",
            ),
            Rule::N4,
            "'huur' is absent on this path",
        );
        // A boolean output that is not an absence test carries nothing, and
        // an output assigned twice is ambiguous and carries nothing either.
        assert_only(
            &idiom(
                "      operation: IF\n      cases:\n        - when: $heeft_huur\n          then:\n            operation: ADD\n            values:\n              - $huur\n              - 0\n      default: 0\n",
            )
            .replace(
                "    operation: NOT\n    value:\n      operation: EQUALS\n      subject: $huur\n      value: null\n",
                "    operation: EQUALS\n    subject: $huur\n    value: 650\n",
            ),
            Rule::N4,
            "'huur' may be absent and is used in ADD",
        );
        assert_only(
            &idiom(
                "      operation: IF\n      cases:\n        - when: $heeft_huur\n          then:\n            operation: ADD\n            values:\n              - $huur\n              - 0\n      default: 0\n",
            )
            .replace(
                "  - output: uitkomst\n",
                "  - output: heeft_huur\n    value: true\n  - output: uitkomst\n",
            ),
            Rule::N4,
            "'huur' may be absent and is used in ADD",
        );
    }

    #[test]
    fn n4_flow_f_a_foreach_filter_guards_its_body() {
        // The body runs only for the elements the filter let through, so a
        // guard on an outer variable in the filter holds in the body.
        let law = n4_law(
            r#"  - output: uitkomst
    value:
      operation: FOREACH
      collection: $kinderen
      as: kind
      filter:
        operation: NOT
        value:
          operation: EQUALS
          subject: $huur
          value: null
      body:
        operation: ADD
        values:
          - $huur
          - $kind.bedrag
      combine: ADD
"#,
        )
        .replace(
            "  - name: partner\n",
            "  - name: kinderen\n    type: array\n    source: {}\n  - name: partner\n",
        );
        assert_clean(&law);
        // Without the filter the body is unguarded.
        let unguarded = law.replace(
            "      filter:\n        operation: NOT\n        value:\n          operation: EQUALS\n          subject: $huur\n          value: null\n",
            "",
        );
        assert!(unguarded != law);
        assert_only(
            &unguarded,
            Rule::N4,
            "'huur' may be absent and is used in ADD",
        );
    }

    #[test]
    fn a_foreach_without_as_makes_no_claim_about_a_bare_name_in_its_body() {
        // Without `as`, an object element binds its fields under their own
        // names, so `$huur` in the body may be the element's field rather
        // than the declared input, and the checker claims nothing. With
        // `as`, only that name is bound (RFC-049), and `$huur` is the input.
        let with_as = n4_law(
            r#"  - output: uitkomst
    value:
      operation: FOREACH
      collection: $kinderen
      as: kind
      body:
        operation: ADD
        values:
          - $huur
          - $kind.bedrag
      combine: ADD
"#,
        )
        .replace(
            "  - name: partner\n",
            "  - name: kinderen\n    type: array\n    source: {}\n  - name: partner\n",
        );
        assert_only(
            &with_as,
            Rule::N4,
            "'huur' may be absent and is used in ADD",
        );
        let without_as = with_as
            .replace("      as: kind\n", "")
            .replace("$kind.bedrag", "$item.bedrag");
        assert!(without_as != with_as);
        assert_clean(&without_as);
        // The claim comes back in a nested FOREACH with `as`: its body runs in
        // a scope of its own, where the outer element's fields are not bound.
        let nested = n4_law(
            r#"  - output: uitkomst
    value:
      operation: FOREACH
      collection: $kinderen
      body:
        operation: FOREACH
        collection: $item.leden
        as: lid
        body:
          operation: ADD
          values:
            - $huur
            - $lid.bedrag
        combine: ADD
      combine: ADD
"#,
        )
        .replace(
            "  - name: partner\n",
            "  - name: kinderen\n    type: array\n    source: {}\n  - name: partner\n",
        );
        assert_only(&nested, Rule::N4, "'huur' may be absent and is used in ADD");
    }

    #[test]
    fn n4_flow_g_a_present_field_implies_a_present_record() {
        // A field of no record is no record (RFC-036), so a guard on
        // `$partner.a` establishes `partner`, and thereby `partner.b`.
        assert_clean(&n4_law(
            r#"  - output: uitkomst
    value:
      operation: IF
      cases:
        - when:
            operation: NOT
            value:
              operation: EQUALS
              subject: $partner.inkomen
              value: null
          then:
            operation: ADD
            values:
              - $partner.vermogen
              - 100
      default: 0
"#,
        ));
        // The converse does not hold: an absent field says nothing about the
        // record, and the record's other field may still be absent.
        assert_only(
            &n4_law(
                r#"  - output: uitkomst
    value:
      operation: IF
      cases:
        - when:
            operation: EQUALS
            subject: $partner.inkomen
            value: null
          then:
            operation: ADD
            values:
              - $partner.vermogen
              - 100
      default: 0
"#,
            ),
            Rule::N4,
            "'partner.vermogen' may be absent",
        );
        // And a field of a record established absent is absent.
        assert_only(
            &n4_law(
                r#"  - output: uitkomst
    value:
      operation: IF
      cases:
        - when:
            operation: EQUALS
            subject: $partner
            value: null
          then:
            operation: ADD
            values:
              - $partner.vermogen
              - 100
      default: 0
"#,
            ),
            Rule::N4,
            "'partner.vermogen' is absent on this path",
        );
    }

    #[test]
    fn n1_a_redundant_test_inside_its_own_guard_says_so() {
        let finding = assert_only(
            &n4_law(
                r#"  - output: uitkomst
    value:
      operation: IF
      cases:
        - when:
            operation: NOT
            value:
              operation: EQUALS
              subject: $huur
              value: null
          then:
            operation: IF
            cases:
              - when:
                  operation: EQUALS
                  subject: $huur
                  value: null
                then: 1
            default: 2
      default: 0
"#,
            ),
            Rule::N1,
            "'huur' is already established present on this path",
        );
        assert!(finding.message.contains("the test is redundant"));
    }

    #[test]
    fn identical_findings_are_reported_once() {
        let findings = check(
            r#"
input:
  - name: naam
    type: string
    source: {}
output:
  - name: x
    type: number
actions:
  - output: x
    operation: MULTIPLY
    values:
      - $naam
      - $naam
"#,
        );
        assert_eq!(rules(&findings), vec![Rule::T6], "{findings:#?}");
    }

    #[test]
    fn n4_flow_a_then_of_not_equals_null_sees_the_variable_present() {
        assert_clean(&n4_law(
            r#"  - output: uitkomst
    value:
      operation: IF
      cases:
        - when:
            operation: NOT
            value:
              operation: EQUALS
              subject: $huur
              value: null
          then:
            operation: ADD
            values:
              - $huur
              - 0
      default: 0
"#,
        ));
        assert_clean(&n4_law(
            r#"  - output: uitkomst
    value:
      operation: IF
      cases:
        - when:
            operation: NOT_NULL
            subject: $huur
          then:
            operation: ADD
            values:
              - $huur
              - 0
      default: 0
"#,
        ));
    }

    #[test]
    fn n4_flow_b_cases_after_equals_null_and_the_default_see_the_variable_present() {
        assert_clean(&n4_law(
            r#"  - output: uitkomst
    value:
      operation: IF
      cases:
        - when:
            operation: EQUALS
            subject: $huur
            value: null
          then: 0
        - when:
            operation: GREATER_THAN
            subject: $huur
            value: 500
          then: $huur
      default:
        operation: ADD
        values:
          - $huur
          - 0
"#,
        ));
        assert_clean(&n4_law(
            r#"  - output: uitkomst
    value:
      operation: IF
      cases:
        - when:
            operation: IS_NULL
            subject: $huur
          then: 0
      default:
        operation: ADD
        values:
          - $huur
          - 0
"#,
        ));
    }

    #[test]
    fn n4_flow_c_the_then_of_equals_null_sees_the_variable_absent() {
        assert_only(
            &n4_law(
                r#"  - output: uitkomst
    value:
      operation: IF
      cases:
        - when:
            operation: EQUALS
            subject: $huur
            value: null
          then:
            operation: ADD
            values:
              - $huur
              - 0
      default: 0
"#,
            ),
            Rule::N4,
            "'huur' is absent on this path",
        );
    }

    #[test]
    fn n4_flow_d_and_after_a_guard_and_or_after_an_absence_test_see_the_variable_present() {
        let law = n4_law(
            r#"  - output: uitkomst
    value:
      operation: IF
      cases:
        - when:
            operation: AND
            conditions:
              - operation: NOT
                value:
                  operation: EQUALS
                  subject: $huur
                  value: null
              - operation: GREATER_THAN
                subject: $huur
                value: 500
          then: 1
      default: 0
"#,
        )
        .replace("type: amount\nactions", "type: number\nactions");
        assert_clean(&law);
        let or = law.replace(
            "operation: AND\n            conditions:\n              - operation: NOT\n                value:\n                  operation: EQUALS\n                  subject: $huur\n                  value: null\n",
            "operation: OR\n            conditions:\n              - operation: EQUALS\n                subject: $huur\n                value: null\n",
        );
        assert!(or.contains("operation: OR"), "{or}");
        assert_clean(&or);
        // The order matters: a guard after the comparison protects nothing.
        let reversed = law.replace(
            "              - operation: NOT\n                value:\n                  operation: EQUALS\n                  subject: $huur\n                  value: null\n              - operation: GREATER_THAN\n                subject: $huur\n                value: 500\n",
            "              - operation: GREATER_THAN\n                subject: $huur\n                value: 500\n              - operation: NOT\n                value:\n                  operation: EQUALS\n                  subject: $huur\n                  value: null\n",
        );
        assert!(reversed != law);
        assert_only(
            &reversed,
            Rule::N4,
            "'huur' may be absent and is used in GREATER_THAN",
        );
    }

    #[test]
    fn n4_passing_a_nullable_value_on_is_fine() {
        // Into EQUALS or IN on either side (both are structural on an
        // absence), as a cross-law parameter, or straight through to a
        // nullable output.
        assert_clean(
            &n4_law(
                r#"  - output: uitkomst
    value:
      operation: IF
      cases:
        - when:
            operation: EQUALS
            subject: $huur
            value: 650
          then: 1
        - when:
            operation: IN
            subject: 650
            values:
              - $huur
          then: 2
        - when:
            operation: IN
            subject: $huur
            values:
              - 650
              - 700
          then: 3
      default: $huur
"#,
            )
            .replace(
                "type: amount\nactions",
                "type: amount\n    nullable: true\nactions",
            ),
        );
    }

    // -- N5 -----------------------------------------------------------------

    #[test]
    fn n5_a_nullable_output_of_another_law_needs_a_nullable_input() {
        let bron = law(
            "bron",
            r#"
output:
  - name: rendementsgrondslag
    type: amount
    nullable: true
actions:
  - output: rendementsgrondslag
    value: null
"#,
        );
        let afnemer = r#"
input:
  - name: vermogen
    type: amount
    source:
      regulation: bron
      output: rendementsgrondslag
output:
  - name: x
    type: amount
actions:
  - output: x
    value: 1
"#;
        let lookup = |id: &str| (id == "bron").then_some(&bron);
        let strict = law("afnemer", afnemer);
        let findings = check_law(&strict, &lookup);
        assert_eq!(rules(&findings), vec![Rule::N5], "{findings:#?}");
        assert!(
            findings[0]
                .message
                .contains("'vermogen' takes 'rendementsgrondslag' from bron, which may be null"),
            "{}",
            findings[0].message
        );
        assert_eq!(findings[0].location.to_string(), "input 'vermogen'");
        // Declared nullable: fine. Target not available: silent.
        let nullable = law(
            "afnemer",
            &afnemer.replace(
                "type: amount\n    source",
                "type: amount\n    nullable: true\n    source",
            ),
        );
        assert!(check_law(&nullable, &lookup).is_empty());
        assert!(check_law_alone(&strict).is_empty());
    }

    #[test]
    fn n5_a_skipped_call_on_a_nullable_key_needs_a_nullable_input() {
        let bron = law(
            "bron",
            r#"
parameters:
  - name: bsn
    type: string
    required: true
output:
  - name: geboortejaar
    type: number
actions:
  - output: geboortejaar
    value: 1980
"#,
        );
        let afnemer = r#"
input:
  - name: partner_bsn
    type: string
    nullable: true
    source: {}
  - name: partner_geboortejaar
    type: number
    source:
      regulation: bron
      output: geboortejaar
      parameters:
        bsn: $partner_bsn
output:
  - name: x
    type: number
actions:
  - output: x
    value: 1
"#;
        let lookup = |id: &str| (id == "bron").then_some(&bron);
        let afnemer = law("afnemer", afnemer);
        let findings = check_law(&afnemer, &lookup);
        assert_eq!(rules(&findings), vec![Rule::N5], "{findings:#?}");
        assert!(
            findings[0]
                .message
                .contains("'partner_geboortejaar' is null when 'partner_bsn' is null"),
            "{}",
            findings[0].message
        );
        // An optional parameter is passed through, not skipped on.
        let optional_bron = law(
            "bron",
            r#"
parameters:
  - name: bsn
    type: string
    required: false
    nullable: true
output:
  - name: geboortejaar
    type: number
actions:
  - output: geboortejaar
    value: 1980
"#,
        );
        let lookup = |id: &str| (id == "bron").then_some(&optional_bron);
        assert!(check_law(&afnemer, &lookup).is_empty());
        // A required parameter the target declares nullable is not skipped
        // on: the target said it can decide on nobody, and is run.
        let nullable_bron = law(
            "bron",
            r#"
parameters:
  - name: bsn
    type: string
    required: true
    nullable: true
output:
  - name: geboortejaar
    type: number
actions:
  - output: geboortejaar
    value: 1980
"#,
        );
        let lookup = |id: &str| (id == "bron").then_some(&nullable_bron);
        assert!(check_law(&afnemer, &lookup).is_empty());
        // A parameter the target does not declare at all is required.
        let undeclared_bron = law(
            "bron",
            r#"
output:
  - name: geboortejaar
    type: number
actions:
  - output: geboortejaar
    value: 1980
"#,
        );
        let lookup = |id: &str| (id == "bron").then_some(&undeclared_bron);
        assert_eq!(rules(&check_law(&afnemer, &lookup)), vec![Rule::N5]);
    }

    #[test]
    fn n5_a_property_path_argument_is_null_when_its_record_is() {
        let bron = law(
            "bron",
            r#"
parameters:
  - name: bsn
    type: string
    required: true
output:
  - name: geboortejaar
    type: number
actions:
  - output: geboortejaar
    value: 1980
"#,
        );
        let afnemer = law(
            "afnemer",
            r#"
input:
  - name: partner
    type: object
    nullable: true
    source: {}
  - name: partner_geboortejaar
    type: number
    source:
      regulation: bron
      output: geboortejaar
      parameters:
        bsn: $partner.bsn
output:
  - name: x
    type: number
actions:
  - output: x
    value: 1
"#,
        );
        let lookup = |id: &str| (id == "bron").then_some(&bron);
        let findings = check_law(&afnemer, &lookup);
        assert_eq!(rules(&findings), vec![Rule::N5], "{findings:#?}");
        assert!(
            findings[0].message.contains(
                "'partner_geboortejaar' is null when 'partner' is null (and so is 'partner.bsn')"
            ),
            "{}",
            findings[0].message
        );
        // A field of a record that is never absent: no claim about the field.
        let strict = law(
            "afnemer",
            r#"
input:
  - name: partner
    type: object
    source: {}
  - name: partner_geboortejaar
    type: number
    source:
      regulation: bron
      output: geboortejaar
      parameters:
        bsn: $partner.bsn
output:
  - name: x
    type: number
actions:
  - output: x
    value: 1
"#,
        );
        assert!(check_law(&strict, &lookup).is_empty());
    }

    #[test]
    fn n5_an_implementation_of_a_required_term_without_default_may_not_be_nullable() {
        let delegating = |term: &str| {
            ArticleBasedLaw::from_yaml_str(&format!(
                r#"
$id: wet
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '4'
    text: t
    machine_readable:
      open_terms:
        - id: premie
          type: number
{term}
      execution:
        output:
          - name: premie
            type: number
        actions:
          - output: premie
            value: $premie
"#
            ))
            .unwrap()
        };
        let implementing = ArticleBasedLaw::from_yaml_str(
            r#"
$id: regeling
regulatory_layer: MINISTERIELE_REGELING
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      implements:
        - law: wet
          article: '4'
          open_term: premie
      execution:
        parameters:
          - name: soort
            type: string
            required: true
        output:
          - name: premie
            type: number
            nullable: true
        actions:
          - output: premie
            value:
              operation: IF
              cases:
                - when:
                    operation: EQUALS
                    subject: $soort
                    value: basis
                  then: 1928
"#,
        )
        .unwrap();
        // Required, no default: the implementation's null would be the term's
        // value, and the delegating law reads the term as never absent.
        let required = delegating("          required: true");
        let lookup = |id: &str| (id == "wet").then_some(&required);
        let findings = check_law(&implementing, &lookup);
        assert_eq!(rules(&findings), vec![Rule::N5], "{findings:#?}");
        assert_eq!(findings[0].location.to_string(), "output 'premie'");
        assert!(
            findings[0]
                .message
                .contains("'premie' implements the required term 'premie' of wet article 4"),
            "{}",
            findings[0].message
        );
        // With a default the silent implementation falls back to it; an
        // optional term without default is nullable itself; the delegating
        // law not in view: silent.
        let with_default = delegating(
            "          required: true\n          default:\n            actions:\n              - output: premie\n                value: 100",
        );
        let lookup = |id: &str| (id == "wet").then_some(&with_default);
        assert!(check_law(&implementing, &lookup).is_empty());
        let optional = delegating("          required: false");
        let lookup = |id: &str| (id == "wet").then_some(&optional);
        assert!(check_law(&implementing, &lookup).is_empty());
        assert!(check_law_alone(&implementing).is_empty());
    }

    // -- mutation exposure ------------------------------------------------------

    #[test]
    fn referencedate_fields_are_typed() {
        let base = r#"
input:
  - name: aantal
    type: number
    source: {}
output:
  - name: x
    type: boolean
actions:
  - output: x
"#;
        // `.year`, `.month`, `.day` are numbers: they add up and compare with
        // a number.
        assert_clean(
            &format!("{base}    operation: ADD\n    values:\n      - $referencedate.year\n      - $referencedate.month\n      - $referencedate.day\n      - $aantal\n")
                .replace("type: boolean\nactions", "type: number\nactions"),
        );
        assert_only(
            &format!(
                "{base}    operation: EQUALS\n    subject: $referencedate.year\n    value: aap\n"
            ),
            Rule::T6,
            "EQUALS is not defined for (number, string): 'referencedate.year' is a number, \
             the literal 'aap' is a string",
        );
        // `.iso` is a date (RFC-055), and orders against a date.
        assert_only(
            &format!(
                "{base}    operation: GREATER_THAN\n    subject: $referencedate.iso\n    value: 2025\n"
            ),
            Rule::T6,
            "GREATER_THAN is not defined for (date, number): 'referencedate.iso' is a date, \
             the literal is a number",
        );
        assert_clean(&format!(
            "{base}    operation: GREATER_THAN\n    subject: $referencedate.iso\n    value: '2025-01-01'\n"
        ));
        // An unknown field of the reference date: no claim.
        assert_clean(&format!(
            "{base}    operation: EQUALS\n    subject: $referencedate.week\n    value: aap\n"
        ));
    }

    #[test]
    fn an_if_has_the_type_its_outcomes_agree_on() {
        let base = r#"
input:
  - name: aantal
    type: number
    source: {}
output:
  - name: x
    type: number
actions:
  - output: x
    operation: ADD
    values:
      - 1
      - operation: IF
        cases:
          - when:
              operation: GREATER_THAN
              subject: $aantal
              value: 5
            then: aap
        default: DEFAULT
"#;
        // Agreeing outcomes type the IF: a string added to a number matches
        // no row of ADD.
        assert_only(
            &base.replace("default: DEFAULT", "default: noot"),
            Rule::T6,
            "ADD is not defined for (number, string): the literal is a number, the IF is a string",
        );
        // Outcomes of two types are reported at the IF, which then has no
        // type, so the ADD around it makes no second claim.
        assert_only(
            &base.replace("default: DEFAULT", "default: 2"),
            Rule::T6,
            "IF is not defined for (string, number): the literal 'aap' is a string, the literal \
             is a number",
        );
        // An outcome whose type is not known takes no part.
        assert_only(
            &base.replace("default: DEFAULT", "default: $aantal.deel"),
            Rule::T6,
            "ADD is not defined for (number, string)",
        );
    }

    #[test]
    fn only_a_final_when_true_makes_an_if_exhaustive() {
        assert_only(
            &N3_LAW.replace(
                "      cases:\n        - when:\n            operation: GREATER_THAN\n            subject: $huur\n            value: 500\n          then: hoog\n",
                "      cases:\n        - when: true\n          then: laag\n        - when:\n            operation: GREATER_THAN\n            subject: $huur\n            value: 500\n          then: hoog\n",
            ),
            Rule::N3,
            "may yield null",
        );
    }

    #[test]
    fn a_sum_of_amounts_is_an_amount_and_one_of_numbers_a_number() {
        let base = r#"
input:
  - name: aantal
    type: number
    source: {}
  - name: bedrag
    type: amount
    source: {}
output:
  - name: x
    type: boolean
actions:
  - output: x
    operation: EQUALS
    subject:
      operation: ADD
      values:
        - $bedrag
        - $bedrag
    value: aap
"#;
        assert_only(
            base,
            Rule::T6,
            "EQUALS is not defined for (number, string): the ADD is an amount",
        );
        // Two numbers stay a number.
        assert_only(
            &base.replace("        - $bedrag\n", "        - $aantal\n"),
            Rule::T6,
            "the ADD is a number",
        );
    }

    #[test]
    fn an_open_term_with_an_empty_default_has_no_default() {
        // `default: {}` resolves to null in the engine ("using empty default"),
        // so the optional term is nullable and may be tested for absence.
        for default in [
            "          default: {}",
            "          default:\n            actions: []",
        ] {
            let yaml = format!(
                r#"
$id: bw
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '42'
    text: t
    machine_readable:
      open_terms:
        - id: afstand
          type: number
          required: false
{default}
      execution:
        output:
          - name: geen_afstand
            type: boolean
        actions:
          - output: geen_afstand
            value:
              operation: EQUALS
              subject: $afstand
              value: null
"#
            );
            let law = ArticleBasedLaw::from_yaml_str(&yaml).unwrap();
            assert!(check_law_alone(&law).is_empty(), "{default}");
        }
    }

    /// A date and a string as inputs, around one comparison for the output
    /// `x`.
    fn date_and_text(operation: &str, subject: &str, value: &str) -> String {
        format!(
            r#"
input:
  - name: datum
    type: date
    source: {{}}
  - name: tekst
    type: string
    source: {{}}
output:
  - name: x
    type: boolean
actions:
  - output: x
    operation: {operation}
    subject: {subject}
    value: {value}
"#
        )
    }

    #[test]
    fn a_day_written_out_is_a_date_beside_a_date() {
        // Conversion 1 of RFC-055: a string literal in the form YYYY-MM-DD,
        // and a bare definition that holds one, on either side.
        for (operation, subject, value) in [
            ("EQUALS", "'2025-01-01'", "$datum"),
            ("EQUALS", "$datum", "'2025-01-01'"),
            ("GREATER_THAN", "'2025-01-01'", "$datum"),
            ("LESS_THAN", "$datum", "$PEILDATUM"),
            ("EQUALS", "$PEILDATUM", "$referencedate"),
            // An ordering has no row for strings, so a day orders as a date
            // against a value the checker knows nothing about.
            ("LESS_THAN", "$datum.deel", "'2025-01-01'"),
            ("LESS_THAN", "'2025-01-01'", "$PEILDATUM"),
            // `EQUALS` also compares strings, and there a day stays one.
            ("EQUALS", "$tekst", "'2025-01-01'"),
            ("EQUALS", "$tekst", "$PEILDATUM"),
        ] {
            let findings = check_defined(
                "PEILDATUM: '2025-07-01'",
                &date_and_text(operation, subject, value),
            );
            assert!(
                findings.is_empty(),
                "{operation} {subject} {value}: {findings:#?}"
            );
        }
        // A field declared string stays a string.
        assert_only(
            &date_and_text("EQUALS", "$datum", "$tekst"),
            Rule::T6,
            "EQUALS is not defined for (date, string): 'datum' is a date, 'tekst' is a string",
        );
        assert_only(
            &date_and_text("LESS_THAN", "$tekst", "'2025-01-01'"),
            Rule::T6,
            "LESS_THAN is not defined for (string, date): 'tekst' is a string, the literal \
             '2025-01-01' is a date",
        );
        only(
            check_defined(
                "PEILDATUM: '2025-07-01'",
                &date_and_text("LESS_THAN", "$tekst", "$PEILDATUM"),
            ),
            Rule::T6,
            "LESS_THAN is not defined for (string, date): 'tekst' is a string, 'PEILDATUM' is a \
             date",
        );
    }

    #[test]
    fn a_string_written_out_that_is_no_day_is_reported_where_a_date_is_required() {
        for (operation, value) in [
            ("EQUALS", "'2025-02-30'"),
            ("EQUALS", "'2025-1-5'"),
            ("LESS_THAN", "eergisteren"),
        ] {
            let finding = assert_only(
                &date_and_text(operation, "$datum", value),
                Rule::T6,
                "is no day that exists written as YYYY-MM-DD",
            );
            assert!(
                finding
                    .message
                    .starts_with(&format!("{operation} takes a date, and the literal '")),
                "{}",
                finding.message
            );
            assert!(finding.refuses());
        }
        // A definition is written out as well.
        only(
            check_defined(
                "GEEN_DATUM: binnenkort",
                &date_and_text("EQUALS", "$datum", "$GEEN_DATUM"),
            ),
            Rule::T6,
            "EQUALS takes a date, and 'GEEN_DATUM' is no day that exists",
        );
        // Two strings of which one is a day order as dates, so the other is
        // no day; two strings without a day are no operands of an ordering.
        assert_only(
            &date_and_text("LESS_THAN", "'2025-01-01'", "'2025-13-01'"),
            Rule::T6,
            "the literal '2025-13-01' is no day that exists",
        );
        assert_only(
            &date_and_text("LESS_THAN", "aap", "noot"),
            Rule::T6,
            "LESS_THAN is not defined for (string, string)",
        );
    }

    #[test]
    fn a_definition_that_declares_a_type_has_it() {
        let dated = "PEILDATUM:\n  value: '2025-07-01'\n  type: date";
        let against = |definition: &str, value: &str| {
            check_defined(definition, &date_and_text("EQUALS", "$PEILDATUM", value))
        };
        let findings = against(dated, "$referencedate");
        assert!(findings.is_empty(), "{findings:#?}");
        // Declared a date, it is no string any more.
        only(
            against(dated, "$tekst"),
            Rule::T6,
            "EQUALS is not defined for (date, string): 'PEILDATUM' is a date",
        );
        // Declared a date and holding text that is no day.
        let finding = only(
            against("PEILDATUM:\n  value: binnenkort\n  type: date", "$tekst"),
            Rule::T4,
            "definition 'PEILDATUM' is declared date and holds text that is no day",
        );
        assert_eq!(finding.location.to_string(), "definition 'PEILDATUM'");
        assert!(finding.refuses());
        // That finding is the only one: where the definition is used as a
        // date, it makes no second claim.
        let used = check_defined(
            "PEILDATUM:\n  value: binnenkort\n  type: date",
            "output:\n  - name: later\n    type: date\nactions:\n  - output: later\n    value:\n      operation: DATE_ADD\n      date: $PEILDATUM\n      days: 1\n",
        );
        assert_eq!(rules(&used), vec![Rule::T4], "{used:#?}");
        // A number declared an amount is an amount.
        only(
            against("PEILDATUM:\n  value: 100\n  type: amount", "$tekst"),
            Rule::T6,
            "'PEILDATUM' is an amount",
        );
        // A declaration the literal cannot be leaves the literal's type.
        only(
            against("PEILDATUM:\n  value: 100\n  type: string", "$tekst"),
            Rule::T6,
            "'PEILDATUM' is a number",
        );
    }

    #[test]
    fn n5_same_law_reference_is_checked_without_a_lookup() {
        let yaml = r#"
$id: zelf
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      execution:
        output:
          - name: klasse
            type: string
            nullable: true
        actions:
          - output: klasse
            value: null
  - number: '2'
    text: t
    machine_readable:
      execution:
        input:
          - name: klasse
            type: string
            source:
              output: klasse
        output:
          - name: x
            type: number
        actions:
          - output: x
            value: 1
"#;
        let law = ArticleBasedLaw::from_yaml_str(yaml).unwrap();
        let findings = check_law_alone(&law);
        assert_eq!(rules(&findings), vec![Rule::N5], "{findings:#?}");
        assert_eq!(findings[0].article, "2");
    }

    #[test]
    fn a_bare_absence_test_guards_as_well_as_the_negated_one() {
        // The corpus writes the guard as `NOT(EQUALS … null)`, but the four
        // bare forms decide the same thing, and each of them establishes its
        // fact in both directions. `NOT_EQUALS`/`NOT_NULL` hold where the
        // field is present, `EQUALS`/`IS_NULL` where it is absent, so the
        // branch that runs on the holding side is the guarded one for the
        // first pair and the unguarded one for the second.
        let guard = |when: &str, then: &str, default: &str| {
            n4_law(&format!(
                "  - output: uitkomst\n    value:\n      operation: IF\n      cases:\n        - when:\n{when}          then: {then}\n      default: {default}\n"
            ))
        };
        let sum = "\n            operation: ADD\n            values:\n              - $huur\n              - 0";
        let sum_in_default =
            "\n        operation: ADD\n        values:\n          - $huur\n          - 0";
        for present_when_true in [
            "            operation: NOT_EQUALS\n            subject: $huur\n            value: null\n",
            "            operation: NOT_NULL\n            subject: $huur\n",
        ] {
            assert_clean(&guard(present_when_true, sum, "0"));
            // And absent on the other side, which the message names.
            assert_only(
                &guard(present_when_true, "0", sum_in_default),
                Rule::N4,
                "'huur' is absent on this path",
            );
        }
        for absent_when_true in [
            "            operation: EQUALS\n            subject: $huur\n            value: null\n",
            "            operation: IS_NULL\n            subject: $huur\n",
        ] {
            assert_only(
                &guard(absent_when_true, sum, "0"),
                Rule::N4,
                "'huur' is absent on this path",
            );
            assert_clean(&guard(absent_when_true, "0", sum_in_default));
        }
    }

    #[test]
    fn an_absence_test_is_read_from_the_operation_and_not_from_the_text_of_a_literal() {
        // The subject of an absence test only establishes a fact when it is a
        // reference. A plain string that happens to read like a variable name
        // with a character in front of it is a literal: `NOT_NULL('xhuur')`
        // is an N1 about a literal, and it says nothing about 'huur'.
        let findings = check(&n4_law(
            "  - output: uitkomst\n    value:\n      operation: IF\n      cases:\n        - when:\n            operation: NOT_NULL\n            subject: xhuur\n          then:\n            operation: ADD\n            values:\n              - $huur\n              - 0\n      default: 0\n",
        ));
        assert_eq!(rules(&findings), vec![Rule::N1, Rule::N4], "{findings:#?}");
        assert!(
            findings[0]
                .message
                .contains("the literal 'xhuur' is not nullable")
        );
        assert!(findings[1].message.contains("'huur' may be absent"));
    }

    #[test]
    fn an_ordering_of_a_number_and_a_boolean_is_one_finding() {
        let base = r#"
input:
  - name: aantal
    type: number
    source: {}
  - name: vlag
    type: boolean
    source: {}
output:
  - name: x
    type: boolean
actions:
  - output: x
    operation: GREATER_THAN
    subject: $aantal
    value: $vlag
"#;
        assert_only(
            base,
            Rule::T6,
            "GREATER_THAN is not defined for (number, boolean): 'aantal' is a number, 'vlag' is \
             a boolean",
        );
    }

    #[test]
    fn an_if_without_default_whose_branch_is_unknown_still_may_be_absent() {
        // The missing default is what makes the IF absent, and a branch the
        // checker knows nothing about cannot take that away: "unknown" only
        // weakens a claim of presence, never a claim of absence.
        let base = r#"
input:
  - name: bedragen
    type: array
    source: {}
output:
  - name: totaal
    type: number
actions:
  - output: totaal
    operation: ADD
    values:
      - operation: IF
        cases:
          - when:
              operation: EQUALS
              subject: 1
              value: 1
            then:
              operation: FOREACH
              collection: $bedragen
              as: b
              body: $b
              combine: MIN
      - 1
"#;
        let findings = check(base);
        assert_eq!(rules(&findings), vec![Rule::N3, Rule::N4], "{findings:#?}");
        assert!(findings[1].message.contains("the IF"));
        assert!(
            findings[1]
                .message
                .contains("may be absent and is used in ADD")
        );
    }

    #[test]
    fn a_foreach_binding_shadows_an_output_of_the_same_name_and_its_facts() {
        // `heeft_huur` is a boolean output that is an absence test, so a
        // condition on `$heeft_huur` normally guards `$huur`. Inside a FOREACH
        // that binds the same name, `$heeft_huur` is the element, and the
        // element says nothing about 'huur'.
        let foreach = |as_name: &str| {
            n4_law(&format!(
                r#"  - output: heeft_huur
    operation: NOT_NULL
    subject: $huur
  - output: uitkomst
    value:
      operation: FOREACH
      collection: $lijst
      as: {as_name}
      filter: $heeft_huur
      body:
        operation: ADD
        values:
          - $huur
          - 0
      combine: ADD
"#
            ))
            .replace(
                "output:\n  - name: uitkomst",
                "output:\n  - name: heeft_huur\n    type: boolean\n  - name: uitkomst",
            )
            .replace(
                "  - name: partner",
                "  - name: lijst\n    type: array\n    source: {}\n  - name: partner",
            )
        };
        // Bound under another name, the output is itself and guards the body.
        assert_clean(&foreach("k"));
        // Bound under its own name, it is the element: no guard, so the body
        // calculates with a value that may be absent.
        assert_only(&foreach("heeft_huur"), Rule::N4, "'huur' may be absent");
    }

    #[test]
    fn an_output_assigned_twice_carries_no_facts_even_when_both_are_absence_tests() {
        // Which of the two assignments a later condition decides on is not
        // something the checker can see, so the second one drops the facts
        // rather than replacing them, also when it tests the same field.
        let twice = n4_law(
            r#"  - output: heeft_huur
    operation: NOT_NULL
    subject: $huur
  - output: heeft_huur
    operation: NOT_NULL
    subject: $huur
  - output: uitkomst
    value:
      operation: IF
      cases:
        - when: $heeft_huur
          then:
            operation: ADD
            values:
              - $huur
              - 0
      default: 0
"#,
        )
        .replace(
            "output:\n  - name: uitkomst",
            "output:\n  - name: heeft_huur\n    type: boolean\n  - name: uitkomst",
        );
        assert_only(&twice, Rule::N4, "'huur' may be absent and is used in ADD");
    }

    #[test]
    fn an_output_that_establishes_a_fact_in_one_direction_only_still_carries_it() {
        // `AND` learns from its conditions only where it holds, so this output
        // knows 'huur' is present when it is true and nothing when it is
        // false. Half a Derived is a Derived: the true side guards the branch
        // that runs on it.
        let idiom = n4_law(
            r#"  - output: hoge_huur
    operation: AND
    conditions:
      - operation: NOT_NULL
        subject: $huur
      - true
  - output: uitkomst
    value:
      operation: IF
      cases:
        - when: $hoge_huur
          then:
            operation: ADD
            values:
              - $huur
              - 0
      default: 0
"#,
        )
        .replace(
            "output:\n  - name: uitkomst",
            "output:\n  - name: hoge_huur\n    type: boolean\n  - name: uitkomst",
        );
        assert_clean(&idiom);
    }

    #[test]
    fn a_name_declared_twice_is_nullable_when_either_declaration_says_so() {
        // An input that the article also declares as an output: the two
        // declarations meet in one symbol, and the absence the one admits is
        // not talked away by the other. Testing it for absence is therefore
        // no N1.
        let both = r#"
input:
  - name: huur
    type: amount
    source: {}
output:
  - name: huur
    type: amount
    nullable: true
  - name: geen_huur
    type: boolean
actions:
  - output: geen_huur
    value:
      operation: EQUALS
      subject: $huur
      value: null
"#;
        assert_clean(both);
        // The other order declares the same symbol.
        assert_clean(
            &both
                .replace(
                    "  - name: huur\n    type: amount\n    source: {}",
                    "  - name: huur\n    type: amount\n    nullable: true\n    source: {}",
                )
                .replace(
                    "  - name: huur\n    type: amount\n    nullable: true\n  - name: geen_huur",
                    "  - name: huur\n    type: amount\n  - name: geen_huur",
                ),
        );
    }

    // -- T6: the signature table (RFC-055) ----------------------------------

    /// Declarations of every type, around one action for the output `x`.
    /// An operation is written as the action's `value`, which is the form
    /// every operation has.
    fn t6_law(output_type: &str, action: &str) -> String {
        let action = if action.starts_with("    operation:") {
            let nested: String = action.lines().map(|line| format!("  {line}\n")).collect();
            format!("    value:\n{nested}")
        } else {
            action.to_string()
        };
        format!(
            r#"
input:
  - name: naam
    type: string
    source: {{}}
  - name: bedrag
    type: amount
    source: {{}}
  - name: aantal
    type: number
    source: {{}}
  - name: datum
    type: date
    source: {{}}
  - name: ok
    type: boolean
    source: {{}}
  - name: rijen
    type: array
    source: {{}}
  - name: rij
    type: object
    source: {{}}
output:
  - name: x
    type: {output_type}
actions:
  - output: x
{action}"#
        )
    }

    /// An action that draws a warning and no refusal: rule P2.
    const UNROUNDED_QUOTIENT: &str =
        "    operation: DIVIDE\n    values:\n      - $aantal\n      - 3\n";

    fn t6_only(output_type: &str, action: &str, needle: &str) {
        let finding = assert_only(&t6_law(output_type, action), Rule::T6, needle);
        assert_eq!(finding.location.to_string(), "output 'x'");
    }

    /// What T6 finds in `action`. The action assigns `x`, declared a number,
    /// whatever it gives: what T4 and U1 say about that is not the subject.
    fn t6_findings(action: &str) -> Vec<Finding> {
        check(&t6_law("number", action))
            .into_iter()
            .filter(|finding| finding.rule == Rule::T6)
            .collect()
    }

    #[test]
    fn arithmetic_takes_numbers_and_add_also_strings_or_arrays() {
        t6_only(
            "number",
            "    operation: MULTIPLY\n    values:\n      - $naam\n      - 2\n",
            "MULTIPLY is not defined for (string, number): 'naam' is a string, the literal is a \
             number",
        );
        for operation in ["SUBTRACT", "DIVIDE", "MIN", "MAX"] {
            t6_only(
                "number",
                &format!("    operation: {operation}\n    values:\n      - $aantal\n      - $ok\n"),
                &format!("{operation} is not defined for (number, boolean)"),
            );
        }
        // ADD joins strings and joins arrays; a number and an amount are
        // both numbers.
        assert_clean(&t6_law(
            "string",
            "    operation: ADD\n    values:\n      - $naam\n      - a\n",
        ));
        assert_clean(&t6_law(
            "array",
            "    operation: ADD\n    values:\n      - $rijen\n      - $rijen\n",
        ));
        assert_clean(&t6_law(
            "amount",
            "    operation: ADD\n    values:\n      - $bedrag\n      - $bedrag\n",
        ));
        // A string added to a number is neither concatenation nor a sum, and
        // a date written out is still a string in an ADD.
        t6_only(
            "number",
            "    operation: ADD\n    values:\n      - $bedrag\n      - $naam\n",
            "ADD is not defined for (number, string): 'bedrag' is an amount, 'naam' is a string",
        );
        t6_only(
            "string",
            "    operation: ADD\n    values:\n      - $datum\n      - '2025-01-01'\n",
            "ADD is not defined for (date, string)",
        );
        // ADD has no row for booleans, whatever stands beside one.
        t6_only(
            "number",
            "    operation: ADD\n    values:\n      - $ok\n      - $rij.veld\n",
            "ADD is not defined for (boolean, ?): 'ok' is a boolean",
        );
    }

    #[test]
    fn rounding_takes_a_number() {
        for operation in ["ROUND", "CEIL", "FLOOR"] {
            t6_only(
                "number",
                &format!("    operation: {operation}\n    value: $naam\n    precision: 0\n"),
                &format!("{operation} is not defined for (string): 'naam' is a string"),
            );
            assert_clean(&t6_law(
                "amount",
                &format!("    operation: {operation}\n    value: $bedrag\n    precision: 0\n"),
            ));
        }
    }

    #[test]
    fn an_ordering_takes_two_numbers_or_two_dates() {
        for operation in [
            "GREATER_THAN",
            "LESS_THAN",
            "GREATER_THAN_OR_EQUAL",
            "LESS_THAN_OR_EQUAL",
        ] {
            t6_only(
                "boolean",
                &format!("    operation: {operation}\n    subject: $naam\n    value: 2\n"),
                &format!("{operation} is not defined for (string, number)"),
            );
            t6_only(
                "boolean",
                &format!("    operation: {operation}\n    subject: $datum\n    value: $aantal\n"),
                &format!("{operation} is not defined for (date, number)"),
            );
            assert_clean(&t6_law(
                "boolean",
                &format!("    operation: {operation}\n    subject: $bedrag\n    value: $aantal\n"),
            ));
            assert_clean(&t6_law(
                "boolean",
                &format!(
                    "    operation: {operation}\n    subject: $datum\n    value: $referencedate\n"
                ),
            ));
        }
    }

    #[test]
    fn logic_and_conditions_take_booleans() {
        t6_only(
            "boolean",
            "    operation: AND\n    conditions:\n      - $ok\n      - $bedrag\n",
            "AND is not defined for (boolean, number): 'ok' is a boolean, 'bedrag' is an amount",
        );
        t6_only(
            "boolean",
            "    operation: OR\n    conditions:\n      - $naam\n      - $ok\n",
            "OR is not defined for (string, boolean)",
        );
        t6_only(
            "boolean",
            "    operation: NOT\n    value: $bedrag\n",
            "NOT is not defined for (number): 'bedrag' is an amount",
        );
        t6_only(
            "boolean",
            "    value:\n      operation: IF\n      cases:\n        - when: $bedrag\n          then: true\n      default: false\n",
            "IF when is not defined for (number): 'bedrag' is an amount",
        );
        t6_only(
            "array",
            "    value:\n      operation: FOREACH\n      collection: $rijen\n      as: r\n      filter: $aantal\n      body: $r\n",
            "FOREACH filter is not defined for (number): 'aantal' is a number",
        );
        assert_clean(&t6_law(
            "boolean",
            "    operation: AND\n    conditions:\n      - $ok\n      - true\n      - $rij.veld\n",
        ));
    }

    #[test]
    fn equals_takes_two_values_of_one_type() {
        t6_only(
            "boolean",
            "    operation: EQUALS\n    subject: $bedrag\n    value: $naam\n",
            "EQUALS is not defined for (number, string): 'bedrag' is an amount, 'naam' is a \
             string",
        );
        t6_only(
            "boolean",
            "    operation: NOT_EQUALS\n    subject: $ok\n    value: aap\n",
            "NOT_EQUALS is not defined for (boolean, string)",
        );
        for (subject, value) in [
            // A number and an amount are both numbers.
            ("$bedrag", "$aantal"),
            ("$datum", "'2025-01-01'"),
            ("$rijen", "$rijen"),
            ("$rij", "$rij"),
            // A field of a record has no known type.
            ("$naam", "$rij.veld"),
        ] {
            assert_clean(&t6_law(
                "boolean",
                &format!("    operation: EQUALS\n    subject: {subject}\n    value: {value}\n"),
            ));
        }
    }

    #[test]
    fn in_takes_a_subject_and_an_array_of_its_type() {
        let values = |operation: &str, subject: &str, items: &str| {
            format!("    operation: {operation}\n    subject: {subject}\n    values:\n{items}")
        };
        t6_only(
            "boolean",
            &values("IN", "$naam", "      - a\n      - 1\n"),
            "IN is not defined for (string, number): 'naam' is a string, the literal is a number",
        );
        t6_only(
            "boolean",
            &values("NOT_IN", "$aantal", "      - 1\n      - $ok\n"),
            "NOT_IN is not defined for (number, boolean)",
        );
        // An array given whole has to be an array; what it holds is known
        // only of a definition (the test below).
        t6_only(
            "boolean",
            "    operation: IN\n    subject: $naam\n    value: $aantal\n",
            "IN is not defined for (string, number): 'naam' is a string, 'aantal' is a number",
        );
        assert_clean(&t6_law(
            "boolean",
            "    operation: IN\n    subject: $naam\n    value: $rijen\n",
        ));
        // An absence among the elements is a test for absence, an element of
        // unknown type makes no claim, and a day written out is a date in
        // the array of a subject that is one.
        assert_clean(&t6_law(
            "boolean",
            &values(
                "IN",
                "$aantal",
                "      - 1\n      - null\n      - $rij.veld\n      - $bedrag\n",
            ),
        ));
        assert_clean(&t6_law(
            "boolean",
            &values(
                "IN",
                "$datum",
                "      - '2025-01-01'\n      - $referencedate\n",
            ),
        ));
        t6_only(
            "boolean",
            &values("IN", "$datum", "      - '2025-01-01'\n      - binnenkort\n"),
            "IN takes a date, and the literal 'binnenkort' is no day that exists",
        );
    }

    #[test]
    fn a_definition_that_holds_a_list_holds_elements_of_one_type() {
        let member = |subject: &str| date_and_text("IN", subject, "$LIJST");
        // Text beside a number, in either order.
        for (list, types) in [
            ("['1051', 1051]", "string and number"),
            ("[1051, '1051']", "number and string"),
            ("[true, null, 3]", "boolean and number"),
        ] {
            let finding = only(
                check_defined(&format!("LIJST: {list}"), &member("$tekst")),
                Rule::T6,
                &format!("definition 'LIJST' is a list whose elements are {types}"),
            );
            assert_eq!(finding.location.to_string(), "definition 'LIJST'");
            assert!(finding.refuses());
        }
        // A structured definition holds its list the same way.
        only(
            check_defined("LIJST:\n  value: ['a', 1]", &member("$tekst")),
            Rule::T6,
            "definition 'LIJST' is a list whose elements are string and number",
        );
        // An absence among the elements is an element (RFC-036), and an
        // empty list holds nothing to differ.
        for list in ["['1051', null, '1052']", "[null]", "[]", "[1, 2.5]"] {
            let findings = check_defined(&format!("LIJST: {list}"), "output: []");
            assert!(findings.is_empty(), "{list}: {findings:#?}");
        }
    }

    #[test]
    fn in_holds_its_subject_against_the_elements_of_a_definition() {
        let member = |subject: &str| date_and_text("IN", subject, "$LIJST");
        let finding = only(
            check_defined("LIJST: [1051, 1052]", &member("$tekst")),
            Rule::T6,
            "IN is not defined for (string, number): 'tekst' is a string, an element of 'LIJST' \
             is a number",
        );
        assert_eq!(finding.location.to_string(), "output 'x'");
        only(
            check_defined("LIJST: ['a', null]", &member("$datum")),
            Rule::T6,
            "IN takes a date, and an element of 'LIJST' is no day that exists",
        );
        // Strings in a list of strings, an absence among them, and days
        // written out in the list of a date.
        for (list, subject) in [
            ("['1051', '1052']", "$tekst"),
            ("['1051', null]", "$tekst"),
            ("['2025-01-01', '2025-07-01']", "$datum"),
            ("['2025-01-01', '2025-07-01']", "$tekst"),
            ("[]", "$tekst"),
        ] {
            let findings = check_defined(&format!("LIJST: {list}"), &member(subject));
            assert!(findings.is_empty(), "{list} {subject}: {findings:#?}");
        }
        // A list of mixed elements is reported at the definition only: it
        // makes no claim where it is used.
        only(
            check_defined("LIJST: ['1051', 1051]", &member("$tekst")),
            Rule::T6,
            "definition 'LIJST' is a list",
        );
    }

    #[test]
    fn a_foreach_combine_takes_a_body_of_its_type() {
        let foreach = |body: &str, combine: &str| {
            format!(
                "    value:\n      operation: FOREACH\n      collection: $rijen\n      as: r\n      body: {body}\n      combine: {combine}\n"
            )
        };
        for combine in ["ADD", "MIN", "MAX"] {
            t6_only(
                "number",
                &foreach("$naam", combine),
                &format!(
                    "FOREACH combine {combine} is not defined for (string): 'naam' is a string"
                ),
            );
        }
        for combine in ["AND", "OR"] {
            t6_only(
                "boolean",
                &foreach("$aantal", combine),
                &format!("FOREACH combine {combine} is not defined for (number)"),
            );
            assert_clean(&t6_law("boolean", &foreach("$ok", combine)));
        }
        assert_clean(&t6_law("amount", &foreach("$bedrag", "ADD")));
        // The element has no known type, and ONLY and DISTINCT take any.
        assert_clean(&t6_law("number", &foreach("$r.bedrag", "ADD")));
        assert_clean(&t6_law("array", &foreach("$naam", "DISTINCT")));
        // A collection that is no array is iterated once (conversion 4).
        assert_clean(&t6_law(
            "array",
            "    value:\n      operation: FOREACH\n      collection: $rij\n      as: r\n      body: $r\n",
        ));
    }

    #[test]
    fn a_foreach_combine_gives_the_type_of_its_row() {
        // The sum of amounts is an amount, and a verdict over the elements a
        // boolean: each is held against the operation around it.
        let around = |body: &str, combine: &str| {
            t6_law(
                "boolean",
                &format!(
                    "    operation: EQUALS\n    subject: $naam\n    value:\n      operation: FOREACH\n      collection: $rijen\n      as: r\n      body: {body}\n      combine: {combine}\n"
                ),
            )
        };
        assert_only(
            &around("$bedrag", "ADD"),
            Rule::T6,
            "EQUALS is not defined for (string, number): 'naam' is a string, the FOREACH is an \
             amount",
        );
        assert_only(
            &around("$ok", "OR"),
            Rule::T6,
            "EQUALS is not defined for (string, boolean)",
        );
        assert_only(
            &around("$aantal", "MAX"),
            Rule::T6,
            "the FOREACH is a number",
        );
        assert_only(
            &around("$datum", "ONLY"),
            Rule::T6,
            "EQUALS is not defined for (string, date)",
        );
        assert_only(
            &around("$datum", "DISTINCT"),
            Rule::T6,
            "EQUALS is not defined for (string, array)",
        );
    }

    #[test]
    fn a_date_operation_takes_dates() {
        t6_only(
            "number",
            "    operation: AGE\n    date_of_birth: $naam\n    reference_date: $referencedate\n",
            "AGE is not defined for (string, date): 'naam' is a string, 'referencedate' is a date",
        );
        t6_only(
            "number\n    type_spec:\n      unit: years",
            "    operation: AGE\n    date_of_birth: gisteren\n    reference_date: $datum\n",
            "AGE takes a date, and the literal 'gisteren' is no day that exists",
        );
        assert_clean(&t6_law(
            "number\n    type_spec:\n      unit: years",
            "    operation: AGE\n    date_of_birth: '2000-02-29'\n    reference_date: $rij.datum\n",
        ));
        t6_only(
            "number",
            "    operation: DAY_OF_WEEK\n    date: $aantal\n",
            "DAY_OF_WEEK is not defined for (number): 'aantal' is a number",
        );
        t6_only(
            "number\n    type_spec:\n      unit: days",
            "    operation: DATE_DIFF\n    from: $naam\n    to: $datum\n    in: days\n",
            "DATE_DIFF is not defined for (string, date)",
        );
        t6_only(
            "number\n    type_spec:\n      unit: days",
            "    operation: DATE_DIFF\n    from: $datum\n    to: $datum\n    in: $aantal\n",
            "DATE_DIFF 'in' is not defined for (number)",
        );
        assert_clean(&t6_law(
            "number\n    type_spec:\n      unit: days",
            "    operation: DATE_DIFF\n    from: '2025-01-01'\n    to: $datum\n    in: days\n",
        ));
        t6_only(
            "number",
            "    operation: DATE_PART\n    date: $naam\n    in: year\n",
            "DATE_PART is not defined for (string): 'naam' is a string",
        );
        t6_only(
            "date",
            "    operation: START_OF\n    date: $aantal\n    in: month\n",
            "START_OF is not defined for (number)",
        );
        assert_clean(&t6_law(
            "date",
            "    operation: START_OF\n    date: $datum\n    in: month\n",
        ));
    }

    #[test]
    fn date_add_takes_a_date_and_numbers() {
        t6_only(
            "date",
            "    operation: DATE_ADD\n    date: $naam\n    months: 1\n",
            "DATE_ADD is not defined for (string): 'naam' is a string",
        );
        for part in ["years", "months", "weeks", "days"] {
            t6_only(
                "date",
                &format!("    operation: DATE_ADD\n    date: $datum\n    {part}: $naam\n"),
                &format!("DATE_ADD '{part}' is not defined for (string): 'naam' is a string"),
            );
        }
        assert_clean(&t6_law(
            "date",
            "    operation: DATE_ADD\n    date: '2025-01-31'\n    months: $aantal\n    days: $rij.dagen\n",
        ));
    }

    #[test]
    fn a_count_of_date_add_written_out_is_a_whole_number() {
        for part in ["years", "months", "weeks", "days"] {
            t6_only(
                "date",
                &format!("    operation: DATE_ADD\n    date: $datum\n    {part}: 1.5\n"),
                &format!("DATE_ADD '{part}' takes a whole number, and 1.5 is not one"),
            );
        }
        // A whole number written as a decimal is one, as it is at run time,
        // and so is a negative count.
        assert_clean(&t6_law(
            "date",
            "    operation: DATE_ADD\n    date: $datum\n    years: 2.0\n    months: -1\n    days: 0\n",
        ));
    }

    #[test]
    fn a_part_of_date_written_out_is_a_whole_number() {
        for (part, parts) in [
            ("year", "year: 2025.5\n    month: 1\n    day: 1"),
            ("month", "year: 2025\n    month: 1.5\n    day: 1"),
            ("day", "year: 2025\n    month: 1\n    day: 0.25"),
        ] {
            t6_only(
                "date",
                &format!("    operation: DATE\n    {parts}\n"),
                &format!("DATE '{part}' takes a whole number, and "),
            );
        }
        assert_clean(&t6_law(
            "date",
            "    operation: DATE\n    year: 2025.0\n    month: $aantal\n    day: 1\n",
        ));
    }

    #[test]
    fn in_gives_its_array_as_value_or_as_values_and_not_as_both() {
        for operation in ["IN", "NOT_IN"] {
            t6_only(
                "boolean",
                &format!(
                    "    operation: {operation}\n    subject: $naam\n    value: $rijen\n    values:\n      - a\n"
                ),
                &format!("{operation} takes 'values' or 'value', not both"),
            );
            t6_only(
                "boolean",
                &format!("    operation: {operation}\n    subject: $naam\n"),
                &format!("{operation} requires 'values' or 'value'"),
            );
        }
    }

    #[test]
    fn date_takes_three_numbers() {
        t6_only(
            "date",
            "    operation: DATE\n    year: $naam\n    month: 1\n    day: $rij.dag\n",
            "DATE is not defined for (string, number, ?): 'naam' is a string, the literal is a \
             number",
        );
        assert_clean(&t6_law(
            "date",
            "    operation: DATE\n    year: $aantal\n    month: 1\n    day: 1\n",
        ));
    }

    #[test]
    fn the_outcomes_of_an_if_have_one_type() {
        let choice = |then: &str, default: &str| {
            format!(
                "    value:\n      operation: IF\n      cases:\n        - when: $ok\n          then: {then}\n      default: {default}\n"
            )
        };
        // The outcome that is a string is also no value for the output (T4).
        let mixed = check(&t6_law("number", &choice("$aantal", "$naam")));
        assert_eq!(rules(&mixed), vec![Rule::T4, Rule::T6], "{mixed:#?}");
        assert!(
            mixed[1].message.contains(
                "IF is not defined for (number, string): 'aantal' is a number, 'naam' is a string"
            ),
            "{}",
            mixed[1].message
        );
        // A plain number among amounts is an amount, a day written out among
        // dates a date, and an absent or unknown outcome takes no part.
        assert_clean(&t6_law("amount", &choice("$bedrag", "0")));
        assert_clean(&t6_law("date", &choice("$datum", "'2025-01-01'")));
        assert_clean(&t6_law("number", &choice("$aantal", "$rij.veld")));
        assert_clean(&t6_law("number", &choice("$aantal", "null")).replace(
            "type: number\nactions",
            "type: number\n    nullable: true\nactions",
        ));
        // Text that is no day beside a date is a string beside a date, and
        // no value for an output declared a date either (T4).
        let text = check(&t6_law("date", &choice("$datum", "$naam")));
        assert_eq!(rules(&text), vec![Rule::T4, Rule::T6], "{text:#?}");
        assert!(
            text[1]
                .message
                .contains("IF is not defined for (date, string)"),
            "{}",
            text[1].message
        );
        // A day written out is a date only beside a date: beside text it is
        // text, and the outcomes agree.
        assert_clean(&t6_law("string", &choice("$naam", "'2025-01-01'")));
    }

    #[test]
    fn operands_no_row_admits_refuse_whether_rfc_037_held_them_or_not() {
        let foreach =
            "    value:\n      operation: FOREACH\n      collection: $rijen\n      as: r\n";
        let refused = [
            "    operation: MULTIPLY\n    values:\n      - $naam\n      - 2\n".to_string(),
            "    operation: ADD\n    values:\n      - $datum\n      - $naam\n".to_string(),
            "    operation: ROUND\n    value: $naam\n    precision: 0\n".to_string(),
            "    operation: AND\n    conditions:\n      - $aantal\n".to_string(),
            "    operation: NOT\n    value: $aantal\n".to_string(),
            "    operation: EQUALS\n    subject: $aantal\n    value: $naam\n".to_string(),
            "    operation: LESS_THAN\n    subject: $aantal\n    value: '2025-01-01'\n".to_string(),
            "    operation: LESS_THAN\n    subject: $ok\n    value: $naam\n".to_string(),
            "    value:\n      operation: IF\n      cases:\n        - when: $aantal\n          then: 1\n      default: 2\n".to_string(),
            format!("{foreach}      filter: $aantal\n      body: $r\n"),
            format!("{foreach}      body: $naam\n      combine: ADD\n"),
            format!("{foreach}      body: $aantal\n      combine: OR\n"),
            "    operation: DATE_ADD\n    date: $datum\n    months: $naam\n".to_string(),
            "    operation: DATE\n    year: $naam\n    month: 1\n    day: 1\n".to_string(),
        ];
        for action in &refused {
            let findings = t6_findings(action);
            assert_eq!(rules(&findings), vec![Rule::T6], "{action}");
            assert!(findings[0].refuses(), "{action}");
        }
        // What RFC-037 let through refuses since RFC-055 (rule T6).
        let only_t6 = [
            // A date and a string were one type under RFC-037.
            "    operation: EQUALS\n    subject: $datum\n    value: $naam\n",
            "    operation: LESS_THAN\n    subject: $naam\n    value: $datum\n",
            "    operation: LESS_THAN\n    subject: $naam\n    value: '2025-01-01'\n",
            "    operation: LESS_THAN\n    subject: aap\n    value: noot\n",
            "    operation: LESS_THAN\n    subject: $datum\n    value: binnenkort\n",
            // RFC-037 made no claim about these.
            "    operation: ADD\n    values: []\n",
            "    operation: AGE\n    date_of_birth: $naam\n    reference_date: $datum\n",
            "    operation: DAY_OF_WEEK\n    date: $aantal\n",
            "    operation: DATE_ADD\n    date: $naam\n    months: 1\n",
            "    operation: DATE_DIFF\n    from: $naam\n    to: $datum\n    in: days\n",
            "    operation: DATE_DIFF\n    from: $datum\n    to: $datum\n    in: $aantal\n",
            "    operation: DATE_PART\n    date: $naam\n    in: year\n",
            "    operation: IN\n    subject: $naam\n    values:\n      - 1\n",
            "    operation: IN\n    subject: $naam\n    value: $aantal\n",
            "    value:\n      operation: IF\n      cases:\n        - when: $ok\n          then: $aantal\n      default: $naam\n",
        ];
        for action in only_t6 {
            let findings = t6_findings(action);
            assert_eq!(rules(&findings), vec![Rule::T6], "{action}");
            assert!(findings[0].refuses(), "{action}");
        }
    }

    #[test]
    fn a_decision_as_a_whole_is_no_collection_and_no_column() {
        let law = |action: &str| {
            format!(
                "input:\n  - name: besluit\n    type: decision\n    source: {{}}\noutput:\n  - name: x\n    type: {action}"
            )
        };
        let over = law(
            "array\nactions:\n  - output: x\n    value:\n      operation: FOREACH\n      collection: $besluit\n      as: deel\n      body: $deel\n",
        );
        let finding = assert_only(
            &over,
            Rule::T6,
            "FOREACH is not defined for (object): 'besluit' is a decision",
        );
        assert!(finding.refuses());
        let column = law(
            "object\nactions:\n  - output: x\n    value:\n      operation: RECORD\n      fields:\n        genomen: $besluit\n",
        );
        assert_only(
            &column,
            Rule::T6,
            "RECORD is not defined for (object): 'besluit' is a decision",
        );
        // Its fields are read, and a list holds it.
        assert_clean(&law(
            "array\nactions:\n  - output: x\n    value:\n      operation: FOREACH\n      collection: $besluit.findings\n      as: deel\n      body: $deel\n",
        ));
        assert_clean(&law(
            "array\nactions:\n  - output: x\n    value:\n      operation: LIST\n      items:\n        - $besluit\n",
        ));
    }

    #[test]
    fn a_law_with_a_warning_loads_and_one_with_a_refusing_finding_does_not() {
        // A division with no rounding after it is a warning (P2).
        let execution = t6_law("number", UNROUNDED_QUOTIENT);
        assert_eq!(rules(&check(&execution)), vec![Rule::P2]);
        let mut resolver = crate::resolver::RuleResolver::new();
        resolver.load_law(law("warned", &execution)).unwrap();
        assert!(resolver.get_law("warned").is_some());
        // What RFC-037 refused, and what only RFC-055 refuses.
        for (id, action) in [
            (
                "product_of_text",
                "    operation: MULTIPLY\n    values:\n      - $naam\n      - 2\n",
            ),
            (
                "age_of_text",
                "    operation: AGE\n    date_of_birth: $naam\n    reference_date: $datum\n",
            ),
        ] {
            let err = resolver
                .load_law(law(id, &t6_law("number", action)))
                .unwrap_err();
            assert!(
                matches!(&err, crate::error::EngineError::TypeCheck { findings, .. }
                    if findings.iter().any(|finding| finding.rule == Rule::T6)),
                "{err:?}"
            );
            assert!(resolver.get_law(id).is_none());
        }
    }

    #[test]
    fn a_warning_in_a_law_that_reads_the_arriving_one_does_not_refuse_it() {
        // The consumer is checked again when the law it reads arrives; a
        // warning it has is no reason to refuse that law.
        let consumer = t6_law("number", UNROUNDED_QUOTIENT).replace(
            "  - name: rij\n    type: object\n    source: {}",
            "  - name: rij\n    type: object\n    source:\n      regulation: provider\n      output: rij",
        );
        let mut resolver = crate::resolver::RuleResolver::new();
        resolver.load_law(law("consumer", &consumer)).unwrap();
        let provider = "output:\n  - name: rij\n    type: object\nactions:\n  - output: rij\n    value: {operation: RECORD, fields: {a: 1}}\n";
        resolver.load_law(law("provider", provider)).unwrap();
        assert!(resolver.get_law("provider").is_some());
    }

    // -- T4 -------------------------------------------------------------------

    #[test]
    fn t4_a_literal_assigned_to_an_output_has_its_type() {
        let base = r#"
output:
  - name: x
    type: number
actions:
  - output: x
"#;
        let finding = assert_only(
            &format!("{base}    value: aap\n"),
            Rule::T4,
            "output is declared number but is assigned a string literal",
        );
        assert_eq!(finding.location.to_string(), "output 'x'");
        assert_clean(&format!("{base}    value: 12\n"));
        assert_clean(&format!("{base}    value: 12\n").replace("type: number", "type: amount"));
        // Through the branches of the IF that is the output's value.
        assert_only(
            &format!(
                "{base}    value:\n      operation: IF\n      cases:\n        - when: true\n          then: aap\n"
            ),
            Rule::T4,
            "a branch assigns a string literal",
        );
        // A date output takes a day written out, directly and as an
        // outcome of its IF (RFC-055, conversion 1).
        let dated = |value: &str| format!("{base}{value}").replace("type: number", "type: date");
        assert_clean(&dated("    value: '2025-01-01'\n"));
        assert_clean(&dated(
            "    value:\n      operation: IF\n      cases:\n        - when: true\n          then: '2025-01-01'\n",
        ));
    }

    #[test]
    fn t4_text_that_is_no_day_is_no_value_of_a_date_output() {
        let law = |value: &str| {
            format!("output:\n  - name: x\n    type: date\nactions:\n  - output: x\n{value}")
        };
        for value in [
            "    value: binnenkort\n",
            "    value: '2025-02-30'\n",
            "    value:\n      operation: IF\n      cases:\n        - when: true\n          then: binnenkort\n",
        ] {
            let finding = assert_only(
                &law(value),
                Rule::T4,
                "a date is a day written as YYYY-MM-DD, and a string is no date",
            );
            // A date and a string were one type until RFC-055.
            assert!(finding.refuses(), "{value}");
        }
    }

    // -- environment and edge cases ---------------------------------------------

    #[test]
    fn a_foreach_binding_and_an_undeclared_name_make_no_claim() {
        assert_clean(
            r#"
input:
  - name: kinderen
    type: array
    source: {}
output:
  - name: totaal
    type: number
actions:
  - output: totaal
    value:
      operation: FOREACH
      collection: $kinderen
      as: kind
      filter:
        operation: NOT
        value:
          operation: EQUALS
          subject: $kind.inkomen
          value: null
      body:
        operation: ADD
        values:
          - $kind.inkomen
          - $onbekend
      combine: ADD
"#,
        );
    }

    #[test]
    fn an_optional_open_term_without_default_is_nullable_and_the_others_are_not() {
        let yaml = r#"
$id: bw
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '42'
    text: t
    machine_readable:
      open_terms:
        - id: gemeentelijke_afstand
          type: number
          required: false
        - id: verplichte_afstand
          type: number
          required: true
        - id: afstand_met_default
          type: number
          required: false
          default:
            actions:
              - output: afstand_met_default
                value: 200
      execution:
        output:
          - name: afstand
            type: number
        actions:
          - output: afstand
            value:
              operation: IF
              cases:
                - when:
                    operation: EQUALS
                    subject: $gemeentelijke_afstand
                    value: null
                  then: 200
              default: $gemeentelijke_afstand
          - output: afstand
            value:
              operation: IF
              cases:
                - when:
                    operation: EQUALS
                    subject: $verplichte_afstand
                    value: null
                  then: 200
              default: $verplichte_afstand
          # A term with a default is filled by it, also when the implementing
          # regulation is silent for the case: never absent.
          - output: afstand
            value:
              operation: IF
              cases:
                - when:
                    operation: EQUALS
                    subject: $afstand_met_default
                    value: null
                  then: 200
              default: $afstand_met_default
"#;
        let law = ArticleBasedLaw::from_yaml_str(yaml).unwrap();
        let findings = check_law_alone(&law);
        assert_eq!(rules(&findings), vec![Rule::N1, Rule::N1], "{findings:#?}");
        assert!(findings[0].message.contains("'verplichte_afstand'"));
        assert!(findings[1].message.contains("'afstand_met_default'"));
    }

    #[test]
    fn a_nullable_output_referenced_later_is_a_nullable_variable() {
        // The output of one action is the input of the next; its declared
        // nullability travels with it.
        assert_only(
            r#"
input:
  - name: huur
    type: amount
    source: {}
output:
  - name: klasse
    type: number
    nullable: true
  - name: dubbel
    type: number
actions:
  - output: klasse
    value:
      operation: IF
      cases:
        - when:
            operation: GREATER_THAN
            subject: $huur
            value: 500
          then: 2
  - output: dubbel
    operation: MULTIPLY
    values:
      - $klasse
      - 2
"#,
            Rule::N4,
            "'klasse' may be absent and is used in MULTIPLY",
        );
    }

    #[test]
    fn the_only_element_of_a_collection_makes_no_claim_about_absence() {
        // The filter may leave no element, so testing the result for null
        // decides something: no N1.
        assert_clean(
            r#"
input:
  - name: namen
    type: array
    source: {}
output:
  - name: geen_naam
    type: boolean
actions:
  - output: geen_naam
    value:
      operation: EQUALS
      subject:
        operation: FOREACH
        collection: $namen
        as: n
        body: $n
        combine: ONLY
      value: null
"#,
        );
    }

    #[test]
    fn a_min_or_max_over_a_collection_makes_no_claim_about_absence() {
        // The lowest of nothing is null, and whether the collection is empty
        // is not known here: neither N4 on the ADD nor N1 on the test.
        assert_clean(
            r#"
input:
  - name: bedragen
    type: array
    source: {}
output:
  - name: laagste_plus
    type: number
  - name: geen_laagste
    type: boolean
actions:
  - output: laagste_plus
    operation: ADD
    values:
      - operation: FOREACH
        collection: $bedragen
        as: b
        body: $b
        combine: MIN
      - 1
  - output: geen_laagste
    value:
      operation: EQUALS
      subject:
        operation: FOREACH
        collection: $bedragen
        as: b
        body: $b
        combine: MIN
      value: null
"#,
        );
    }

    #[test]
    fn foreach_only_takes_a_body_of_any_type_where_min_wants_a_number() {
        // ONLY picks the one element the filter leaves, such as the name in
        // a record; MIN and MAX compare, so they want numbers.
        let law = |combine: &str| {
            format!(
                r#"
input:
  - name: namen
    type: array
    source: {{}}
output:
  - name: de_naam
    type: string
    nullable: true
actions:
  - output: de_naam
    value:
      operation: FOREACH
      collection: $namen
      as: n
      body: "Utrecht"
      combine: {combine}
"#
            )
        };
        assert_clean(&law("ONLY"));
        assert!(!check(&law("MIN")).is_empty());
    }

    #[test]
    fn foreach_distinct_takes_a_body_of_any_type_and_gives_an_array() {
        // DISTINCT keeps each name once, in an array; ONLY over that array
        // gives the one name, absent when there is none.
        assert_clean(
            r#"
input:
  - name: namen
    type: array
    source: {}
output:
  - name: unieke_namen
    type: array
  - name: de_naam
    type: string
    nullable: true
actions:
  - output: unieke_namen
    value:
      operation: FOREACH
      collection: $namen
      as: n
      body: $n
      combine: DISTINCT
  - output: de_naam
    value:
      operation: FOREACH
      collection: $unieke_namen
      as: u
      body: $u
      combine: ONLY
"#,
        );
        // DISTINCT over numbers gives an array, not a number, so ADD refuses
        // it where MAX over the same body gives a number.
        let add_over = |combine: &str| {
            format!(
                r#"
input:
  - name: bedragen
    type: array
    source: {{}}
output:
  - name: totaal
    type: number
actions:
  - output: totaal
    value:
      operation: ADD
      values:
        - 1
        - operation: FOREACH
          collection: $bedragen
          as: b
          body: 5
          combine: {combine}
"#
            )
        };
        assert!(!check(&add_over("DISTINCT")).is_empty());
        assert!(check(&add_over("MAX")).is_empty());
    }

    /// An article whose output `tabel` has the columns `gebied` (string) and
    /// `zetels` (number) and gets `value`, a YAML block.
    fn table_law_with_value(value: &str) -> String {
        let value: String = value.lines().map(|l| format!("      {l}\n")).collect();
        format!(
            r#"
parameters:
  - name: uitslagen
    type: array
  - name: extra
    type: number
  - name: actief
    type: boolean
output:
  - name: tabel
    type: array
    columns:
      - name: gebied
        type: string
      - name: zetels
        type: number
actions:
  - output: tabel
    value:
{value}"#
        )
    }

    /// [`table_law_with_value`] with a FOREACH over `$uitslagen` as `u`
    /// whose body is a RECORD with `fields` (YAML lines).
    fn table_law(fields: &str) -> String {
        table_law_with_body(&format!("operation: RECORD\nfields:\n{}", indent(fields)))
    }

    /// [`table_law_with_value`] with a FOREACH over `$uitslagen` as `u`
    /// whose body is `body` (YAML lines).
    fn table_law_with_body(body: &str) -> String {
        table_law_with_value(&format!(
            "operation: FOREACH\ncollection: $uitslagen\nas: u\nbody:\n{}",
            indent(body)
        ))
    }

    /// `yaml` indented by two spaces.
    fn indent(yaml: &str) -> String {
        yaml.lines().map(|l| format!("  {l}\n")).collect()
    }

    /// A RECORD with `fields` as a YAML flow map.
    fn rec(fields: &str) -> String {
        format!("{{operation: RECORD, fields: {fields}}}")
    }

    #[test]
    fn t4_a_record_built_for_a_table_names_its_columns() {
        assert_clean(&table_law(
            "gebied: $u.gebied\nzetels:\n  operation: ADD\n  values: [$u.zetels, $extra]",
        ));
        // A column may hold null.
        assert_clean(&table_law("gebied: $u.gebied\nzetels: null"));
        assert_only(
            &table_law("gebied: $u.gebied\nzetels: $u.zetels\nkleur: rood"),
            Rule::T4,
            "column 'kleur'",
        );
        assert_only(
            &table_law("gebied: $u.gebied"),
            Rule::T4,
            "lacks the column 'zetels'",
        );
    }

    #[test]
    fn t4_a_value_in_a_record_has_the_type_of_its_column_where_the_checker_knows_it() {
        assert_only(
            &table_law("gebied: $u.gebied\nzetels: veel"),
            Rule::T4,
            "column 'zetels' is declared number but is given a value of type string",
        );
        assert_only(
            &table_law("gebied: $u.gebied\nzetels: $actief"),
            Rule::T4,
            "column 'zetels' is declared number but is given a value of type boolean",
        );
        // An operation whose result type does not depend on its operands.
        assert_only(
            &table_law("gebied: $u.gebied\nzetels: {operation: EQUALS, subject: $extra, value: 1}"),
            Rule::T4,
            "column 'zetels' is declared number but is given a value of type boolean",
        );
        assert_only(
            &table_law("gebied: {operation: LIST, items: [$u.gebied]}\nzetels: 1"),
            Rule::T4,
            "column 'gebied' is declared string but is given a value of type array",
        );
        assert_only(
            &table_law(&format!("gebied: {}\nzetels: 1", rec("{a: 1}"))),
            Rule::T4,
            "column 'gebied' is declared string but is given a value of type object",
        );
        // A field of the element is untyped: no claim.
        assert_clean(&table_law("gebied: $u.zetels\nzetels: $u.gebied"));
        // The binding shadows a declared name of the article: `$actief` is
        // the element here, not the boolean parameter.
        assert_clean(&table_law_with_value(&format!(
            "operation: FOREACH\ncollection: $uitslagen\nas: actief\nbody: {}",
            rec("{gebied: $actief.gebied, zetels: $actief}")
        )));
    }

    #[test]
    fn t4_a_date_column_takes_a_date_and_a_string_column_a_string() {
        // The column `zetels` and the parameter `extra` as dates.
        let dated = |fields: &str| {
            table_law(fields)
                .replace(
                    "      - name: zetels\n        type: number",
                    "      - name: zetels\n        type: date",
                )
                .replace(
                    "  - name: extra\n    type: number",
                    "  - name: extra\n    type: date",
                )
        };
        assert_clean(&dated("gebied: $u.gebied\nzetels: $extra"));
        assert_clean(&dated("gebied: $u.gebied\nzetels: '2025-01-01'"));
        // A date and a string were one type until RFC-055, and are two since.
        let no_day = assert_only(
            &dated("gebied: $u.gebied\nzetels: binnenkort"),
            Rule::T4,
            "column 'zetels' is declared date but is given a value of type string; a date is a \
             day written as YYYY-MM-DD",
        );
        assert!(no_day.refuses());
        let date_as_text = assert_only(
            &dated("gebied: $extra\nzetels: $extra"),
            Rule::T4,
            "column 'gebied' is declared string but is given a value of type date",
        );
        assert!(date_as_text.refuses());
        // As any other mismatch does.
        assert!(
            assert_only(
                &dated("gebied: $u.gebied\nzetels: 12"),
                Rule::T4,
                "column 'zetels' is declared date but is given a value of type number",
            )
            .refuses()
        );
    }

    #[test]
    fn t4_a_record_is_checked_in_a_list_and_in_the_branches_of_an_if() {
        let list = table_law_with_value(&format!(
            "operation: LIST\nitems:\n  - {}\n  - {}",
            rec("{gebied: noord, zetels: 1}"),
            rec("{gebied: zuid, zetels: 2, aantal: 2}")
        ));
        assert_only(&list, Rule::T4, "column 'aantal'");
        // A FOREACH with DISTINCT builds a table too.
        assert_only(
            &table_law_with_value(&format!(
                "operation: FOREACH\ncollection: $uitslagen\nas: u\ncombine: DISTINCT\nbody: {}",
                rec("{gebied: $u.gebied}")
            )),
            Rule::T4,
            "lacks the column 'zetels'",
        );
        assert_only(
            &table_law_with_body(&format!(
                "operation: IF\ncases:\n  - when: $actief\n    then: {}\ndefault: {}",
                rec("{gebied: $u.gebied, zetels: 1}"),
                rec("{gebied: $u.gebied, zetels: '1'}")
            )),
            Rule::T4,
            "column 'zetels' is declared number but is given a value of type string",
        );
        // An IF that is the output's value, with a table in each branch.
        assert_only(
            &table_law_with_value(&format!(
                "operation: IF\ncases:\n  - when: $actief\n    then:\n      operation: LIST\n      items: [{}]\ndefault:\n  operation: LIST\n  items: [{}]",
                rec("{gebied: noord, zetels: 1}"),
                rec("{gebied: zuid}")
            )),
            Rule::T4,
            "lacks the column 'zetels'",
        );
    }

    #[test]
    fn t4_a_record_assigned_to_an_output_that_is_no_object_is_an_error() {
        assert_only(
            r#"
output:
  - name: x
    type: number
actions:
  - output: x
    value: {operation: RECORD, fields: {a: 1}}
"#,
            Rule::T4,
            "output is declared number but is assigned a RECORD",
        );
        assert_only(
            r#"
output:
  - name: x
    type: number
actions:
  - output: x
    value:
      operation: IF
      cases:
        - when: true
          then: {operation: RECORD, fields: {a: 1}}
"#,
            Rule::T4,
            "output is declared number but a branch assigns a RECORD",
        );
        assert_clean(
            r#"
parameters:
  - name: n
    type: number
output:
  - name: x
    type: object
actions:
  - output: x
    value: {operation: RECORD, fields: {a: $n, b: null}}
"#,
        );
    }

    #[test]
    fn findings_display_names_law_article_location_and_rule() {
        let finding = check(N1_FAIL).into_iter().next().unwrap();
        let text = finding.to_string();
        assert!(
            text.starts_with("t article 1 output 'geen_huur': [N1] "),
            "{text}"
        );
    }
}
