//! The signatures of the operations (RFC-055).
//!
//! Every operation has a closed list of signatures: the operand types it
//! accepts and the type it returns. Operands that match no signature are an
//! error. This module holds that list once. The engine holds the values an
//! operation receives against it, for every operation of the schema: a row
//! that gives its operands by position through [`matching`], and a row that
//! names them another way (`IF`, `IN`, `FOREACH`, `DATE_ADD` and the like)
//! through the checks in the handler of that operation. The type checker
//! holds declared types against the same list when a rulework loads (rule
//! T6, in `typecheck.rs`): it asks [`admits`] whether a row can still fit
//! operands of which it knows only some kinds.
//!
//! A [`Kind`] is what a value shows at run time. Whether a number is an
//! `amount` or carries a unit, and whether an object is a `decision`, follows
//! from declarations and is not a kind. What a number is measured in is a
//! [`Measure`], with rules of its own per operation (the submodule
//! `measure`); only the type checker holds operands against those (rule U1).
//!
//! `null`, unknown and untranslatable are not kinds. An operation deals with
//! those before it holds its operands against a signature (RFC-031,
//! RFC-036), so the functions here only ever see operands that have a kind.

mod measure;

use std::fmt;

pub use measure::{
    Measure, Measures, Possible, Quantity, Unit, combine_measures, count_fits, field_admits,
    measured, measures, named_unit, possible,
};

use crate::article::CombineOp;
use crate::error::EngineError;
use crate::types::{Operation, Value};

/// What a value shows at run time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Boolean,
    Number,
    String,
    Date,
    Array,
    Object,
}

impl Kind {
    /// The kind of a value, or `None` for `null`, an unknown and an
    /// untranslatable value, which have none.
    pub fn of(value: &Value) -> Option<Kind> {
        match value {
            Value::Null | Value::Unknown(_) | Value::Untranslatable { .. } => None,
            Value::Bool(_) => Some(Kind::Boolean),
            Value::Int(_) | Value::Decimal(_) => Some(Kind::Number),
            Value::String(_) => Some(Kind::String),
            Value::Date(_) => Some(Kind::Date),
            Value::Array(_) => Some(Kind::Array),
            Value::Object(_) => Some(Kind::Object),
        }
    }

    /// The name of the kind as a rulework declares it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Boolean => "boolean",
            Kind::Number => "number",
            Kind::String => "string",
            Kind::Date => "date",
            Kind::Array => "array",
            Kind::Object => "object",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Operands given by position, which a list of kinds can be held against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Positional {
    /// One operand or more, each of this kind: `ADD` of numbers.
    Each(Kind),
    /// Any number of operands, none included, each of this kind: the
    /// conditions of `AND` and `OR`.
    Any(Kind),
    /// Exactly one operand of this kind: `NOT`, the value of `ROUND`.
    One(Kind),
    /// Exactly two operands of these kinds, in order: an ordering.
    Two(Kind, Kind),
    /// Exactly three operands of this kind: the year, month and day of `DATE`.
    Three(Kind),
    /// Two operands of one kind, whatever it is: `EQUALS`.
    Alike,
}

/// What one signature asks of the operands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operands {
    /// Operands given by position; [`matching`] holds kinds against these.
    Positional(Positional),
    /// A subject of some kind and an array of that kind: `IN`.
    MemberOf,
    /// One subject, of any kind or absent: `IS_NULL` and `NOT_NULL`, read as
    /// `EQUALS` against `null`, the row this table leaves out.
    Subject,
    /// `boolean` conditions and outcomes of one kind: `IF`.
    Cases,
    /// Values of any kind: the items of `LIST`, the fields of `RECORD`.
    Values,
    /// Elements of one kind, whatever it is: the results `combine: DISTINCT`
    /// and `combine: ONLY` take (`T` in RFC-055's combine table).
    Elements,
    /// An array to iterate over: `FOREACH`.
    Collection,
    /// A date and whole numbers: `DATE_ADD`.
    DateAndCounts,
    /// A date and a part or unit named in the rulework: `DATE_PART`,
    /// `START_OF`.
    DateAndPart,
    /// Two dates and a unit named in the rulework: `DATE_DIFF`.
    DatesAndUnit,
}

/// What one signature returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gives {
    /// A value of this kind.
    Kind(Kind),
    /// The kind of the outcomes (`IF`) or of the elements (`combine: ONLY`):
    /// `T` in RFC-055's tables.
    Operand,
}

/// One row of the table: the operands an operation accepts and what it
/// returns for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Signature {
    pub operands: Operands,
    pub gives: Gives,
}

