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
//! claims nothing about a field a caller or a data source fills: `$inkomen`
//! shows no decimals, whatever it holds when the rulework runs, and neither
//! does the result of a `FOREACH`.
//!
//! An output computed earlier in the article shows what its expression
//! showed, the last one when it is assigned more than once, and so does an
//! input that reads an output of another article. That lookup goes one
//! article deep: the other article is read without what its own inputs take
//! from a third.
//!
//! One excess is one finding, at the first declaration that is too small
//! for what reaches it. A field that declares a `precision` passes on no
//! more decimals than that, because the engine holds its value there: an
//! output that declares too little has the finding, and an input or output
//! that reads it counts with the declared number. An input that declares
//! fewer decimals than the output it reads shows, within what that output
//! declares, has the finding itself.
//!
//! A written number is followed by how often two and five divide it, the
//! primes of ten, because that is what decides the decimals of a product:
//! `0.25` holds two twice in its denominator, so a product with it can have
//! two decimals, and `MULTIPLY [ROUND(x, 2), 100]` has none.

use super::measures::Target;
use super::{ArticleChecker, Info, REPORTED, Rule};
use crate::article::{ActionOperation, ActionValue};
use crate::diagnostic::{Place, Severity};
use crate::types::{Operation, Value};
use regelrecht_law_model::Number;
use std::collections::BTreeMap;

/// What to do about a value that does not keep the declared precision, for
/// the end of a message.
const REMEDY: &str = "round where the legal text says how, or declare no precision";

