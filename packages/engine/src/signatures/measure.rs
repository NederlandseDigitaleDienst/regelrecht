//! What a number is measured in (RFC-055, "Amounts and units").
//!
//! Every number is money (`amount`), has one unit, or is plain. RFC-055 calls
//! that the number's kind; here it is a [`Measure`], because [`super::Kind`]
//! already names what a value shows at run time. A measure follows from
//! declarations and from the rules below, and a value does not show it, so
//! only the type checker holds operands against these rules (rule U1). The
//! engine at run time does not.
//!
//! The rules are those of RFC-055's tables: [`measures`] names the rule of an
//! operation, and [`measured`] holds operands against it and says what the
//! result is measured in. An operand whose measure is not known fits wherever
//! any measure would, and the result is known only when it is the same for
//! everything the operand could be. Where it is not the same, the result is
//! still one of the measures the rows give ([`Possible`]): days times a number
//! nobody declared is in days or an amount, and neither adds to months.

use crate::article::CombineOp;
use crate::error::EngineError;
use crate::types::Operation;

/// A unit a number that is not money can declare in `type_spec.unit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Unit {
    Years,
    Months,
    Weeks,
    Days,
    /// A share, where 1 is the whole.
    Ratio,
    /// A share, in hundredths.
    Percentage,
}

impl Unit {
    /// The unit a rulework names, or `None` for any other text. The money
    /// units `euro` and `eurocent` of the released schemas are no units here:
    /// money is the type `amount`.
    pub fn parse(name: &str) -> Option<Unit> {
        match name {
            "years" => Some(Unit::Years),
            "months" => Some(Unit::Months),
            "weeks" => Some(Unit::Weeks),
            "days" => Some(Unit::Days),
            "ratio" => Some(Unit::Ratio),
            "percentage" => Some(Unit::Percentage),
            _ => None,
        }
    }

    /// The name of the unit as a rulework declares it.
    pub fn name(self) -> &'static str {
        match self {
            Unit::Years => "years",
            Unit::Months => "months",
            Unit::Weeks => "weeks",
            Unit::Days => "days",
            Unit::Ratio => "ratio",
            Unit::Percentage => "percentage",
        }
    }

    /// Whether the unit measures a duration.
    pub fn is_duration(self) -> bool {
        matches!(self, Unit::Years | Unit::Months | Unit::Weeks | Unit::Days)
    }
}

/// What a number is measured in: RFC-055's kind of a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Measure {
    /// Money, counted in eurocents.
    Amount,
    /// A number in one unit.
    Unit(Unit),
    /// A literal, a count, or a field nobody annotated.
    Plain,
}

impl Measure {
    /// Every measure a number of unknown measure could have.
    pub const ALL: [Measure; 8] = [
        Measure::Amount,
        Measure::Unit(Unit::Years),
        Measure::Unit(Unit::Months),
        Measure::Unit(Unit::Weeks),
        Measure::Unit(Unit::Days),
        Measure::Unit(Unit::Ratio),
        Measure::Unit(Unit::Percentage),
        Measure::Plain,
    ];

    /// How a message names the measure: `amount`, the unit, or
    /// `plain number`.
    pub fn name(self) -> &'static str {
        match self {
            Measure::Amount => "amount",
            Measure::Unit(unit) => unit.name(),
            Measure::Plain => "plain number",
        }
    }

    fn is_duration(self) -> bool {
        matches!(self, Measure::Unit(unit) if unit.is_duration())
    }
}

/// The measures a number can have: one for a number a declaration measures,
/// every one for a number nothing declares, and for the result of an
/// operation over such a number the ones its rows give.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Possible(u16);

impl Possible {
    /// Every measure: nothing is known.
    pub fn any() -> Possible {
        Possible::of(&Measure::ALL)
    }

    /// These measures and no other.
    pub fn of(measures: &[Measure]) -> Possible {
        // One bit per measure, so the sum of the bits is the set.
        let bits = Measure::ALL
            .iter()
            .enumerate()
            .filter(|(_, measure)| measures.contains(measure))
            .map(|(index, _)| 1 << index)
            .sum();
        Possible(bits)
    }

    /// The measures, in the order of [`Measure::ALL`].
    pub fn iter(self) -> impl Iterator<Item = Measure> {
        Measure::ALL
            .into_iter()
            .enumerate()
            .filter(move |(index, _)| self.0 & (1 << index) != 0)
            .map(|(_, measure)| measure)
    }

    /// The measure, when there is one it has to be.
    pub fn known(self) -> Option<Measure> {
        agreed(self.iter())
    }

    /// Whether nothing is known: every measure is possible.
    pub fn is_any(self) -> bool {
        self == Possible::any()
    }

    fn admits(self, measure: Measure) -> bool {
        self.iter().any(|possible| possible == measure)
    }
}