const fn positional(operands: Positional, kind: Kind) -> Signature {
    Signature {
        operands: Operands::Positional(operands),
        gives: Gives::Kind(kind),
    }
}

const fn row(operands: Operands, kind: Kind) -> Signature {
    Signature {
        operands,
        gives: Gives::Kind(kind),
    }
}

const NUMBERS: &[Signature] = &[positional(Positional::Each(Kind::Number), Kind::Number)];
const ADD: &[Signature] = &[
    positional(Positional::Each(Kind::Number), Kind::Number),
    positional(Positional::Each(Kind::String), Kind::String),
    positional(Positional::Each(Kind::Array), Kind::Array),
];
const ROUNDING: &[Signature] = &[positional(Positional::One(Kind::Number), Kind::Number)];
const PERCENTAGE_OF: &[Signature] = &[positional(
    Positional::Two(Kind::Number, Kind::Number),
    Kind::Number,
)];
const EQUALITY: &[Signature] = &[positional(Positional::Alike, Kind::Boolean)];
const ORDERING: &[Signature] = &[
    positional(Positional::Two(Kind::Number, Kind::Number), Kind::Boolean),
    positional(Positional::Two(Kind::Date, Kind::Date), Kind::Boolean),
];
const CONDITIONS: &[Signature] = &[positional(Positional::Any(Kind::Boolean), Kind::Boolean)];
const CONDITION: &[Signature] = &[positional(Positional::One(Kind::Boolean), Kind::Boolean)];
const CHOICE: &[Signature] = &[Signature {
    operands: Operands::Cases,
    gives: Gives::Operand,
}];
const MEMBERSHIP: &[Signature] = &[row(Operands::MemberOf, Kind::Boolean)];
const PRESENCE: &[Signature] = &[row(Operands::Subject, Kind::Boolean)];
const LIST: &[Signature] = &[row(Operands::Values, Kind::Array)];
const RECORD: &[Signature] = &[row(Operands::Values, Kind::Object)];
const ITERATION: &[Signature] = &[row(Operands::Collection, Kind::Array)];
const DATE: &[Signature] = &[positional(Positional::Three(Kind::Number), Kind::Date)];
const DATE_ADD: &[Signature] = &[row(Operands::DateAndCounts, Kind::Date)];
const DATE_DIFF: &[Signature] = &[row(Operands::DatesAndUnit, Kind::Number)];
const AGE: &[Signature] = &[positional(
    Positional::Two(Kind::Date, Kind::Date),
    Kind::Number,
)];
const DATE_PART: &[Signature] = &[row(Operands::DateAndPart, Kind::Number)];
const DAY_OF_WEEK: &[Signature] = &[positional(Positional::One(Kind::Date), Kind::Number)];
const START_OF: &[Signature] = &[row(Operands::DateAndPart, Kind::Date)];

/// The signatures of `operation`, in the order RFC-055 lists them.
///
/// `EQUALS` also tests for absence (`EQUALS … null`). An absence has no kind,
/// so that row is not here: an operation deals with `null` before it holds
/// kinds against the table.
///
/// The operations schema versions up to v0.4.0 wrote (`NOT_EQUALS`, `IS_NULL`,
/// `NOT_NULL`, `NOT_IN`) have the signatures of the form they are read as;
/// for `IS_NULL` and `NOT_NULL` that is the absence row, so they get a row of
/// their own ([`Operands::Subject`]).
pub fn signatures(operation: Operation) -> &'static [Signature] {
    match operation {
        Operation::Add => ADD,
        Operation::Subtract
        | Operation::Multiply
        | Operation::Divide
        | Operation::Min
        | Operation::Max => NUMBERS,
        Operation::Round | Operation::Ceil | Operation::Floor => ROUNDING,
        Operation::Equals | Operation::NotEquals => EQUALITY,
        Operation::IsNull | Operation::NotNull => PRESENCE,
        Operation::GreaterThan
        | Operation::LessThan
        | Operation::GreaterThanOrEqual
        | Operation::LessThanOrEqual => ORDERING,
        Operation::And | Operation::Or => CONDITIONS,
        Operation::Not => CONDITION,
        Operation::If => CHOICE,
        Operation::In | Operation::NotIn => MEMBERSHIP,
        Operation::List => LIST,
        Operation::Record => RECORD,
        Operation::ForEach => ITERATION,
        Operation::Date => DATE,
        Operation::DateAdd => DATE_ADD,
        Operation::DateDiff => DATE_DIFF,
        Operation::Age => AGE,
        Operation::DatePart => DATE_PART,
        Operation::DayOfWeek => DAY_OF_WEEK,
        Operation::StartOf => START_OF,
        Operation::PercentageOf => PERCENTAGE_OF,
    }
}

