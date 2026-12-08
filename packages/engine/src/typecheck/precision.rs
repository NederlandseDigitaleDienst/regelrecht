//! What the type checker knows about the decimals of a number, and the rules
//! that hold it (RFC-055, "Precision"): P1 for a declared `precision` the
//! expression of its output cannot keep, and P2 for an output that ends in a
//! division with no rounding after it. A division by a number written out
//! that divides evenly, such as `100`, counts its decimals and is no such
//! division for either rule: centimetres over `100` are metres, and no legal
//! text rounds that.
//!
//! The engine refuses a number with more decimals than its field declares
//! when it runs ([`crate::declared::keep_precision`]). The checker reports it
//! at load where the expression already shows that the value can have more:
//! a division, or a product with a number such as `0.3693`, with no `ROUND`,
//! `CEIL` or `FLOOR` after it. It follows what the rulework writes out and
//! claims nothing about a field: `$inkomen` shows no decimals, whatever it
//! holds when the rulework runs. Nor about the result of a `FOREACH`.
//!
//! A written number is followed by how often two and five divide it, the
//! primes of ten, because that is what decides the decimals of a product:
//! `0.25` holds two twice in its denominator, so a product with it can have
//! two decimals, and `MULTIPLY [ROUND(x, 2), 100]` has none.

use super::measures::Target;
use super::{ArticleChecker, Info, Rule};
use crate::article::{ActionOperation, ActionValue};
use crate::diagnostic::Severity;
use crate::types::{Operation, Value};
use regelrecht_law_model::Number;

/// What to do about a value that does not keep the declared precision, for
/// the end of a message.
const REMEDY: &str = "round where the legal text says how, or declare no precision";

/// How often the primes of ten divide a number at the least, as far as the
/// expression shows: negative for a prime in the denominator. A value has as
/// many decimals as the larger of the two counts below zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Powers {
    twos: i64,
    fives: i64,
}

impl Powers {
    /// The powers of a number rounded to `precision` decimals.
    fn rounded_to(precision: i64) -> Powers {
        let count = precision.saturating_neg();
        Powers {
            twos: count,
            fives: count,
        }
    }

    fn times(self, other: Powers) -> Powers {
        Powers {
            twos: self.twos.saturating_add(other.twos),
            fives: self.fives.saturating_add(other.fives),
        }
    }

    fn divided_by(self, other: Powers) -> Powers {
        Powers {
            twos: self.twos.saturating_sub(other.twos),
            fives: self.fives.saturating_sub(other.fives),
        }
    }

    /// The powers of a sum, or of either of two values: what both hold.
    fn beside(self, other: Powers) -> Powers {
        Powers {
            twos: self.twos.min(other.twos),
            fives: self.fives.min(other.fives),
        }
    }

    /// The decimals a number with these powers can have.
    fn decimals(self) -> i64 {
        self.twos.min(self.fives).saturating_neg().max(0)
    }
}

/// The decimals an expression shows its value can have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decimals {
    /// As many as the powers say; none for [`Powers::default`], which is
    /// also what an expression that shows nothing has.
    Counted(Powers),
    /// Any number of them: the result of a division that is not rounded.
    Unbounded,
}

impl Default for Decimals {
    fn default() -> Self {
        Decimals::Counted(Powers::default())
    }
}

/// What an expression shows about the decimals of its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Shown {
    decimals: Decimals,
    /// Set for a number the rulework writes out by which a division gives a
    /// finite decimal: `100` and `0.5`, and not `12` or `3`.
    divides_evenly: bool,
}

impl Shown {
    /// A number the rulework writes out, in an operation or a definition.
    pub(super) fn literal(value: &Value) -> Shown {
        let number = match value {
            Value::Int(number) => Number::from(*number),
            Value::Decimal(number) => number.clone(),
            _ => return Shown::default(),
        };
        let (Some(twos), Some(fives)) = (number.factors_of(2), number.factors_of(5)) else {
            // Zero: no decimals, and no divisor.
            return Shown::default();
        };
        if number.decimal_places().is_none() {
            return Shown {
                decimals: Decimals::Unbounded,
                divides_evenly: false,
            };
        }
        let divides_evenly = Number::one()
            .checked_div(&number)
            .is_some_and(|inverse| inverse.decimal_places().is_some());
        Shown {
            decimals: Decimals::Counted(Powers { twos, fives }),
            divides_evenly,
        }
    }