/// One numeric operand as the rules see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quantity {
    /// What it can be measured in: every measure when no declaration says (a
    /// field of a record, a `FOREACH` element, an array item).
    possible: Possible,
    /// Whether it is the literal `0` written in the operation itself, which
    /// is zero in every measure.
    zero: bool,
}

impl Quantity {
    /// An operand with this measure, or of unknown measure for `None`.
    pub fn of(measure: Option<Measure>) -> Quantity {
        Quantity::among(measure.map_or_else(Possible::any, |known| Possible::of(&[known])))
    }

    /// An operand that has one of these measures: the result of an operation
    /// ([`possible`]).
    pub fn among(possible: Possible) -> Quantity {
        Quantity {
            possible,
            zero: false,
        }
    }

    /// The literal `0` written in the operation itself.
    pub fn zero() -> Quantity {
        Quantity {
            possible: Possible::of(&[Measure::Plain]),
            zero: true,
        }
    }

    /// The measure of the operand, when it has to be one.
    fn measure(self) -> Option<Measure> {
        self.possible.known()
    }

    /// What the operand can be.
    fn candidates(self) -> impl Iterator<Item = Addend> {
        let zero = self.zero.then_some(Addend::Zero);
        let measured = self
            .possible
            .iter()
            .filter(move |_| !self.zero)
            .map(Addend::Of);
        zero.into_iter().chain(measured)
    }
}

/// The rule an operation has for the measures of its numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measures {
    /// Operands of one measure, which the result has: `ADD`, `SUBTRACT`,
    /// `MIN`, `MAX` and the elements of a `combine`. A plain number is read
    /// in the unit beside it, and beside an `amount` only the literal `0` is.
    Alike,
    /// As [`Measures::Alike`], and a plain number beside an `amount` is read
    /// as eurocents: the orderings, `EQUALS`, `IN` and the outcomes of `IF`.
    Compared,
    /// RFC-055's table for multiplying.
    Product,
    /// RFC-055's table for dividing: the first operand by the rest.
    Quotient,
    /// The measure of the one operand: `ROUND`, `CEIL`, `FLOOR`.
    Kept,
    /// A percentage and the number it is taken of, in that order:
    /// `PERCENTAGE_OF`. The first is in `percentage` or plain, and the result
    /// has the measure of the second.
    PercentageOf,
    /// Always this measure: `AGE` in years, a plain `DATE_PART`.
    Gives(Measure),
    /// The unit the operation names: `DATE_DIFF` and its `in`
    /// ([`named_unit`]).
    NamedUnit,
    /// Plain numbers only: the year, month and day of `DATE`.
    PlainParts,
    /// Each count plain or in the unit of its name: `DATE_ADD`
    /// ([`count_fits`]).
    Counts,
}

/// The rule of `operation` for the measures of its numbers, or `None` for an
/// operation that takes and gives none.
pub fn measures(operation: Operation) -> Option<Measures> {
    match operation {
        Operation::Add | Operation::Subtract | Operation::Min | Operation::Max => {
            Some(Measures::Alike)
        }
        Operation::Multiply => Some(Measures::Product),
        Operation::Divide => Some(Measures::Quotient),
        Operation::Round | Operation::Ceil | Operation::Floor => Some(Measures::Kept),
        Operation::PercentageOf => Some(Measures::PercentageOf),
        Operation::Equals
        | Operation::NotEquals
        | Operation::GreaterThan
        | Operation::LessThan
        | Operation::GreaterThanOrEqual
        | Operation::LessThanOrEqual
        | Operation::In
        | Operation::NotIn
        | Operation::If => Some(Measures::Compared),
        Operation::Age => Some(Measures::Gives(Measure::Unit(Unit::Years))),
        Operation::DatePart | Operation::DayOfWeek => Some(Measures::Gives(Measure::Plain)),
        Operation::DateDiff => Some(Measures::NamedUnit),
        Operation::Date => Some(Measures::PlainParts),
        Operation::DateAdd => Some(Measures::Counts),
        Operation::IsNull
        | Operation::NotNull
        | Operation::And
        | Operation::Or
        | Operation::Not
        | Operation::List
        | Operation::Record
        | Operation::ForEach
        | Operation::StartOf => None,
    }
}

/// The rule of a `combine` for the measures of the elements it reduces, or
/// `None` for one that reduces no numbers.
pub fn combine_measures(combine: CombineOp) -> Option<Measures> {
    match combine {
        CombineOp::Add | CombineOp::Min | CombineOp::Max => Some(Measures::Alike),
        // The one element as it is.
        CombineOp::Only => Some(Measures::Kept),
        CombineOp::And | CombineOp::Or | CombineOp::Distinct => None,
    }
}