/// A condition inside an operation: a `when` of an `IF` and the `filter` of a
/// `FOREACH` each take one boolean.
pub fn condition() -> &'static [Signature] {
    CONDITION
}

/// The signatures of a `combine` on the results of a `FOREACH`: the kind of
/// the elements and what the reduction gives.
pub fn combine_signatures(combine: CombineOp) -> &'static [Signature] {
    const SUM: &[Signature] = &[positional(Positional::Any(Kind::Number), Kind::Number)];
    const VERDICTS: &[Signature] = &[positional(Positional::Any(Kind::Boolean), Kind::Boolean)];
    const ONLY: &[Signature] = &[Signature {
        operands: Operands::Elements,
        gives: Gives::Operand,
    }];
    const DISTINCT: &[Signature] = &[row(Operands::Elements, Kind::Array)];
    match combine {
        CombineOp::Add | CombineOp::Min | CombineOp::Max => SUM,
        CombineOp::And | CombineOp::Or => VERDICTS,
        CombineOp::Only => ONLY,
        CombineOp::Distinct => DISTINCT,
    }
}

/// Whether `operands` fit a positional row. An operand is a [`Kind`], or an
/// `Option<Kind>` where `None` is an operand whose kind is not known and
/// that fits wherever a kind is asked.
fn fits<K: Copy + Into<Option<Kind>>>(expected: Positional, operands: &[K]) -> bool {
    let is = |operand: &K, kind: Kind| (*operand).into().is_none_or(|known| known == kind);
    match expected {
        Positional::Each(kind) => !operands.is_empty() && operands.iter().all(|k| is(k, kind)),
        Positional::Any(kind) => operands.iter().all(|k| is(k, kind)),
        Positional::One(kind) => matches!(operands, [only] if is(only, kind)),
        Positional::Two(first, second) => {
            matches!(operands, [a, b] if is(a, first) && is(b, second))
        }
        Positional::Three(kind) => operands.len() == 3 && operands.iter().all(|k| is(k, kind)),
        Positional::Alike => match operands {
            [first, second] => match ((*first).into(), (*second).into()) {
                (Some(first), Some(second)) => first == second,
                _ => true,
            },
            _ => false,
        },
    }
}

/// The positional rows among `rows` that `operands` can still fit, where
/// `None` is an operand whose kind is not known.
fn admitting<'r>(
    rows: &'r [Signature],
    operands: &'r [Option<Kind>],
) -> impl Iterator<Item = &'r Signature> {
    rows.iter()
        .filter(move |signature| match signature.operands {
            Operands::Positional(expected) => fits(expected, operands),
            _ => false,
        })
}

/// Whether a positional row among `rows` can still fit `operands`, of which
/// only some kinds are known (`None` is an unknown one). The type checker
/// asks this at load (rule T6): operands no row admits are wrong whatever
/// the unknown ones turn out to be.
pub fn admits(rows: &[Signature], operands: &[Option<Kind>]) -> bool {
    admitting(rows, operands).next().is_some()
}

/// What the rows that admit `operands` give, when they all give the same:
/// `ADD` of a number and an operand of unknown kind gives a number, and `ADD`
/// of two unknown ones may be a number, a string or an array, so `None`.
pub fn given(rows: &[Signature], operands: &[Option<Kind>]) -> Option<Gives> {
    let mut gives = admitting(rows, operands).map(|signature| signature.gives);
    let first = gives.next()?;
    gives.all(|other| other == first).then_some(first)
}

/// The row among `rows` that `operands` match, where `name` is how the error
/// names what was asked: the operation, or a place inside one such as
/// `FOREACH filter`.
///
/// Only positional rows are held against the kinds. An operation whose rows
/// name their operands another way (`IF`, `IN`, `FOREACH`, `DATE_ADD`) checks
/// them itself, and asking for one here is the same refusal as for kinds that
/// fit no row.
///
/// # Errors
///
/// [`EngineError::UnsupportedOperation`] when the operands match no row,
/// naming `name` and the kinds it was given.
pub fn matching_among(
    rows: &[Signature],
    name: &str,
    operands: &[Kind],
) -> Result<Signature, EngineError> {
    rows.iter()
        .copied()
        .find(|signature| match signature.operands {
            Operands::Positional(expected) => fits(expected, operands),
            _ => false,
        })
        .ok_or_else(|| unsupported(name, operands))
}