    /// This value after `ROUND`, `CEIL` or `FLOOR` to `precision` decimals.
    /// A value that already shows no more decimals than that is left as it
    /// is, so the rounding adds none: `ROUND` of a half to two decimals has
    /// one.
    pub(super) fn rounded(self, precision: i64) -> Shown {
        let rounded = Powers::rounded_to(precision);
        match self.decimals {
            Decimals::Counted(powers)
                if powers.twos >= rounded.twos && powers.fives >= rounded.fives =>
            {
                Shown::counted(powers)
            }
            _ => Shown::counted(rounded),
        }
    }

    fn counted(powers: Powers) -> Shown {
        Shown {
            decimals: Decimals::Counted(powers),
            divides_evenly: false,
        }
    }

    fn unbounded() -> Shown {
        Shown {
            decimals: Decimals::Unbounded,
            divides_evenly: false,
        }
    }

    /// What the result of `operation` over `operands` shows. An operation
    /// that is no arithmetic shows nothing.
    pub(super) fn of_operation(operation: Operation, operands: &[Shown]) -> Shown {
        match operation {
            Operation::Add | Operation::Subtract | Operation::Min | Operation::Max => {
                Shown::either(operands)
            }
            Operation::Multiply => Shown::product(operands),
            Operation::Divide => Shown::quotient(operands),
            // What the operand shows, for [`Shown::rounded`] to round.
            Operation::Round | Operation::Ceil | Operation::Floor => Shown::either(operands),
            _ => Shown::default(),
        }
    }

    /// One of `values`, or their sum or difference: the decimals of the one
    /// that shows most.
    pub(super) fn either(values: &[Shown]) -> Shown {
        let mut powers: Option<Powers> = None;
        for value in values {
            match value.decimals {
                Decimals::Unbounded => return Shown::unbounded(),
                Decimals::Counted(counted) => {
                    powers = Some(powers.map_or(counted, |held| held.beside(counted)));
                }
            }
        }
        Shown::counted(powers.unwrap_or_default())
    }

    /// A product. One with an unrounded division shows nothing: `X ÷ 12 ×
    /// 12` is `X`.
    fn product(factors: &[Shown]) -> Shown {
        let mut powers = Powers::default();
        for factor in factors {
            match factor.decimals {
                Decimals::Unbounded => return Shown::default(),
                Decimals::Counted(counted) => powers = powers.times(counted),
            }
        }
        Shown::counted(powers)
    }

    /// A division of the first operand by the others. Only a division by
    /// numbers written out that divide evenly keeps count of the decimals.
    fn quotient(operands: &[Shown]) -> Shown {
        let Some((dividend, divisors)) = operands.split_first() else {
            return Shown::default();
        };
        let Decimals::Counted(mut powers) = dividend.decimals else {
            return Shown::unbounded();
        };
        for divisor in divisors {
            match divisor.decimals {
                Decimals::Counted(counted) if divisor.divides_evenly => {
                    powers = powers.divided_by(counted);
                }
                _ => return Shown::unbounded(),
            }
        }
        Shown::counted(powers)
    }

    /// Why a value that shows this does not keep `precision` decimals, or
    /// `None` when nothing shows that it does not. A negative `precision`
    /// (whole tens or hundreds) is held only against an unrounded division:
    /// a field shows no decimals, and no round tens either.
    fn exceeds(self, precision: i64) -> Option<String> {
        match self.decimals {
            Decimals::Unbounded => Some(
                "divides with no ROUND, CEIL or FLOOR after it, so it can have any number of \
                 decimals"
                    .to_string(),
            ),
            Decimals::Counted(powers) => {
                let decimals = powers.decimals();
                (precision >= 0 && decimals > precision).then(|| {
                    let noun = if decimals == 1 { "decimal" } else { "decimals" };
                    format!("can have {decimals} {noun}, with no ROUND, CEIL or FLOOR after it")
                })
            }
        }
    }
}