/// The unit `DATE_DIFF` counts in when its `in` is written out, or `None` for
/// text that names none.
pub fn named_unit(name: &str) -> Option<Measure> {
    match Unit::parse(name)? {
        unit @ (Unit::Days | Unit::Months | Unit::Years) => Some(Measure::Unit(unit)),
        Unit::Weeks | Unit::Ratio | Unit::Percentage => None,
    }
}

/// Whether a count of `DATE_ADD` named `part` (`years`, `months`, `weeks` or
/// `days`) takes a number measured in `count`: a plain number, or one in the
/// unit of its name.
pub fn count_fits(part: Unit, count: Measure) -> bool {
    count == Measure::Plain || count == Measure::Unit(part)
}

/// Whether a field measured in `field` takes a value measured in `value`
/// (RFC-055, "Where a value meets a declaration"): an `amount` field takes an
/// amount or a plain number, a field in a unit a number in that unit or a
/// plain number, and a plain field a plain number only.
pub fn field_admits(field: Measure, value: Measure) -> bool {
    field == value || value == Measure::Plain
}

/// What an operand of [`Measures::Alike`] or [`Measures::Compared`] can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Addend {
    /// The literal `0`.
    Zero,
    Of(Measure),
}

impl Addend {
    fn measure(self) -> Measure {
        match self {
            Addend::Zero => Measure::Plain,
            Addend::Of(measure) => measure,
        }
    }
}

/// The rows for adding, subtracting and choosing. `lenient` adds the row of
/// comparing and choosing: a plain number beside an amount.
fn sum(lenient: bool, left: Addend, right: Addend) -> Option<Addend> {
    use Measure::{Amount, Plain};
    match (left, right) {
        (Addend::Zero, other) | (other, Addend::Zero) => Some(other),
        (Addend::Of(a), Addend::Of(b)) => match (a, b) {
            _ if a == b => Some(a),
            (Plain, unit @ Measure::Unit(_)) | (unit @ Measure::Unit(_), Plain) => Some(unit),
            (Plain, Amount) | (Amount, Plain) if lenient => Some(Amount),
            _ => None,
        }
        .map(Addend::Of),
    }
}

/// The table for multiplying, which reads the same in either order.
fn times(left: Measure, right: Measure) -> Option<Measure> {
    use Measure::{Amount, Plain};
    const RATIO: Measure = Measure::Unit(Unit::Ratio);
    match (left, right) {
        // A ratio leaves the measure to the other operand, and so does a
        // plain number, to any operand but a ratio.
        (RATIO, other) | (other, RATIO) => Some(other),
        (Plain, other) | (other, Plain) => Some(other),
        (Amount, duration) | (duration, Amount) if duration.is_duration() => Some(Amount),
        _ => None,
    }
}

/// The table for dividing `dividend` by `divisor`.
fn over(dividend: Measure, divisor: Measure) -> Option<Measure> {
    use Measure::{Amount, Plain};
    const RATIO: Measure = Measure::Unit(Unit::Ratio);
    match (dividend, divisor) {
        // A share of a share is a plain number, and so is a share divided by
        // one.
        (RATIO, Plain | RATIO) => Some(Plain),
        (kept, Plain | RATIO) => Some(kept),
        // How many times the one fits in the other.
        _ if dividend == divisor => Some(Plain),
        (Amount, duration) if duration.is_duration() => Some(Amount),
        _ => None,
    }
}

/// A product or quotient so far: its measure, and whether an amount in it
/// has met a duration. One `MULTIPLY` or `DIVIDE` pairs an amount with at
/// most one duration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Scaled {
    measure: Measure,
    paired: bool,
}

impl Scaled {
    fn step(self, next: Measure, table: fn(Measure, Measure) -> Option<Measure>) -> Option<Scaled> {
        let measure = table(self.measure, next)?;
        let pairs = (self.measure == Measure::Amount && next.is_duration())
            || (self.measure.is_duration() && next == Measure::Amount);
        if pairs && self.paired {
            return None;
        }
        Some(Scaled {
            measure,
            paired: self.paired || pairs,
        })
    }
}

/// Fold `operands` from the first on, over everything each can be. What comes
/// back is every state the operands can end in.
///
/// # Errors
///
/// The index of the first operand no state before it takes, with the
/// measures the operands before it can amount to.
fn fold<S: Copy + PartialEq>(
    operands: &[Quantity],
    start: impl Fn(Addend) -> S,
    step: impl Fn(S, Addend) -> Option<S>,
    shows: impl Fn(S) -> Measure,
) -> Result<Vec<S>, Refused> {
    let mut states: Vec<S> = Vec::new();
    for (index, operand) in operands.iter().enumerate() {
        let mut next: Vec<S> = Vec::new();
        let mut keep = |state: S| {
            if !next.contains(&state) {
                next.push(state);
            }
        };
        if index == 0 {
            operand.candidates().map(&start).for_each(&mut keep);
        } else {
            for state in &states {
                operand
                    .candidates()
                    .filter_map(|candidate| step(*state, candidate))
                    .for_each(&mut keep);
            }
        }
        if next.is_empty() {
            return Err(Refused {
                before: agreed(states.iter().map(|state| shows(*state))),
                operand: operand.measure(),
            });
        }
        states = next;
    }
    Ok(states)
}