/// What `PERCENTAGE_OF` divides the product of its operands by.
const HUNDREDTHS: i64 = 100;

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

    /// This value as a field that declares `precision` holds it: the engine
    /// reports a value with more decimals where it crosses that field, so
    /// what reads the field counts with the declared ones. One excess is one
    /// finding, at the field that declares too little.
    pub(super) fn within(self, precision: Option<i64>) -> Shown {
        match precision {
            Some(precision) => self.rounded(precision),
            None => Shown {
                divides_evenly: false,
                ..self
            },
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
            Operation::PercentageOf => Shown::percentage_of(operands),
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

    /// A percentage of a number: their product divided by a hundred, which
    /// divides evenly. An unrounded division on either side leaves any
    /// number of decimals: no percentage is written to undo one, as the
    /// `12` in `X ÷ 12 × 12` is.
    fn percentage_of(operands: &[Shown]) -> Shown {
        if operands
            .iter()
            .any(|operand| operand.decimals == Decimals::Unbounded)
        {
            return Shown::unbounded();
        }
        Shown::quotient(&[
            Shown::product(operands),
            Shown::literal(&Value::Int(HUNDREDTHS)),
        ])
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

impl<'l> ArticleChecker<'l, '_> {
    /// Record what the expression of the output `name` shows. An output
    /// assigned more than once shows what its last assignment shows: the
    /// engine runs the assignments of one output together, in the order of
    /// the file, and every other action reads the output after the last
    /// ([`crate::demand::execution_order`]).
    pub(super) fn note_shown(&mut self, name: &str, shown: Shown) {
        self.shown.insert(name.to_string(), shown);
    }

    /// Give each input that reads an output of another article what the
    /// expression of that output shows about its decimals, and report P1 at
    /// an input that declares fewer. What the output shows is held within
    /// the precision that output declares, and what the input passes on
    /// within its own, so one excess is one finding. The other article is
    /// checked on its own for it, without following its own sources, and its
    /// findings are its own business.
    pub(super) fn read_source_decimals(&mut self) {
        if !self.follows_sources {
            return;
        }
        let mut looked_up: BTreeMap<(String, String), BTreeMap<String, Shown>> = BTreeMap::new();
        let article = self.article;
        for input in article.get_inputs() {
            let Some((law, output_name)) = self.source_output(input) else {
                continue;
            };
            let Some(source) = law.find_article_by_output(output_name) else {
                continue;
            };
            let key = (law.id.clone(), source.number.clone());
            let shown = looked_up.entry(key).or_insert_with(|| {
                let mut findings = Vec::new();
                let mut checker = ArticleChecker::new(law, source, self.lookup, &mut findings);
                checker.follows_sources = false;
                checker.check_article();
                checker.shown
            });
            let Some(shown) = shown.get(output_name).copied() else {
                continue;
            };
            let precision = input.type_spec.as_ref().and_then(|spec| spec.precision);
            if let Some(precision) = precision
                && let Some(reason) = shown.exceeds(precision)
            {
                self.location = Place::Input {
                    name: input.name.clone(),
                };
                let from = &law.id;
                self.record(
                    REPORTED,
                    Rule::P1,
                    format!(
                        "input declares precision {precision} and '{output_name}' from {from} \
                         {reason}; {REMEDY}"
                    ),
                );
            }
            if let Some(symbol) = self.symbols.get_mut(&input.name) {
                symbol.measured = symbol.measured.showing(shown.within(precision));
            }
        }
    }
}

impl ArticleChecker<'_, '_> {
    /// P1 and P2 for `value`, the result of `expr`, assigned to an output
    /// that declares `target`.
    ///
    /// P1 is reported under [`REPORTED`], as the engine reports the value
    /// when it runs, for every case in which the decimals are there. P2 is a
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
            // One finding for an output, however many branches of its `IF`
            // exceed the precision.
            let reported = self.findings.iter().any(|finding| {
                finding.rule == Rule::P1
                    && finding.location == self.location
                    && finding.article == self.article.number
                    && finding.law_id == self.law.id
            });
            if !reported {
                let describe = &value.describe;
                self.record(
                    REPORTED,
                    Rule::P1,
                    format!(
                        "output declares precision {precision} and {describe} {reason}; {REMEDY}"
                    ),
                );
            }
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
                REPORTED,
                "the DIVIDE divides with no ROUND",
            );
            assert_eq!(found[0].refuses(), REPORTED == Severity::Error);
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
            REPORTED,
            "any number of decimals",
        );
    }

    #[test]
    fn p1_a_product_with_a_number_of_more_decimals_cannot_keep_a_declared_precision() {
        let product = values("MULTIPLY", &["$inkomen", "0.3693"]);
        assert_one(
            &findings("precision: 0", &product),
            Rule::P1,
            REPORTED,
            "the MULTIPLY can have 4 decimals, with no ROUND, CEIL or FLOOR after it",
        );
        assert_one(
            &findings("precision: 3", &product),
            Rule::P1,
            REPORTED,
            "can have 4 decimals",
        );
        assert_clean("precision: 4", &product);
        // The decimals of two written factors add up.
        let twice = values("MULTIPLY", &["$inkomen", "0.5", "0.25"]);
        assert_one(
            &findings("precision: 2", &twice),
            Rule::P1,
            REPORTED,
            "can have 3 decimals",
        );
    }

    /// `PERCENTAGE_OF` of `percentage` and `of`, as the value of the action.
    fn percentage_of(percentage: &str, of: &str) -> String {
        format!(
            "    value:\n      operation: PERCENTAGE_OF\n      percentage: {percentage}\n      \
             of: {of}\n"
        )
    }

    #[test]
    fn p1_a_percentage_of_a_number_has_the_decimals_of_a_division_by_a_hundred() {
        let share = percentage_of("21", "$inkomen");
        assert_one(
            &findings("precision: 0", &share),
            Rule::P1,
            REPORTED,
            "the PERCENTAGE_OF can have 2 decimals, with no ROUND, CEIL or FLOOR after it",
        );
        assert_clean("precision: 2", &share);
        // A percentage with decimals of its own adds them.
        let finer = percentage_of("5.5", "$inkomen");
        assert_one(
            &findings("precision: 2", &finer),
            Rule::P1,
            REPORTED,
            "can have 3 decimals",
        );
        // Fifty percent is a half, and a hundred percent the number itself.
        assert_clean("precision: 1", &percentage_of("50", "$inkomen"));
        assert_clean("precision: 0", &percentage_of("100", "$inkomen"));
        // It is no division that ends an output without a rounding (P2).
        assert_clean("", &share);
        let rounded = "    value:\n      operation: ROUND\n      precision: 0\n      value:\n        \
                       operation: PERCENTAGE_OF\n        percentage: 21\n        of: $inkomen\n";
        assert_clean("precision: 0", rounded);
    }

    #[test]
    fn p1_a_rate_in_a_definition_counts_as_one_written_out() {
        let product = values("MULTIPLY", &["$inkomen", "$TARIEF"]);
        let found = check_defined(
            "TARIEF:\n  value: 0.3693\n",
            &execution("precision: 0", &product),
        );
        assert_one(&found, Rule::P1, REPORTED, "can have 4 decimals");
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
                REPORTED,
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
            REPORTED,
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
                REPORTED,
                &format!("the {operation} divides with no ROUND"),
            );
            let literal = values(operation, &["$inkomen", "0.25"]);
            assert_one(
                &findings("precision: 1", &literal),
                Rule::P1,
                REPORTED,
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
            REPORTED,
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
            REPORTED,
            "the MULTIPLY can have 2 decimals",
        );
        assert_clean("precision: 2", action);
    }

    /// An article of `wet_keten` with the outputs `tussen` and `eind`, each
    /// declared as given (`type_spec` lines, or nothing) and computed by
    /// the action given, which is indented as the value of an action.
    fn chain(tussen: (&str, &str), eind: (&str, &str)) -> String {
        let declare = |name: &str, declared: &str| {
            let type_spec = if declared.is_empty() {
                String::new()
            } else {
                format!("\n    type_spec:\n      {declared}")
            };
            format!("  - name: {name}\n    type: number{type_spec}\n")
        };
        format!(
            "input:\n  - name: bedrag\n    type: number\n    source: {{}}\noutput:\n{}{}actions:\n  \
             - output: eind\n{}  - output: tussen\n{}",
            declare("tussen", tussen.0),
            declare("eind", eind.0),
            eind.1,
            tussen.1
        )
    }

    #[test]
    fn p1_an_output_computed_earlier_shows_what_its_expression_showed() {
        let share = values("MULTIPLY", &["$bedrag", "0.06"]);
        let sum = values("ADD", &["$bedrag", "$tussen"]);
        // Written after the action that reads it: the engine's order counts.
        let found = check(&chain(("", &share), ("precision: 0", &sum)));
        assert_eq!(rules(&found), vec![Rule::P1], "{found:#?}");
        assert_eq!(found[0].location.to_string(), "output 'eind'");
        assert!(found[0].message.contains("the ADD can have 2 decimals"));
        // Read as it is, the reference is what the message names.
        let found = check(&chain(
            ("", &share),
            ("precision: 0", "    value: $tussen\n"),
        ));
        assert_eq!(rules(&found), vec![Rule::P1], "{found:#?}");
        assert!(found[0].message.contains("'tussen' can have 2 decimals"));
        // An unrounded division reaches the output that reads it.
        let division = values("DIVIDE", &["$bedrag", "12"]);
        let found = check(&chain(("", &division), ("precision: 2", &sum)));
        assert_eq!(rules(&found), vec![Rule::P2, Rule::P1], "{found:#?}");
        assert!(found[1].message.contains("the ADD divides with no ROUND"));
        // A division by an output is open, whatever the output holds.
        let over = values("DIVIDE", &["$bedrag", "$tussen"]);
        let found = check(&chain(("", "    value: 100\n"), ("precision: 2", &over)));
        assert_eq!(rules(&found), vec![Rule::P1], "{found:#?}");
    }

    #[test]
    fn p1_holds_an_undeclared_output_that_is_assigned_as_it_is() {
        // `tussen` is declared nowhere, so its type is unknown; what its
        // expression showed still reaches the output that takes it over.
        let execution = "input:\n  - name: bedrag\n    type: number\n    source: {}\noutput:\n  - \
                         name: eind\n    type: number\n    type_spec:\n      precision: \
                         0\nactions:\n  - output: tussen\n    value:\n      operation: \
                         MULTIPLY\n      values:\n        - $bedrag\n        - 0.06\n  - output: \
                         eind\n    value: $tussen\n";
        let found = check(execution);
        assert_eq!(rules(&found), vec![Rule::P1], "{found:#?}");
        assert!(found[0].message.contains("'tussen' can have 2 decimals"));
    }

    #[test]
    fn p1_a_rounding_in_an_earlier_output_counts_for_the_one_that_reads_it() {
        // Rounded to hundreds and halved: whole, as the inline form is.
        let hundreds = rounded("ROUND", -2, "ADD", &["$bedrag", "0"]);
        let half = values("MULTIPLY", &["$tussen", "0.5"]);
        let found = check(&chain(("", &hundreds), ("precision: 0", &half)));
        assert!(found.is_empty(), "{found:#?}");
        let cents = rounded("ROUND", 2, "DIVIDE", &["$bedrag", "12"]);
        let whole = values("MULTIPLY", &["$tussen", "100"]);
        let found = check(&chain(("", &cents), ("precision: 0", &whole)));
        assert!(found.is_empty(), "{found:#?}");
    }

    #[test]
    fn p1_an_excess_is_one_finding_at_the_output_that_declares_too_little() {
        // `tussen` declares whole numbers and is not: that is its finding.
        // What reads it counts with the declared precision.
        let share = values("MULTIPLY", &["$bedrag", "0.06"]);
        let sum = values("ADD", &["$bedrag", "$tussen"]);
        let found = check(&chain(("precision: 0", &share), ("precision: 0", &sum)));
        assert_eq!(rules(&found), vec![Rule::P1], "{found:#?}");
        assert_eq!(found[0].location.to_string(), "output 'tussen'");
        // A declared precision the expression keeps does not hide decimals
        // from an output that declares fewer.
        let found = check(&chain(("precision: 2", &share), ("precision: 0", &sum)));
        assert_eq!(rules(&found), vec![Rule::P1], "{found:#?}");
        assert_eq!(found[0].location.to_string(), "output 'eind'");
    }

    #[test]
    fn p1_is_a_finding_for_each_output_that_exceeds_its_own_precision() {
        // Two outputs of one article, each with its own product: the finding
        // of the first does not stand in for the second.
        let share = values("MULTIPLY", &["$bedrag", "0.06"]);
        let found = check(&chain(("precision: 0", &share), ("precision: 0", &share)));
        assert_eq!(rules(&found), vec![Rule::P1, Rule::P1], "{found:#?}");
        let mut places: Vec<String> = found.iter().map(|f| f.location.to_string()).collect();
        places.sort();
        assert_eq!(places, ["output 'eind'", "output 'tussen'"]);
    }

    /// `tussen` assigned twice, first `first` and then `last`, and `eind`
    /// with whole numbers that reads it.
    fn assigned_twice(first: &str, last: &str) -> String {
        format!(
            "input:\n  - name: bedrag\n    type: number\n    source: {{}}\noutput:\n  - name: \
             tussen\n    type: number\n  - name: eind\n    type: number\n    type_spec:\n      \
             precision: 0\nactions:\n  - output: eind\n    value: $tussen\n  - output: \
             tussen\n{first}  - output: tussen\n{last}"
        )
    }

    #[test]
    fn p1_an_output_assigned_twice_shows_what_its_last_assignment_shows() {
        let third = values("DIVIDE", &["$bedrag", "3"]);
        let half = values("MULTIPLY", &["$bedrag", "0.5"]);
        let whole = rounded("ROUND", 0, "ADD", &["$tussen", "0"]);
        // The engine runs both assignments before the reader, and the
        // reader sees the last: a rounding of the first.
        let found = check(&assigned_twice(&third, &whole));
        assert_eq!(rules(&found), vec![Rule::P2], "{found:#?}");
        assert_eq!(found[0].location.to_string(), "output 'tussen'");
        // The last assignment is the one with decimals.
        let found = check(&assigned_twice("    value: $bedrag\n", &half));
        assert_eq!(rules(&found), vec![Rule::P1], "{found:#?}");
        assert!(found[0].message.contains("'tussen' can have 1 decimal,"));
        // Decimals in the first assignment only do not reach the reader.
        let found = check(&assigned_twice(&half, "    value: $bedrag\n"));
        assert!(found.is_empty(), "{found:#?}");
    }

    /// `wet_bron`, whose article 1 computes `aandeel` as six hundredths of
    /// a field, and `wet_lezer`, whose input `aandeel` reads it into an
    /// output of `precision` decimals. The input declares `input_spec`.
    fn reader_and_source(input_spec: &str, precision: i64) -> (ArticleBasedLaw, ArticleBasedLaw) {
        let source = "$id: wet_bron
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      execution:
        input:
          - name: bezit
            type: number
            source: {}
        output:
          - name: aandeel
            type: number
        actions:
          - output: aandeel
            value:
              operation: MULTIPLY
              values:
                - $bezit
                - 0.06
";
        let reader = format!(
            "$id: wet_lezer
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      execution:
        input:
          - name: aandeel
            type: number{input_spec}
            source:
              regulation: wet_bron
              output: aandeel
        output:
          - name: som
            type: number
            type_spec:
              precision: {precision}
        actions:
          - output: som
            value:
              operation: ADD
              values:
                - $aandeel
                - 1
"
        );
        (
            ArticleBasedLaw::from_yaml_str(&reader).unwrap(),
            ArticleBasedLaw::from_yaml_str(source).unwrap(),
        )
    }

    #[test]
    fn p1_an_input_that_reads_an_output_shows_what_that_output_showed() {
        let (reader, source) = reader_and_source("", 0);
        let lookup = |id: &str| (id == "wet_bron").then_some(&source);
        let found = check_law(&reader, &lookup);
        assert_eq!(rules(&found), vec![Rule::P1], "{found:#?}");
        assert_eq!(found[0].law_id, "wet_lezer");
        assert!(found[0].message.contains("the ADD can have 2 decimals"));
        // Enough decimals declared, or a source the checker cannot consult.
        let (fitting, _) = reader_and_source("", 2);
        assert!(check_law(&fitting, &lookup).is_empty());
        assert!(check_law(&reader, &|_| None).is_empty());
    }

    #[test]
    fn p1_an_input_that_declares_fewer_decimals_than_its_source_shows_is_the_finding() {
        let spec = |precision: i64| {
            format!("\n            type_spec:\n              precision: {precision}")
        };
        let (reader, source) = reader_and_source(&spec(0), 0);
        let lookup = |id: &str| (id == "wet_bron").then_some(&source);
        // The engine holds the value where it enters, so the input has the
        // finding and what reads it counts with the declared precision.
        let found = check_law(&reader, &lookup);
        assert_eq!(rules(&found), vec![Rule::P1], "{found:#?}");
        assert_eq!(found[0].severity, REPORTED);
        assert_eq!(found[0].location.to_string(), "input 'aandeel'");
        assert!(
            found[0].message.contains(
                "input declares precision 0 and 'aandeel' from wet_bron can have 2 decimals"
            ),
            "{found:#?}"
        );
        // An input that declares as many as its source shows has none; the
        // output that declares fewer than the input does.
        let (fitting, _) = reader_and_source(&spec(2), 2);
        assert!(check_law(&fitting, &lookup).is_empty());
        let (narrowing, _) = reader_and_source(&spec(2), 0);
        let found = check_law(&narrowing, &lookup);
        assert_eq!(rules(&found), vec![Rule::P1], "{found:#?}");
        assert_eq!(found[0].location.to_string(), "output 'som'");
    }

    #[test]
    fn p1_an_input_that_reads_an_output_of_its_own_law_shows_it_too() {
        let law = "$id: wet_eigen
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      execution:
        input:
          - name: bezit
            type: number
            source: {}
        output:
          - name: aandeel
            type: number
        actions:
          - output: aandeel
            value:
              operation: DIVIDE
              values:
                - $bezit
                - 3
  - number: '2'
    text: t
    machine_readable:
      execution:
        input:
          - name: deel
            type: number
            source:
              output: aandeel
        output:
          - name: som
            type: number
            type_spec:
              precision: 2
        actions:
          - output: som
            value: $deel
";
        let law = ArticleBasedLaw::from_yaml_str(law).unwrap();
        let found = check_law(&law, &|_| None);
        assert_eq!(rules(&found), vec![Rule::P2, Rule::P1], "{found:#?}");
        assert_eq!(found[1].article, "2");
        assert!(found[1].message.contains("'deel' divides with no ROUND"));
    }

    #[test]
    fn p1_is_one_finding_for_an_output_whose_if_exceeds_in_two_branches() {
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
        - when:
            operation: GREATER_THAN
            subject: $inkomen
            value: 0
          then:
            operation: MULTIPLY
            values:
              - $inkomen
              - 0.125
      default:
        operation: DIVIDE
        values:
          - $inkomen
          - $maanden
";
        assert_one(
            &findings("precision: 0", action),
            Rule::P1,
            REPORTED,
            "the MULTIPLY can have 2 decimals",
        );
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
            REPORTED,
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
    fn a_law_with_p1_loads_while_it_is_reported_and_one_with_only_p2_always() {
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
        // P1 follows the switch: the law loads while the rule is reported.
        match service.load_law(&law("precision: 0")) {
            Ok(_) => assert_eq!(REPORTED, Severity::Warning),
            Err(refused) => {
                assert_eq!(REPORTED, Severity::Error);
                assert!(refused.to_string().contains("[P1]"), "{refused}");
            }
        }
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
    fn a_percentage_of_a_number_divides_their_product_by_a_hundred() {
        let field = Shown::default();
        let share =
            |operands: &[Shown]| decimals(Shown::of_operation(Operation::PercentageOf, operands));
        assert_eq!(share(&[field, field]), Some(2));
        assert_eq!(share(&[written("21"), field]), Some(2));
        assert_eq!(share(&[written("5.5"), field]), Some(3));
        assert_eq!(share(&[written("50"), field]), Some(1));
        assert_eq!(share(&[written("100"), field]), Some(0));
        assert_eq!(share(&[written("21"), written("0.5")]), Some(3));
        // Rounded to hundreds, a percentage of it is whole again.
        assert_eq!(share(&[written("21"), field.rounded(-2)]), Some(0));
        // An unrounded division on either side leaves any number of them.
        assert_eq!(share(&[Shown::unbounded(), field]), None);
        assert_eq!(share(&[written("21"), Shown::unbounded()]), None);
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