impl ArticleChecker<'_, '_> {
    /// P1 and P2 for `value`, the result of `expr`, assigned to an output
    /// that declares `target`.
    ///
    /// P1 refuses the rulework: the engine would refuse the value when it
    /// runs, for every case in which the decimals are there. P2 is a
    /// warning whatever the output declares, for a division whose result
    /// can have any number of decimals, and is left out where P1 already
    /// names the same division.
    pub(super) fn check_precision(&mut self, expr: &ActionValue, target: Target, value: &Info) {
        if !target.ty.is_numeric() {
            return;
        }
        let shown = value.measured.shown;
        if let Some(precision) = target.precision
            && let Some(reason) = shown.exceeds(precision)
        {
            let describe = &value.describe;
            self.record(
                Severity::Error,
                Rule::P1,
                format!("output declares precision {precision} and {describe} {reason}; {REMEDY}"),
            );
            return;
        }
        let ends_in_division = matches!(
            expr,
            ActionValue::Operation(op) if matches!(op.as_ref(), ActionOperation::Divide { .. })
        );
        if ends_in_division && shown.decimals == Decimals::Unbounded {
            self.record(
                Severity::Warning,
                Rule::P2,
                "the output ends in a division with no ROUND, CEIL or FLOOR after it; the legal \
                 text usually prescribes a rounding"
                    .to_string(),
            );
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::super::tests::{check, check_defined, rules};
    use super::super::{Finding, check_law};
    use super::*;
    use crate::article::{ArticleBasedLaw, LawLoad};

    /// A fictional allowance: an income and a number of months around one
    /// action for the output `toeslag`, which declares `declared` under
    /// `type_spec` (`precision: 0`), or nothing for an empty string.
    fn execution(declared: &str, action: &str) -> String {
        let type_spec = if declared.is_empty() {
            String::new()
        } else {
            format!("\n    type_spec:\n      {declared}")
        };
        format!(
            r#"
input:
  - name: inkomen
    type: number
    source: {{}}
  - name: maanden
    type: number
    source: {{}}
  - name: centimeters
    type: number
    type_spec:
      precision: 0
    source: {{}}
output:
  - name: toeslag
    type: number{type_spec}
actions:
  - output: toeslag
{action}"#
        )
    }

    /// `operation` over `values`, as the value of the action.
    fn values(operation: &str, values: &[&str]) -> String {
        let listed: String = values
            .iter()
            .map(|value| format!("        - {value}\n"))
            .collect();
        format!("    value:\n      operation: {operation}\n      values:\n{listed}")
    }

    /// `rounding` (`ROUND`, `CEIL`, `FLOOR`) to `precision` decimals over
    /// `operation` over `operands`, as the value of the action.
    fn rounded(rounding: &str, precision: i64, operation: &str, operands: &[&str]) -> String {
        let listed: String = operands
            .iter()
            .map(|value| format!("          - {value}\n"))
            .collect();
        format!(
            "    value:\n      operation: {rounding}\n      precision: {precision}\n      \
             value:\n        operation: {operation}\n        values:\n{listed}"
        )
    }

    fn findings(declared: &str, action: &str) -> Vec<Finding> {
        check(&execution(declared, action))
    }

    fn assert_clean(declared: &str, action: &str) {
        let findings = findings(declared, action);
        assert!(findings.is_empty(), "{action}: {findings:#?}");
    }

    /// The one finding, which is under `rule`, has `severity` and says
    /// `needle`.
    fn assert_one(found: &[Finding], rule: Rule, severity: Severity, needle: &str) {
        assert_eq!(rules(found), vec![rule], "{found:#?}");
        assert_eq!(found[0].severity, severity, "{found:#?}");
        assert!(found[0].message.contains(needle), "{found:#?}");
        assert_eq!(found[0].location.to_string(), "output 'toeslag'");
    }

    #[test]
    fn p1_a_division_cannot_keep_a_declared_precision() {
        let division = values("DIVIDE", &["$inkomen", "$maanden"]);
        for declared in ["precision: 0", "precision: 2", "precision: 6"] {
            let found = findings(declared, &division);
            assert_one(
                &found,
                Rule::P1,
                Severity::Error,
                "the DIVIDE divides with no ROUND",
            );
            assert!(found[0].refuses());
            let declares = declared.replace(':', "");
            assert!(
                found[0]
                    .message
                    .starts_with(&format!("output declares {declares} and"))
            );
        }
        // By a number written out that does not divide evenly, too.
        let twelfth = values("DIVIDE", &["$inkomen", "12"]);
        assert_one(
            &findings("precision: 2", &twelfth),
            Rule::P1,
            Severity::Error,
            "any number of decimals",
        );
    }

    #[test]
    fn p1_a_product_with_a_number_of_more_decimals_cannot_keep_a_declared_precision() {
        let product = values("MULTIPLY", &["$inkomen", "0.3693"]);
        assert_one(
            &findings("precision: 0", &product),
            Rule::P1,
            Severity::Error,
            "the MULTIPLY can have 4 decimals, with no ROUND, CEIL or FLOOR after it",
        );
        assert_one(
            &findings("precision: 3", &product),
            Rule::P1,
            Severity::Error,
            "can have 4 decimals",
        );
        assert_clean("precision: 4", &product);
        // The decimals of two written factors add up.
        let twice = values("MULTIPLY", &["$inkomen", "0.5", "0.25"]);
        assert_one(
            &findings("precision: 2", &twice),
            Rule::P1,
            Severity::Error,
            "can have 3 decimals",
        );
    }

    #[test]
    fn p1_a_rate_in_a_definition_counts_as_one_written_out() {
        let product = values("MULTIPLY", &["$inkomen", "$TARIEF"]);
        let found = check_defined(
            "TARIEF:\n  value: 0.3693\n",
            &execution("precision: 0", &product),
        );
        assert_one(&found, Rule::P1, Severity::Error, "can have 4 decimals");
    }

    #[test]
    fn p1_a_rounding_after_it_makes_the_value_fit() {
        for rounding in ["ROUND", "CEIL", "FLOOR"] {
            assert_clean(
                "precision: 0",
                &rounded(rounding, 0, "DIVIDE", &["$inkomen", "$maanden"]),
            );
            assert_clean(
                "precision: 2",
                &rounded(rounding, 2, "MULTIPLY", &["$inkomen", "0.3693"]),
            );
            // Rounded to hundreds: a whole number all the more.
            assert_clean(
                "precision: 0",
                &rounded(rounding, -2, "DIVIDE", &["$inkomen", "$maanden"]),
            );
            // To more decimals than the value shows: the rounding adds none.
            assert_clean(
                "precision: 1",
                &rounded(rounding, 2, "MULTIPLY", &["$inkomen", "0.5"]),
            );
            // Rounded, but to more decimals than declared.
            assert_one(
                &findings(
                    "precision: 0",
                    &rounded(rounding, 2, "DIVIDE", &["$inkomen", "$maanden"]),
                ),
                Rule::P1,
                Severity::Error,
                &format!("the {rounding} can have 2 decimals"),
            );
        }
    }

    #[test]
    fn p1_a_rounding_before_the_last_operation_does_not_help() {
        let action = "    value:
      operation: MULTIPLY
      values:
        - 0.5
        - operation: ROUND
          precision: 0
          value:
            operation: DIVIDE
            values:
              - $inkomen
              - $maanden
";
        assert_one(
            &findings("precision: 0", action),
            Rule::P1,
            Severity::Error,
            "the MULTIPLY can have 1 decimal,",
        );
    }

    #[test]
    fn p1_a_sum_a_difference_and_a_bound_carry_the_decimals_of_their_operands() {
        for operation in ["ADD", "SUBTRACT", "MIN", "MAX"] {
            let action = format!(
                "    value:
      operation: {operation}
      values:
        - $inkomen
        - operation: DIVIDE
          values:
            - $inkomen
            - $maanden
"
            );
            assert_one(
                &findings("precision: 0", &action),
                Rule::P1,
                Severity::Error,
                &format!("the {operation} divides with no ROUND"),
            );
            let literal = values(operation, &["$inkomen", "0.25"]);
            assert_one(
                &findings("precision: 1", &literal),
                Rule::P1,
                Severity::Error,
                "can have 2 decimals",
            );
            assert_clean("precision: 2", &literal);
        }
    }

    #[test]
    fn p1_a_literal_with_more_decimals_than_declared_is_refused_where_it_is_assigned() {
        assert_one(
            &findings("precision: 0", "    value: 12.5\n"),
            Rule::P1,
            Severity::Error,
            "the literal can have 1 decimal,",
        );
        assert_clean("precision: 1", "    value: 12.5\n");
        assert_clean("precision: 0", "    value: 12\n");
    }

    #[test]
    fn p1_each_branch_of_an_if_is_held_against_the_precision() {
        let action = "    value:
      operation: IF
      cases:
        - when:
            operation: GREATER_THAN
            subject: $maanden
            value: 0
          then:
            operation: MULTIPLY
            values:
              - $inkomen
              - 0.05
      default: 0
";
        assert_one(
            &findings("precision: 0", action),
            Rule::P1,
            Severity::Error,
            "the MULTIPLY can have 2 decimals",
        );
        assert_clean("precision: 2", action);
    }

    #[test]
    fn p1_is_silent_where_the_expression_does_not_show_the_decimals() {
        // A field shows none, whatever it holds when the rulework runs.
        assert_clean("precision: 0", "    value: $inkomen\n");
        assert_clean("precision: 0", &values("ADD", &["$inkomen", "$maanden"]));
        assert_clean("precision: 0", &values("MULTIPLY", &["$inkomen", "12"]));
        // What a round factor takes away again.
        assert_clean(
            "precision: 0",
            &values("MULTIPLY", &["0.25", "4", "$inkomen"]),
        );
        let cents = "    value:
      operation: MULTIPLY
      values:
        - 100
        - operation: ROUND
          precision: 2
          value:
            operation: DIVIDE
            values:
              - $inkomen
              - $maanden
";
        assert_clean("precision: 0", cents);
        // A product with an open division: twelve twelfths are the whole.
        let twelfths = "    value:
      operation: MULTIPLY
      values:
        - 12
        - operation: DIVIDE
          values:
            - $inkomen
            - 12
";
        assert_clean("precision: 0", twelfths);
        // An output that declares no precision makes no claim.
        assert_clean("", &values("MULTIPLY", &["$inkomen", "0.3693"]));
        assert_clean("unit: ratio", &values("MULTIPLY", &["$inkomen", "0.3693"]));
    }

    #[test]
    fn a_division_by_a_written_number_that_divides_evenly_counts_its_decimals() {
        let metres = values("DIVIDE", &["$centimeters", "100"]);
        assert_clean("", &metres);
        assert_clean("precision: 2", &metres);
        assert_one(
            &findings("precision: 1", &metres),
            Rule::P1,
            Severity::Error,
            "the DIVIDE can have 2 decimals",
        );
        assert_clean("precision: 0", &values("DIVIDE", &["$inkomen", "0.5"]));
    }

    #[test]
    fn p2_an_output_that_ends_in_a_division_is_warned_about_and_not_refused() {
        let division = values("DIVIDE", &["$inkomen", "$maanden"]);
        let found = findings("", &division);
        assert_one(
            &found,
            Rule::P2,
            Severity::Warning,
            "ends in a division with no ROUND",
        );
        assert!(!found[0].refuses());
        // Whatever the output declares beside a precision.
        assert_one(
            &findings("unit: ratio", &division),
            Rule::P2,
            Severity::Warning,
            "the legal text usually prescribes a rounding",
        );
        // As a branch of the IF that is the output's value, once.
        let choice = "    value:
      operation: IF
      cases:
        - when:
            operation: GREATER_THAN
            subject: $maanden
            value: 0
          then:
            operation: DIVIDE
            values:
              - $inkomen
              - $maanden
        - when:
            operation: GREATER_THAN
            subject: $inkomen
            value: 0
          then:
            operation: DIVIDE
            values:
              - $inkomen
              - 12
      default: 0
";
        assert_one(
            &findings("", choice),
            Rule::P2,
            Severity::Warning,
            "ends in a division",
        );
    }

    #[test]
    fn p2_is_silent_after_a_rounding_and_where_the_division_is_not_the_end() {
        for rounding in ["ROUND", "CEIL", "FLOOR"] {
            assert_clean(
                "",
                &rounded(rounding, 0, "DIVIDE", &["$inkomen", "$maanden"]),
            );
        }
        let sum = "    value:
      operation: ADD
      values:
        - $inkomen
        - operation: DIVIDE
          values:
            - $inkomen
            - $maanden
";
        assert_clean("", sum);
    }

    #[test]
    fn p1_takes_the_place_of_p2_on_an_output_that_declares_a_precision() {
        let division = values("DIVIDE", &["$inkomen", "$maanden"]);
        assert_eq!(rules(&findings("precision: 0", &division)), vec![Rule::P1]);
    }

    #[test]
    fn a_law_with_p1_does_not_load_and_one_with_only_p2_does() {
        let law = |declared: &str| {
            let execution = execution(declared, &values("DIVIDE", &["$inkomen", "$maanden"]));
            let indented: String = execution
                .lines()
                .map(|line| format!("        {line}\n"))
                .collect();
            format!(
                "$id: wet_toeslag\nregulatory_layer: WET\npublication_date: '2025-01-01'\n\
                 valid_from: '2025-01-01'\narticles:\n  - number: '1'\n    text: t\n    \
                 machine_readable:\n      execution:\n{indented}"
            )
        };
        let mut service = crate::service::LawExecutionService::new();
        let refused = service.load_law(&law("precision: 0")).unwrap_err();
        assert!(refused.to_string().contains("[P1]"), "{refused}");
        service.load_law(&law("")).unwrap();
        // The checker sees the same in a law parsed on its own.
        let parsed = ArticleBasedLaw::from_yaml_str(&law("")).unwrap();
        assert_eq!(rules(&check_law(&parsed, &|_| None)), vec![Rule::P2]);
    }

    fn written(text: &str) -> Shown {
        Shown::literal(&Value::Decimal(text.parse().unwrap()))
    }

    fn decimals(shown: Shown) -> Option<i64> {
        match shown.decimals {
            Decimals::Counted(powers) => Some(powers.decimals()),
            Decimals::Unbounded => None,
        }
    }

    #[test]
    fn a_written_number_shows_its_decimals() {
        assert_eq!(decimals(written("0.3693")), Some(4));
        assert_eq!(decimals(written("12.50")), Some(1));
        assert_eq!(decimals(written("100")), Some(0));
        assert_eq!(decimals(Shown::literal(&Value::Int(0))), Some(0));
        assert_eq!(decimals(written("1/3")), None);
        assert_eq!(
            decimals(Shown::literal(&Value::String("0.5".into()))),
            Some(0)
        );
    }

    #[test]
    fn a_product_adds_the_decimals_and_a_round_factor_takes_them_away() {
        let field = Shown::default();
        let product =
            |factors: &[Shown]| decimals(Shown::of_operation(Operation::Multiply, factors));
        assert_eq!(product(&[field, written("0.3693")]), Some(4));
        assert_eq!(product(&[written("0.25"), written("0.5")]), Some(3));
        assert_eq!(
            product(&[Shown::unbounded().rounded(2), written("100")]),
            Some(0)
        );
        assert_eq!(product(&[written("0.25"), written("4")]), Some(0));
        assert_eq!(product(&[written("0.25"), written("10")]), Some(1));
        // Rounded to hundreds and taken times a hundredth: whole again.
        assert_eq!(
            product(&[Shown::unbounded().rounded(-2), written("0.01")]),
            Some(0)
        );
        assert_eq!(product(&[Shown::unbounded(), written("12")]), Some(0));
    }

    #[test]
    fn a_rounding_adds_no_decimals_to_a_value_that_shows_fewer() {
        let half = Shown::of_operation(Operation::Multiply, &[Shown::default(), written("0.5")]);
        assert_eq!(decimals(half.rounded(2)), Some(1));
        assert_eq!(decimals(Shown::default().rounded(2)), Some(0));
        assert_eq!(decimals(written("0.3693").rounded(2)), Some(2));
        assert_eq!(decimals(Shown::unbounded().rounded(2)), Some(2));
        assert_eq!(decimals(Shown::unbounded().rounded(0)), Some(0));
        // Five twentieths have two decimals, and rounding to one changes them.
        assert_eq!(decimals(written("0.25").rounded(1)), Some(1));
        // Rounded to hundreds, a field is no longer just any whole number.
        let hundreds = Shown::default().rounded(-2);
        let cents = Shown::of_operation(Operation::Multiply, &[hundreds, written("0.01")]);
        assert_eq!(decimals(cents), Some(0));
    }

    #[test]
    fn a_division_is_unbounded_unless_the_divisor_is_written_and_divides_evenly() {
        let field = Shown::default();
        let quotient =
            |operands: &[Shown]| decimals(Shown::of_operation(Operation::Divide, operands));
        assert_eq!(quotient(&[field, field]), None);
        assert_eq!(quotient(&[field, written("12")]), None);
        assert_eq!(quotient(&[field, written("0.3")]), None);
        assert_eq!(quotient(&[field, written("100")]), Some(2));
        assert_eq!(quotient(&[field, written("4")]), Some(2));
        assert_eq!(quotient(&[field, written("0.5")]), Some(0));
        assert_eq!(quotient(&[field, written("100"), written("12")]), None);
        assert_eq!(quotient(&[Shown::unbounded(), written("100")]), None);
        // A product is no number written out, so a division by it is open.
        let twelve = Shown::of_operation(Operation::Multiply, &[written("3"), written("4")]);
        assert_eq!(quotient(&[field, twelve]), None);
        assert_eq!(quotient(&[field, Shown::literal(&Value::Int(0))]), None);
        assert_eq!(quotient(&[]), Some(0));
    }

    #[test]
    fn a_sum_and_a_choice_show_the_most_decimals_among_their_values() {
        let field = Shown::default();
        let sum = |values: &[Shown]| decimals(Shown::of_operation(Operation::Add, values));
        assert_eq!(sum(&[field, written("0.25")]), Some(2));
        assert_eq!(sum(&[written("100"), field]), Some(0));
        assert_eq!(sum(&[written("0.5"), Shown::unbounded()]), None);
        assert_eq!(
            decimals(Shown::either(&[written("0.5"), written("0.125")])),
            Some(3)
        );
        assert_eq!(decimals(Shown::either(&[])), Some(0));
        for operation in [Operation::Subtract, Operation::Min, Operation::Max] {
            let shown = Shown::of_operation(operation, &[field, written("0.5")]);
            assert_eq!(decimals(shown), Some(1), "{operation:?}");
        }
        let age = Shown::of_operation(Operation::Age, &[written("0.5")]);
        assert_eq!(decimals(age), Some(0));
    }

    #[test]
    fn a_declared_precision_is_exceeded_by_more_decimals_and_by_an_open_division() {
        assert!(written("0.5").exceeds(0).is_some());
        assert!(written("0.5").exceeds(1).is_none());
        assert!(Shown::unbounded().rounded(2).exceeds(2).is_none());
        assert!(Shown::unbounded().rounded(3).exceeds(2).is_some());
        assert!(Shown::unbounded().exceeds(6).is_some());
        assert!(Shown::unbounded().exceeds(-2).is_some());
        assert!(Shown::default().exceeds(-2).is_none());
        assert!(written("0.5").exceeds(0).unwrap().contains("1 decimal,"));
        assert!(written("0.25").exceeds(0).unwrap().contains("2 decimals,"));
    }
}