/// An operand that fits no row, and what stood before it.
struct Refused {
    before: Option<Measure>,
    operand: Option<Measure>,
}

/// The one measure all of `measures` are, or `None` when they differ or
/// there are none.
fn agreed(mut measures: impl Iterator<Item = Measure>) -> Option<Measure> {
    let first = measures.next()?;
    measures.all(|other| other == first).then_some(first)
}

/// Hold `operands` against `rule`, where `name` is how the error names the
/// operation. What comes back is the measure of the result, or `None` when
/// that depends on an operand whose measure is not known, or when the rule
/// gives no number.
///
/// Operands that are no numbers have no measure and are left out by the
/// caller.
///
/// # Errors
///
/// As [`possible`].
pub fn measured(
    rule: Measures,
    name: &str,
    operands: &[Quantity],
) -> Result<Option<Measure>, EngineError> {
    possible(rule, name, operands).map(Possible::known)
}

/// As [`measured`], and where the measure of the result is not known, the
/// measures it can have: what the rows give for everything the operands can
/// be. A rule that gives no number makes no claim, so every measure.
///
/// # Errors
///
/// [`EngineError::UnitMismatch`] when the measures match no row of the rule,
/// whatever the operands of unknown measure turn out to be.
pub fn possible(
    rule: Measures,
    name: &str,
    operands: &[Quantity],
) -> Result<Possible, EngineError> {
    let label = |measure: Option<Measure>| measure.map_or("number", Measure::name).to_string();
    let mismatch = |refused: Refused| EngineError::UnitMismatch {
        operation: name.to_string(),
        left: label(refused.before),
        right: label(refused.operand),
    };
    let among = |measures: Vec<Measure>| Possible::of(&measures);
    match rule {
        Measures::Alike | Measures::Compared => {
            let lenient = rule == Measures::Compared;
            let sums = fold(
                operands,
                |first| first,
                |so_far, next| sum(lenient, so_far, next),
                Addend::measure,
            )
            .map_err(mismatch)?;
            Ok(among(sums.into_iter().map(Addend::measure).collect()))
        }
        Measures::Product | Measures::Quotient => {
            let table = if rule == Measures::Product {
                times
            } else {
                over
            };
            let results = fold(
                operands,
                |first| Scaled {
                    measure: first.measure(),
                    paired: false,
                },
                |so_far, next| so_far.step(next.measure(), table),
                |scaled| scaled.measure,
            )
            .map_err(mismatch)?;
            Ok(among(
                results.into_iter().map(|scaled| scaled.measure).collect(),
            ))
        }
        Measures::Kept => Ok(match operands {
            [only] => only.possible,
            _ => Possible::any(),
        }),
        Measures::PercentageOf => {
            const PERCENTAGE: Measure = Measure::Unit(Unit::Percentage);
            let [percentage, of] = operands else {
                return Ok(Possible::any());
            };
            if percentage.possible.admits(PERCENTAGE) || percentage.possible.admits(Measure::Plain)
            {
                Ok(of.possible)
            } else {
                Err(mismatch(Refused {
                    before: Some(PERCENTAGE),
                    operand: percentage.measure(),
                }))
            }
        }
        Measures::Gives(measure) => Ok(Possible::of(&[measure])),
        Measures::PlainParts => {
            match operands
                .iter()
                .find(|operand| !operand.possible.admits(Measure::Plain))
            {
                Some(part) => Err(mismatch(Refused {
                    before: Some(Measure::Plain),
                    operand: part.measure(),
                })),
                None => Ok(Possible::any()),
            }
        }
        Measures::NamedUnit | Measures::Counts => Ok(Possible::any()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AMOUNT: Option<Measure> = Some(Measure::Amount);
    const PLAIN: Option<Measure> = Some(Measure::Plain);
    const YEARS: Option<Measure> = Some(Measure::Unit(Unit::Years));
    const MONTHS: Option<Measure> = Some(Measure::Unit(Unit::Months));
    const DAYS: Option<Measure> = Some(Measure::Unit(Unit::Days));
    const RATIO: Option<Measure> = Some(Measure::Unit(Unit::Ratio));
    const PERCENTAGE: Option<Measure> = Some(Measure::Unit(Unit::Percentage));
    const UNKNOWN: Option<Measure> = None;

    /// What `rule` gives for operands of these measures, none of them a
    /// literal zero; `Err(())` for a mismatch.
    fn give(rule: Measures, operands: &[Option<Measure>]) -> Result<Option<Measure>, ()> {
        let operands: Vec<Quantity> = operands.iter().copied().map(Quantity::of).collect();
        measured(rule, "OP", &operands).map_err(|_| ())
    }

    #[test]
    fn every_operation_on_numbers_has_a_rule_for_their_measures() {
        use crate::signatures::{Gives, Kind, Operands, Positional, signatures};
        for operation in Operation::ALL_VARIANTS {
            let on_numbers = signatures(*operation).iter().any(|row| {
                row.gives == Gives::Kind(Kind::Number)
                    || matches!(
                        row.operands,
                        Operands::Positional(
                            Positional::Each(Kind::Number)
                                | Positional::Two(Kind::Number, Kind::Number)
                                | Positional::Three(Kind::Number)
                        ) | Operands::DateAndCounts
                    )
            });
            if on_numbers {
                assert!(measures(*operation).is_some(), "{}", operation.name());
            }
        }
    }

    #[test]
    fn adding_takes_operands_of_one_measure() {
        let alike = |operands: &[Option<Measure>]| give(Measures::Alike, operands);
        assert_eq!(alike(&[AMOUNT, AMOUNT]), Ok(AMOUNT));
        assert_eq!(alike(&[DAYS, DAYS, DAYS]), Ok(DAYS));
        assert_eq!(alike(&[PLAIN, PLAIN]), Ok(PLAIN));
        // A plain number is read in the unit beside it, in either order.
        assert_eq!(alike(&[PLAIN, RATIO]), Ok(RATIO));
        assert_eq!(alike(&[DAYS, PLAIN]), Ok(DAYS));
        for mixed in [
            &[DAYS, MONTHS][..],
            &[RATIO, PERCENTAGE],
            &[AMOUNT, DAYS],
            &[AMOUNT, PLAIN],
            &[PLAIN, AMOUNT],
            &[PLAIN, PLAIN, AMOUNT],
            &[DAYS, PLAIN, MONTHS],
        ] {
            assert_eq!(alike(mixed), Err(()), "{mixed:?}");
        }
    }

    #[test]
    fn beside_an_amount_only_the_literal_zero_adds() {
        let amount = Quantity::of(AMOUNT);
        let alike = |operands: &[Quantity]| measured(Measures::Alike, "MAX", operands).ok();
        assert_eq!(alike(&[Quantity::zero(), amount]), Some(AMOUNT));
        assert_eq!(alike(&[amount, Quantity::zero()]), Some(AMOUNT));
        assert_eq!(alike(&[Quantity::zero(), Quantity::of(DAYS)]), Some(DAYS));
        assert_eq!(alike(&[Quantity::zero(), Quantity::zero()]), Some(PLAIN));
        // A plain number that is not written as zero does not.
        assert_eq!(alike(&[Quantity::of(PLAIN), amount]), None);
        // The zero says nothing about an operand of unknown measure.
        assert_eq!(
            alike(&[Quantity::zero(), Quantity::of(UNKNOWN)]),
            Some(UNKNOWN)
        );
    }

    #[test]
    fn comparing_and_choosing_read_a_plain_number_beside_an_amount_as_eurocents() {
        let compared = |operands: &[Option<Measure>]| give(Measures::Compared, operands);
        assert_eq!(compared(&[AMOUNT, PLAIN]), Ok(AMOUNT));
        assert_eq!(compared(&[PLAIN, AMOUNT, AMOUNT]), Ok(AMOUNT));
        assert_eq!(compared(&[YEARS, PLAIN]), Ok(YEARS));
        assert_eq!(compared(&[AMOUNT, YEARS]), Err(()));
        assert_eq!(compared(&[RATIO, PERCENTAGE]), Err(()));
        assert_eq!(compared(&[MONTHS, YEARS]), Err(()));
    }

    #[test]
    fn an_operand_of_unknown_measure_fits_every_row() {
        let alike = |operands: &[Option<Measure>]| give(Measures::Alike, operands);
        // Unlike a plain number, it passes beside an amount, and the result
        // has the measure the other operands give.
        assert_eq!(alike(&[AMOUNT, UNKNOWN]), Ok(AMOUNT));
        assert_eq!(alike(&[UNKNOWN, DAYS]), Ok(DAYS));
        // Beside plain numbers only, it may be plain or have a unit.
        assert_eq!(alike(&[UNKNOWN, PLAIN]), Ok(UNKNOWN));
        assert_eq!(alike(&[UNKNOWN, UNKNOWN]), Ok(UNKNOWN));
        // It does not hide a mismatch among the others.
        assert_eq!(alike(&[AMOUNT, UNKNOWN, DAYS]), Err(()));
        assert_eq!(alike(&[PLAIN, UNKNOWN, AMOUNT]), Err(()));
        assert_eq!(give(Measures::Product, &[UNKNOWN, PLAIN]), Ok(UNKNOWN));
        assert_eq!(give(Measures::Product, &[UNKNOWN, AMOUNT]), Ok(AMOUNT));
        assert_eq!(
            give(Measures::Product, &[UNKNOWN, PERCENTAGE]),
            Ok(PERCENTAGE)
        );
        assert_eq!(give(Measures::Product, &[AMOUNT, UNKNOWN, AMOUNT]), Err(()));
        assert_eq!(give(Measures::Quotient, &[AMOUNT, UNKNOWN]), Ok(UNKNOWN));
        assert_eq!(give(Measures::Quotient, &[UNKNOWN, AMOUNT]), Ok(PLAIN));
    }

    /// The measures of RFC-055's two tables, in the order of their columns.
    const COLUMNS: [Option<Measure>; 5] = [AMOUNT, MONTHS, RATIO, PERCENTAGE, PLAIN];

    /// What `rule` can give for these operands; `Err(())` for a mismatch.
    fn can_give(rule: Measures, operands: &[Quantity]) -> Result<Vec<Measure>, ()> {
        possible(rule, "OP", operands)
            .map(|possible| possible.iter().collect())
            .map_err(|_| ())
    }

    /// As [`possible`], without the error.
    fn set(rule: Measures, operands: &[Quantity]) -> Result<Possible, ()> {
        possible(rule, "OP", operands).map_err(|_| ())
    }

    #[test]
    fn the_measures_a_number_can_have_are_a_set() {
        let days = Measure::Unit(Unit::Days);
        let both = Possible::of(&[Measure::Plain, days]);
        // In the order of the measures, whatever order they are given in.
        assert_eq!(both.iter().collect::<Vec<_>>(), vec![days, Measure::Plain]);
        assert_eq!(both.known(), None);
        assert!(!both.is_any());
        assert_eq!(Possible::of(&[days]).known(), Some(days));
        assert_eq!(Possible::of(&[days, days]).known(), Some(days));
        assert_eq!(Possible::of(&[]).known(), None);
        assert!(Possible::any().is_any());
        assert_eq!(Possible::any().iter().count(), Measure::ALL.len());
        assert_eq!(Possible::any().known(), None);
    }

    #[test]
    fn a_result_of_unknown_measure_is_one_of_what_the_rows_give() {
        let days = Measure::Unit(Unit::Days);
        let months = Measure::Unit(Unit::Months);
        let of = Quantity::of;
        // Days times a number nobody declared: in days when that number is
        // plain or a ratio, an amount when it is one.
        let product = possible(Measures::Product, "OP", &[of(DAYS), of(UNKNOWN)]).unwrap();
        assert_eq!(
            product.iter().collect::<Vec<_>>(),
            vec![Measure::Amount, days]
        );
        // Neither adds to months, and neither is ordered against them.
        let beside_months = [Quantity::among(product), of(MONTHS)];
        assert_eq!(can_give(Measures::Alike, &beside_months), Err(()));
        assert_eq!(can_give(Measures::Compared, &beside_months), Err(()));
        // Both fit beside the measure they can be; the sum is then that one.
        let beside_days = [Quantity::among(product), of(DAYS)];
        assert_eq!(can_give(Measures::Alike, &beside_days), Ok(vec![days]));
        // Days divided by such a number are in days or plain: how many times
        // the one fits in the other. A plain number adds to months.
        let quotient = possible(Measures::Quotient, "OP", &[of(DAYS), of(UNKNOWN)]).unwrap();
        assert_eq!(
            quotient.iter().collect::<Vec<_>>(),
            vec![days, Measure::Plain]
        );
        assert_eq!(
            can_give(Measures::Alike, &[Quantity::among(quotient), of(MONTHS)]),
            Ok(vec![months])
        );
        // Rounding keeps what the number can be, and so does the `of` of a
        // percentage.
        assert_eq!(
            set(Measures::Kept, &[Quantity::among(product)]),
            Ok(product)
        );
        assert_eq!(
            set(
                Measures::PercentageOf,
                &[of(PLAIN), Quantity::among(product)]
            ),
            Ok(product)
        );
        // A rule that gives no number, or reads none, claims nothing.
        assert_eq!(set(Measures::Kept, &[]), Ok(Possible::any()));
        assert_eq!(
            set(Measures::PercentageOf, &[of(PLAIN)]),
            Ok(Possible::any())
        );
        for rule in [Measures::NamedUnit, Measures::Counts, Measures::PlainParts] {
            assert_eq!(set(rule, &[of(PLAIN)]), Ok(Possible::any()));
        }
    }

    #[test]
    fn a_number_that_cannot_be_what_a_rule_asks_is_refused() {
        let of = Quantity::of;
        let product = possible(Measures::Product, "OP", &[of(DAYS), of(UNKNOWN)]).unwrap();
        // Days or an amount is no percentage and no plain number.
        assert_eq!(
            can_give(
                Measures::PercentageOf,
                &[Quantity::among(product), of(AMOUNT)]
            ),
            Err(())
        );
        assert_eq!(
            can_give(Measures::PlainParts, &[of(PLAIN), Quantity::among(product)]),
            Err(())
        );
        // Days or plain may be plain.
        let quotient = possible(Measures::Quotient, "OP", &[of(DAYS), of(UNKNOWN)]).unwrap();
        assert!(
            can_give(
                Measures::PercentageOf,
                &[Quantity::among(quotient), of(AMOUNT)]
            )
            .is_ok()
        );
        assert!(can_give(Measures::PlainParts, &[Quantity::among(quotient)]).is_ok());
        // The literal zero stays zero in every measure beside such a number.
        assert_eq!(
            can_give(
                Measures::Alike,
                &[Quantity::zero(), Quantity::among(product)]
            ),
            Ok(product.iter().collect())
        );
    }

    #[test]
    fn multiplying_follows_the_table_in_either_order() {
        let error = Err(());
        let table = [
            [error, Ok(AMOUNT), Ok(AMOUNT), error, Ok(AMOUNT)],
            [Ok(AMOUNT), error, Ok(MONTHS), error, Ok(MONTHS)],
            [Ok(AMOUNT), Ok(MONTHS), Ok(RATIO), Ok(PERCENTAGE), Ok(PLAIN)],
            [error, error, Ok(PERCENTAGE), error, Ok(PERCENTAGE)],
            [Ok(AMOUNT), Ok(MONTHS), Ok(PLAIN), Ok(PERCENTAGE), Ok(PLAIN)],
        ];
        for (row, left) in COLUMNS.into_iter().enumerate() {
            for (column, right) in COLUMNS.into_iter().enumerate() {
                assert_eq!(
                    give(Measures::Product, &[left, right]),
                    table[row][column],
                    "{left:?} x {right:?}"
                );
                assert_eq!(
                    give(Measures::Product, &[right, left]),
                    table[row][column],
                    "{right:?} x {left:?}"
                );
            }
        }
        // Two durations do not multiply, in one unit or two.
        assert_eq!(give(Measures::Product, &[MONTHS, YEARS]), error);
    }

    #[test]
    fn dividing_follows_the_table() {
        let error = Err(());
        let table = [
            [Ok(PLAIN), Ok(AMOUNT), Ok(AMOUNT), error, Ok(AMOUNT)],
            [error, Ok(PLAIN), Ok(MONTHS), error, Ok(MONTHS)],
            [error, error, Ok(PLAIN), error, Ok(PLAIN)],
            [error, error, Ok(PERCENTAGE), Ok(PLAIN), Ok(PERCENTAGE)],
            [error, error, Ok(PLAIN), error, Ok(PLAIN)],
        ];
        for (row, dividend) in COLUMNS.into_iter().enumerate() {
            for (column, divisor) in COLUMNS.into_iter().enumerate() {
                assert_eq!(
                    give(Measures::Quotient, &[dividend, divisor]),
                    table[row][column],
                    "{dividend:?} / {divisor:?}"
                );
            }
        }
        // A duration divides by the same unit only.
        assert_eq!(give(Measures::Quotient, &[YEARS, MONTHS]), error);
    }

    #[test]
    fn one_product_or_quotient_pairs_an_amount_with_one_duration() {
        for operands in [
            &[AMOUNT, DAYS, DAYS][..],
            &[DAYS, AMOUNT, DAYS],
            &[AMOUNT, DAYS, RATIO, MONTHS],
        ] {
            assert_eq!(give(Measures::Product, operands), Err(()), "{operands:?}");
        }
        assert_eq!(give(Measures::Product, &[DAYS, RATIO, AMOUNT]), Ok(AMOUNT));
        assert_eq!(give(Measures::Quotient, &[AMOUNT, MONTHS]), Ok(AMOUNT));
        assert_eq!(give(Measures::Quotient, &[AMOUNT, MONTHS, MONTHS]), Err(()));
        // The first amount divided by the second is plain, and a plain number
        // does not divide by an amount.
        assert_eq!(give(Measures::Quotient, &[AMOUNT, AMOUNT, AMOUNT]), Err(()));
    }

    #[test]
    fn rounding_keeps_the_measure_and_the_date_operations_give_theirs() {
        assert_eq!(give(Measures::Kept, &[AMOUNT]), Ok(AMOUNT));
        assert_eq!(give(Measures::Kept, &[UNKNOWN]), Ok(UNKNOWN));
        assert_eq!(measures(Operation::Round), Some(Measures::Kept));
        assert_eq!(
            measures(Operation::Age),
            Some(Measures::Gives(Measure::Unit(Unit::Years)))
        );
        assert_eq!(
            measures(Operation::DatePart),
            Some(Measures::Gives(Measure::Plain))
        );
        assert_eq!(
            measures(Operation::DayOfWeek),
            Some(Measures::Gives(Measure::Plain))
        );
        assert_eq!(named_unit("days"), DAYS);
        assert_eq!(named_unit("months"), MONTHS);
        assert_eq!(named_unit("years"), YEARS);
        assert_eq!(named_unit("weeks"), None);
        assert_eq!(named_unit("eons"), None);
    }

    #[test]
    fn a_percentage_of_a_number_has_the_measure_of_that_number() {
        let of = |percentage, of| give(Measures::PercentageOf, &[percentage, of]);
        // The percentage is in `percentage` or plain, and `of` is anything.
        for percentage in [PERCENTAGE, PLAIN, UNKNOWN] {
            for measure in [AMOUNT, MONTHS, RATIO, PERCENTAGE, PLAIN, UNKNOWN] {
                assert_eq!(of(percentage, measure), Ok(measure), "{percentage:?}");
            }
        }
        // A ratio of 0.21 would be read as 0.21 percent.
        for percentage in [AMOUNT, YEARS, MONTHS, DAYS, RATIO] {
            assert_eq!(of(percentage, AMOUNT), Err(()), "{percentage:?}");
            assert_eq!(of(percentage, UNKNOWN), Err(()), "{percentage:?}");
        }
        assert_eq!(
            measures(Operation::PercentageOf),
            Some(Measures::PercentageOf)
        );
    }

    #[test]
    fn the_error_of_a_percentage_names_what_was_given_as_one() {
        let operands = [Quantity::of(RATIO), Quantity::of(AMOUNT)];
        let Err(error) = measured(Measures::PercentageOf, "PERCENTAGE_OF", &operands) else {
            panic!("a ratio is taken as a percentage");
        };
        assert_eq!(
            error.to_string(),
            "Unit mismatch in PERCENTAGE_OF: cannot combine percentage and ratio"
        );
    }

    #[test]
    fn the_parts_of_a_date_are_plain_and_a_count_is_plain_or_in_its_unit() {
        assert_eq!(
            give(Measures::PlainParts, &[PLAIN, UNKNOWN, PLAIN]),
            Ok(None)
        );
        assert_eq!(give(Measures::PlainParts, &[PLAIN, AMOUNT, PLAIN]), Err(()));
        assert_eq!(give(Measures::PlainParts, &[YEARS, PLAIN, PLAIN]), Err(()));
        assert!(count_fits(Unit::Months, Measure::Plain));
        assert!(count_fits(Unit::Months, Measure::Unit(Unit::Months)));
        assert!(!count_fits(Unit::Months, Measure::Unit(Unit::Weeks)));
        assert!(!count_fits(Unit::Months, Measure::Amount));
    }

    #[test]
    fn a_field_takes_its_own_measure_or_a_plain_number() {
        use Measure::{Amount, Plain};
        let years = Measure::Unit(Unit::Years);
        assert!(field_admits(Amount, Amount));
        assert!(field_admits(Amount, Plain));
        assert!(field_admits(years, years));
        assert!(field_admits(years, Plain));
        assert!(field_admits(Plain, Plain));
        assert!(!field_admits(Plain, Amount));
        assert!(!field_admits(Plain, years));
        assert!(!field_admits(Amount, years));
        assert!(!field_admits(years, Measure::Unit(Unit::Months)));
    }

    #[test]
    fn the_error_names_the_operation_and_the_measures() {
        let operands = [
            Quantity::of(Some(Measure::Unit(Unit::Months))),
            Quantity::of(DAYS),
        ];
        let Err(error) = measured(Measures::Alike, "ADD", &operands) else {
            panic!("months and days add");
        };
        assert_eq!(
            error.to_string(),
            "Unit mismatch in ADD: cannot combine months and days"
        );
    }

    #[test]
    fn a_money_unit_of_the_released_schemas_is_no_unit() {
        assert_eq!(Unit::parse("eurocent"), None);
        assert_eq!(Unit::parse("euro"), None);
        assert_eq!(Unit::parse("ratio"), Some(Unit::Ratio));
    }

    #[test]
    fn a_unit_is_parsed_from_the_name_a_rulework_declares_it_by() {
        for unit in [
            Unit::Years,
            Unit::Months,
            Unit::Weeks,
            Unit::Days,
            Unit::Ratio,
            Unit::Percentage,
        ] {
            assert_eq!(Unit::parse(unit.name()), Some(unit));
        }
        assert_eq!(Unit::parse("Days"), None);
    }
}