/// The signature of `operation` that `operands` match.
///
/// # Errors
///
/// As [`matching_among`], naming the operation.
pub fn matching(operation: Operation, operands: &[Kind]) -> Result<Signature, EngineError> {
    matching_among(signatures(operation), operation.name(), operands)
}

/// The error for operands that match no signature:
/// `ADD is not defined for (date, string)`.
pub fn unsupported(name: &str, operands: &[Kind]) -> EngineError {
    let kinds: Vec<&str> = operands.iter().map(|kind| kind.name()).collect();
    EngineError::UnsupportedOperation {
        operation: name.to_string(),
        operands: kinds.join(", "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_operation_has_a_signature() {
        for operation in Operation::ALL_VARIANTS {
            assert!(
                !signatures(*operation).is_empty(),
                "{} has no signature",
                operation.name()
            );
        }
    }

    #[test]
    fn add_takes_numbers_strings_or_arrays_but_no_mix() {
        use Kind::{Array, Date, Number, String};
        assert_eq!(
            matching(Operation::Add, &[Number, Number])
                .ok()
                .map(|s| s.gives),
            Some(Gives::Kind(Number))
        );
        assert_eq!(
            matching(Operation::Add, &[String, String])
                .ok()
                .map(|s| s.gives),
            Some(Gives::Kind(String))
        );
        assert_eq!(
            matching(Operation::Add, &[Array]).ok().map(|s| s.gives),
            Some(Gives::Kind(Array))
        );
        for operands in [&[Date, String][..], &[Number, String], &[Date, Date], &[]] {
            assert!(matching(Operation::Add, operands).is_err(), "{operands:?}");
        }
    }

    #[test]
    fn the_error_names_the_operation_and_the_operand_kinds() {
        let err = matching(Operation::Add, &[Kind::Date, Kind::String]).unwrap_err();
        assert_eq!(err.to_string(), "ADD is not defined for (date, string)");
    }

    #[test]
    fn an_ordering_takes_two_numbers_or_two_dates() {
        use Kind::{Boolean, Date, Number, String};
        assert!(matching(Operation::LessThan, &[Number, Number]).is_ok());
        assert!(matching(Operation::LessThan, &[Date, Date]).is_ok());
        for operands in [
            &[Number, Date][..],
            &[String, String],
            &[Boolean, Boolean],
            &[Number],
        ] {
            assert!(
                matching(Operation::LessThan, operands).is_err(),
                "{operands:?}"
            );
        }
    }

    #[test]
    fn equals_takes_two_operands_of_one_kind() {
        use Kind::{Boolean, Number, Object, String};
        for kind in [Boolean, Number, String, Object] {
            assert!(matching(Operation::Equals, &[kind, kind]).is_ok(), "{kind}");
        }
        assert!(matching(Operation::Equals, &[Number, String]).is_err());
        assert!(matching(Operation::Equals, &[Boolean, Number]).is_err());
    }

    #[test]
    fn logic_takes_booleans_only() {
        use Kind::{Boolean, Number, String};
        assert!(matching(Operation::And, &[]).is_ok());
        assert!(matching(Operation::Or, &[Boolean, Boolean]).is_ok());
        assert!(matching(Operation::And, &[Boolean, Number]).is_err());
        assert!(matching(Operation::Not, &[Boolean]).is_ok());
        assert!(matching(Operation::Not, &[String]).is_err());
        assert!(matching(Operation::Not, &[]).is_err());
    }

    #[test]
    fn arithmetic_other_than_add_takes_numbers_only() {
        use Kind::{Number, String};
        for operation in [
            Operation::Subtract,
            Operation::Multiply,
            Operation::Divide,
            Operation::Min,
            Operation::Max,
        ] {
            assert!(matching(operation, &[Number, Number, Number]).is_ok());
            assert!(matching(operation, &[String, String]).is_err());
            assert!(matching(operation, &[]).is_err());
        }
        assert!(matching(Operation::Round, &[Number]).is_ok());
        assert!(matching(Operation::Round, &[String]).is_err());
    }

    #[test]
    fn percentage_of_takes_two_numbers_and_gives_a_number() {
        use Kind::{Boolean, Number, String};
        let row = matching(Operation::PercentageOf, &[Number, Number]);
        assert_eq!(row.map(|row| row.gives).ok(), Some(Gives::Kind(Number)));
        assert!(matching(Operation::PercentageOf, &[String, Number]).is_err());
        assert!(matching(Operation::PercentageOf, &[Number, Boolean]).is_err());
        assert!(matching(Operation::PercentageOf, &[Number]).is_err());
        assert!(matching(Operation::PercentageOf, &[Number, Number, Number]).is_err());
    }

    #[test]
    fn a_value_without_a_kind_is_null_unknown_or_untranslatable() {
        assert_eq!(Kind::of(&Value::Null), None);
        assert_eq!(Kind::of(&Value::Unknown(Vec::new())), None);
        assert_eq!(Kind::of(&Value::Int(1)), Some(Kind::Number));
        assert_eq!(
            Kind::of(&Value::Date("2025-01-01".parse().expect("a date"))),
            Some(Kind::Date)
        );
    }

    #[test]
    fn date_takes_exactly_three_numbers() {
        use Kind::Number;
        assert!(matching(Operation::Date, &[Number, Number, Number]).is_ok());
        assert!(matching(Operation::Date, &[Number, Number]).is_err());
        assert!(matching(Operation::Date, &[Number, Number, Number, Number]).is_err());
    }

    #[test]
    fn a_condition_inside_an_operation_is_one_boolean() {
        assert!(matching_among(condition(), "FOREACH filter", &[Kind::Boolean]).is_ok());
        let err = matching_among(condition(), "FOREACH filter", &[Kind::Number]).unwrap_err();
        assert_eq!(
            err.to_string(),
            "FOREACH filter is not defined for (number)"
        );
    }

    #[test]
    fn the_boolean_combines_take_booleans_and_the_numeric_ones_numbers() {
        use Kind::{Boolean, Number};
        for combine in [CombineOp::And, CombineOp::Or] {
            let rows = combine_signatures(combine);
            assert!(matching_among(rows, "combine", &[Boolean, Boolean]).is_ok());
            assert!(matching_among(rows, "combine", &[]).is_ok());
            assert!(matching_among(rows, "combine", &[Number]).is_err());
        }
        for combine in [CombineOp::Add, CombineOp::Min, CombineOp::Max] {
            let rows = combine_signatures(combine);
            assert!(matching_among(rows, "combine", &[Number, Number]).is_ok());
            assert!(matching_among(rows, "combine", &[Boolean]).is_err());
        }
    }

    #[test]
    fn a_row_admits_operands_of_unknown_kind_and_refuses_a_known_wrong_one() {
        use Kind::{Boolean, Date, Number, String};
        let add = signatures(Operation::Add);
        assert!(admits(add, &[None, None]));
        assert!(admits(add, &[Some(Number), None]));
        assert!(admits(add, &[Some(String), None, Some(String)]));
        assert!(!admits(add, &[Some(Number), None, Some(String)]));
        assert!(!admits(add, &[Some(Boolean), None]));
        assert!(!admits(add, &[]));
        let ordering = signatures(Operation::LessThan);
        assert!(admits(ordering, &[None, Some(Date)]));
        assert!(!admits(ordering, &[Some(Number), Some(Date)]));
        assert!(!admits(ordering, &[None, Some(String)]));
        assert!(!admits(ordering, &[None]));
        let equals = signatures(Operation::Equals);
        assert!(admits(equals, &[Some(String), None]));
        assert!(!admits(equals, &[Some(String), Some(Number)]));
        assert!(!admits(equals, &[None, None, None]));
        assert!(admits(signatures(Operation::And), &[]));
        assert!(!admits(signatures(Operation::Not), &[Some(Number)]));
        assert!(admits(
            signatures(Operation::Date),
            &[None, Some(Number), None]
        ));
        assert!(!admits(signatures(Operation::Date), &[None, Some(Number)]));
        // A row that names its operands another way admits no list of kinds.
        assert!(!admits(signatures(Operation::If), &[None]));
    }

    #[test]
    fn the_rows_that_admit_the_operands_give_a_kind_when_they_agree() {
        use Kind::{Boolean, Number, String};
        let add = signatures(Operation::Add);
        assert_eq!(given(add, &[Some(Number), None]), Some(Gives::Kind(Number)));
        assert_eq!(given(add, &[None, Some(String)]), Some(Gives::Kind(String)));
        assert_eq!(given(add, &[None, None]), None);
        assert_eq!(given(add, &[Some(Boolean)]), None);
        // Both rows of an ordering give a boolean, whichever fits.
        assert_eq!(
            given(signatures(Operation::LessThan), &[None, None]),
            Some(Gives::Kind(Boolean))
        );
    }

    #[test]
    fn an_operation_without_positional_rows_matches_no_list_of_kinds() {
        // IF, IN, IS_NULL, LIST and FOREACH name their operands another way
        // and check them themselves.
        for operation in [
            Operation::If,
            Operation::In,
            Operation::IsNull,
            Operation::List,
            Operation::ForEach,
        ] {
            assert!(matching(operation, &[Kind::Boolean]).is_err());
        }
    }
}
