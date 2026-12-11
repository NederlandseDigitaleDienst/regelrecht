//! What the type checker knows about the measure of a number, and the rules
//! that hold it (RFC-055, "Amounts and units"): U1 for an operation and for
//! a declaration, U2 for a ratio that is probably a percentage, and the part
//! of T4 that keeps an amount out of a `number` output.
//!
//! The tables are in [`crate::signatures`]; this module asks them, and says
//! what a declaration and a literal are measured in. Where an operation gives
//! a number whose measure is not known, it keeps the measures the rows can
//! give, so a mismatch further up is still found.

use super::precision::Shown;
use super::{ArticleChecker, Info, Rule, Ty, with_article};
use crate::article::ArticleBasedLaw;
use crate::diagnostic::{Place, Severity};
use crate::signatures::{self, Measure, Measures, Possible, Quantity, Unit};
use crate::types::{ParameterType, Value};
use regelrecht_law_model::{Definition, Number, TypeSpec};

/// The largest share a ratio is likely to hold: one written above it is
/// probably a percentage (rule U2).
const LARGEST_LIKELY_RATIO: i64 = 10;

/// The money unit RFC-055 drops without reading it as an amount: a number in
/// `euro` is a hundred times smaller than the amount it stands for.
const EURO: &str = "euro";

/// What to do about a plain number added to an amount, for the end of a
/// message.
const MONEY_HINT: &str = "; beside an amount only the literal 0 adds, and a definition or field \
                          that holds money declares type amount";

/// What the `percentage` of a `PERCENTAGE_OF` takes, for the end of a message.
const PERCENTAGE_HINT: &str = "; `percentage` takes a number in percentage or a plain number, \
                               in hundredths: 21 for 21 percent";

/// What the checker knows about a number beyond its type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Measured {
    /// What it is measured in, or `None` when no declaration says, and for
    /// anything that is no number.
    pub(super) measure: Option<Measure>,
    /// The literal `0`, which is zero in every measure.
    zero: bool,
    /// A number the rulework writes out above [`LARGEST_LIKELY_RATIO`].
    large: bool,
    /// The measures the number can have, where an operation gave it and
    /// they are not all of them: days times a field of a record is in days
    /// or an amount. Where `measure` is known it is the only one.
    among: Option<Possible>,
    /// The result of an operation U1 refused, or of one over such a result.
    /// Nothing is claimed about it, so the one mistake is found once.
    refused: bool,
    /// What the expression shows about its decimals (rule P1).
    pub(super) shown: Shown,
}

impl Measured {
    /// A number the rulework writes out in an operation: plain.
    pub(super) fn literal(value: &Value) -> Measured {
        let Some(number) = value.as_decimal() else {
            return Measured::default();
        };
        Measured {
            measure: Some(Measure::Plain),
            zero: number.is_zero(),
            large: number > Number::from(LARGEST_LIKELY_RATIO),
            among: None,
            refused: false,
            shown: Shown::literal(value),
        }
    }

    /// The same number, of which the expression shows `shown` about its
    /// decimals.
    pub(super) fn showing(self, shown: Shown) -> Measured {
        Measured { shown, ..self }
    }

    /// A number measured in `measure`, or of unknown measure for `None`.
    pub(super) fn of(measure: Option<Measure>) -> Measured {
        Measured {
            measure,
            ..Measured::default()
        }
    }

    /// A plain number that is no literal: a part of `$referencedate`.
    pub(super) fn plain() -> Measured {
        Measured::of(Some(Measure::Plain))
    }

    /// A field that declares `ty` and may declare a unit: an input, an
    /// output or a parameter. From a released schema `eurocent` on an `amount` says nothing
    /// more, `eurocent` on a `number` makes it an amount, and `euro` is no
    /// measure ([`ArticleChecker::check_declared_units`] reports it).
    pub(super) fn declared(ty: ParameterType, type_spec: Option<&TypeSpec>) -> Measured {
        let unit = type_spec.and_then(|spec| spec.unit.as_deref());
        let measure = match (ty, unit) {
            (ParameterType::Amount | ParameterType::Number, Some(EURO)) => None,
            (ParameterType::Amount, _) | (ParameterType::Number, Some("eurocent")) => {
                Some(Measure::Amount)
            }
            (ParameterType::Number, None) => Some(Measure::Plain),
            (ParameterType::Number, Some(unit)) => Unit::parse(unit).map(Measure::Unit),
            _ => None,
        };
        Measured::of(measure)
    }

    /// An open term, which may declare `type_spec` since schema v0.9.0. One
    /// that declares a unit is measured as an input is. Without a unit an
    /// `amount` is one, and of a `number` the unit is not known, so units
    /// are not compared (RFC-055, "Where a value meets a declaration").
    pub(super) fn open_term(ty: ParameterType, type_spec: Option<&TypeSpec>) -> Measured {
        if type_spec.is_some_and(|spec| spec.unit.is_some()) {
            return Measured::declared(ty, type_spec);
        }
        Measured {
            measure: (ty == ParameterType::Amount).then_some(Measure::Amount),
            ..Measured::default()
        }
    }

    /// A definition that holds a number: what it declares, and a plain
    /// number when it declares nothing. A definition that holds zero is a
    /// plain number, not the literal `0` (RFC-055, conversion 5).
    pub(super) fn definition(definition: &Definition) -> Measured {
        let written = Measured::literal(definition.value());
        if written.measure.is_none() {
            return written;
        }
        let declared = match definition {
            Definition::Simple(_) => Measured::plain(),
            Definition::Structured {
                def_type,
                type_spec,
                ..
            } => Measured::declared(
                def_type.unwrap_or(ParameterType::Number),
                type_spec.as_ref(),
            ),
        };
        Measured {
            large: written.large,
            shown: written.shown,
            ..declared
        }
    }

    /// What the number can be measured in, where that is known: its
    /// measure, or the ones an operation can have given it. Empty for a
    /// number nothing is known of.
    fn can_be(self) -> Vec<Measure> {
        match self.among {
            Some(among) => among.iter().collect(),
            None => self.measure.into_iter().collect(),
        }
    }

    fn quantity(self) -> Quantity {
        match self.among {
            _ if self.zero => Quantity::zero(),
            // What an operation gave: one of these, which is `measure`
            // where that is known.
            Some(among) => Quantity::among(among),
            None => Quantity::of(self.measure),
        }
    }

    /// A number above [`LARGEST_LIKELY_RATIO`] the rulework writes out
    /// without a unit, which is read in the unit beside it.
    fn is_large_plain(self) -> bool {
        self.large && self.measure == Some(Measure::Plain)
    }
}

/// A measure in a sentence: `an amount`, `in days`, `a plain number`.
fn phrase(measure: Measure) -> String {
    match measure {
        Measure::Amount => "an amount".to_string(),
        Measure::Unit(unit) => format!("in {}", unit.name()),
        Measure::Plain => "a plain number".to_string(),
    }
}

/// Measures a number can be, in a sentence: `an amount or in days`.
fn phrases(measures: &[Measure]) -> String {
    let each: Vec<String> = measures.iter().copied().map(phrase).collect();
    each.join(" or ")
}

/// The declared output a value is assigned to (T4, U1).
#[derive(Debug, Clone, Copy)]
pub(super) struct Target {
    pub(super) ty: Ty,
    /// What the output is measured in, when its declaration says.
    measure: Option<Measure>,
    /// The `precision` the output declares (rule P1).
    pub(super) precision: Option<i64>,
    /// Whether the value is a branch of the `IF` that is the output's value.
    pub(super) branch: bool,
}

impl Target {
    /// The same output, for a branch of the `IF` that is its value.
    pub(super) fn of_branch(self) -> Target {
        Target {
            branch: true,
            ..self
        }
    }

    /// An open term as the target of its `default`: the unit is held only
    /// when the term declares one ([`Measured::open_term`]).
    pub(super) fn of_open_term(ty: ParameterType, type_spec: Option<&TypeSpec>) -> Target {
        Target {
            measure: Measured::open_term(ty, type_spec).measure,
            ..Target::of(ty, type_spec)
        }
    }

    pub(super) fn of(ty: ParameterType, type_spec: Option<&TypeSpec>) -> Target {
        Target {
            ty: Ty::of(ty),
            measure: Measured::declared(ty, type_spec).measure,
            precision: type_spec.and_then(|spec| spec.precision),
            branch: false,
        }
    }
}

impl ArticleChecker<'_, '_> {
    /// U1 for the numbers of an operation: `operands` held against `rule`,
    /// where `name` is how a message names the operation. What comes back
    /// is what the result is measured in.
    ///
    /// Operands of which one is known to be no number are not held against
    /// the tables: they are T6's, and have no measure.
    pub(super) fn measure(
        &mut self,
        rule: Option<Measures>,
        name: &str,
        operands: &[&Info],
    ) -> Measured {
        let Some(rule) = rule else {
            return Measured::default();
        };
        if !matches!(rule, Measures::Gives(_))
            && operands
                .iter()
                .any(|operand| operand.ty.is_some_and(|ty| !ty.is_numeric()))
        {
            return Measured::default();
        }
        let refused = Measured {
            refused: true,
            ..Measured::default()
        };
        if operands.iter().any(|operand| operand.measured.refused) {
            return refused;
        }
        let quantities: Vec<Quantity> = operands
            .iter()
            .map(|operand| operand.measured.quantity())
            .collect();
        match signatures::possible(rule, name, &quantities) {
            Ok(possible) => {
                let measure = possible.known();
                // The percentage of a `PERCENTAGE_OF` is read in `percentage`
                // whatever `of` is, so a large one beside a ratio is no ratio.
                if measure == Some(Measure::Unit(Unit::Ratio)) && rule != Measures::PercentageOf {
                    self.warn_of_large_ratios(operands);
                }
                Measured {
                    measure,
                    // Every measure is no claim at all.
                    among: (!possible.is_any()).then_some(possible),
                    ..Measured::default()
                }
            }
            Err(mismatch) => {
                let has = |measure: Measure| {
                    operands
                        .iter()
                        .any(|operand| operand.measured.measure == Some(measure))
                };
                let hint = if rule == Measures::Alike && has(Measure::Amount) && has(Measure::Plain)
                {
                    MONEY_HINT
                } else if rule == Measures::PercentageOf {
                    PERCENTAGE_HINT
                } else {
                    ""
                };
                let message = format!("{mismatch}{}{hint}", measures_of(operands));
                self.report(Rule::U1, message);
                refused
            }
        }
    }

    /// U2 for the plain numbers written out among `operands` that are read
    /// as a ratio beside one.
    fn warn_of_large_ratios(&mut self, operands: &[&Info]) {
        for operand in operands {
            if operand.measured.is_large_plain() {
                self.warn_of_large_ratio(&operand.describe);
            }
        }
    }

    /// U2: a ratio above [`LARGEST_LIKELY_RATIO`] written in the rulework is
    /// probably a percentage. A warning: it never refuses.
    fn warn_of_large_ratio(&mut self, describe: &str) {
        self.record(
            Severity::Warning,
            Rule::U2,
            format!(
                "{describe} is a ratio above {LARGEST_LIKELY_RATIO}, where 1 is the whole; it is \
                 probably a percentage"
            ),
        );
    }

    /// U1 for one count of `DATE_ADD`: a plain number, or a number in the
    /// unit of its name. A count that can be one of several measures is
    /// refused when none of them fits.
    pub(super) fn count(&mut self, name: &str, part: Unit, count: &Info) {
        let can_be = count.measured.can_be();
        if can_be.is_empty()
            || can_be
                .iter()
                .any(|measure| signatures::count_fits(part, *measure))
        {
            return;
        }
        self.report(
            Rule::U1,
            format!(
                "{name} '{part}' takes a plain number or a number in {part}, and {} is {}",
                count.describe,
                phrases(&can_be),
                part = part.name()
            ),
        );
    }

    /// T4 and U1 for the measure of a value assigned to an output that
    /// declares `target`: an `amount` output takes an amount or a plain
    /// number, an output in a unit a number in that unit or a plain number,
    /// and an output whose value has a unit declares it. A value that can
    /// be one of several measures is refused when the output takes none of
    /// them.
    pub(super) fn stored(&mut self, target: Target, value: &Info) {
        let Some(field) = target.measure else {
            return;
        };
        let Some(measure) = value.measured.measure else {
            let can_be = value.measured.can_be();
            if !can_be.is_empty()
                && !can_be
                    .iter()
                    .any(|measure| signatures::field_admits(field, *measure))
            {
                self.report(
                    Rule::U1,
                    format!(
                        "output is {} but {} is {}",
                        phrase(field),
                        value.describe,
                        phrases(&can_be)
                    ),
                );
            }
            return;
        };
        if field == Measure::Unit(Unit::Ratio) && value.measured.is_large_plain() {
            self.warn_of_large_ratio(&value.describe);
        }
        if signatures::field_admits(field, measure) {
            return;
        }
        let describe = &value.describe;
        match (field, measure) {
            (Measure::Plain, Measure::Amount) => self.report(
                Rule::T4,
                format!(
                    "output is declared number but {describe} is an amount; declare the output \
                     amount"
                ),
            ),
            (Measure::Plain, Measure::Unit(unit)) => self.report(
                Rule::U1,
                format!(
                    "{describe} is in {unit} and the output declares no unit; declare \
                     `type_spec.unit: {unit}`, or, when the output counts something else, make \
                     the value a plain number first: a number in {unit} divided by a number in \
                     {unit} is plain",
                    unit = unit.name()
                ),
            ),
            _ => self.report(
                Rule::U1,
                format!(
                    "output is {} but {describe} is {}",
                    phrase(field),
                    phrase(measure)
                ),
            ),
        }
    }

    /// U1 and U2 at the declarations of the article (its inputs, outputs,
    /// parameters, open terms and definitions): the unit `euro`, which
    /// RFC-055 drops, a unit on a field that is no number, which nothing
    /// reads, a unit on an open term that is an amount, which schema v0.9.0
    /// does not have ([`UnitOn`]), and a definition in `ratio` that holds more than
    /// [`LARGEST_LIKELY_RATIO`]. They hold on every schema version.
    pub(super) fn check_declared_units(&mut self) {
        let mut declared: Vec<Declared> = Vec::new();
        for input in self.article.get_inputs() {
            let place = Place::Input {
                name: input.name.clone(),
            };
            let ty = Some(Ty::of(input.input_type));
            declared.push(Declared::of(
                place,
                ty,
                input.type_spec.as_ref(),
                UnitOn::Field,
            ));
        }
        for output in self.article.get_outputs() {
            let place = Place::Output {
                name: output.name.clone(),
            };
            let ty = Some(Ty::of(output.output_type));
            declared.push(Declared::of(
                place,
                ty,
                output.type_spec.as_ref(),
                UnitOn::Field,
            ));
        }
        for parameter in self.article.get_parameters() {
            let place = Place::Parameter {
                name: parameter.name.clone(),
            };
            let ty = Some(Ty::of(parameter.param_type));
            declared.push(Declared::of(
                place,
                ty,
                parameter.type_spec.as_ref(),
                UnitOn::Field,
            ));
        }
        for term in self.article.get_open_terms().into_iter().flatten() {
            let place = Place::OpenTerm {
                name: term.id.clone(),
            };
            let ty = Some(Ty::of(term.term_type));
            declared.push(Declared::of(
                place,
                ty,
                term.type_spec.as_ref(),
                UnitOn::SinceV0_9_0,
            ));
        }
        let mut large_ratios: Vec<String> = Vec::new();
        if let Some(definitions) = self.article.get_definitions() {
            let mut names: Vec<&String> = definitions.keys().collect();
            names.sort();
            for name in names {
                let definition = &definitions[name];
                // A definition is what it declares, and without a type what
                // the value it holds is.
                let ty = match definition {
                    Definition::Structured {
                        def_type: Some(declared),
                        ..
                    } => Some(Ty::of(*declared)),
                    _ => Ty::of_literal(definition.value()),
                };
                declared.push(Declared {
                    place: Place::Definition { name: name.clone() },
                    ty,
                    unit: definition.unit().map(str::to_string),
                    on: UnitOn::Field,
                });
                let measured = Measured::definition(definition);
                if measured.large && measured.measure == Some(Measure::Unit(Unit::Ratio)) {
                    large_ratios.push(name.clone());
                }
            }
        }
        for declaration in declared {
            let Some(unit) = declaration.unit else {
                continue;
            };
            let Some(message) = unit_not_read(declaration.ty, &unit, declaration.on) else {
                continue;
            };
            let place = declaration.place;
            self.location = place;
            self.report(Rule::U1, message);
        }
        for name in large_ratios {
            self.location = Place::Definition { name: name.clone() };
            self.warn_of_large_ratio(&format!("definition '{name}'"));
        }
    }
}

/// Which declaration a unit is written on, which decides the types that
/// may carry one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnitOn {
    /// An input, output, parameter or definition, also an input of a
    /// projection's step: a released schema before v0.9.0 let an `amount`
    /// carry a unit that says nothing, and those files still load.
    Field,
    /// An open term or a property of a projection's state. They take a
    /// `type_spec` from schema v0.9.0 only, which has a unit on a `number`
    /// alone.
    SinceV0_9_0,
}

/// What load says of the unit `unit` on a declaration of type `ty`, or
/// `None` when the unit is read: `euro` never is, and another unit is read
/// on a number, and on a field also on an amount ([`UnitOn`]). `ty` is
/// `None` where nothing says the type (a definition that holds `null`).
fn unit_not_read(ty: Option<Ty>, unit: &str, on: UnitOn) -> Option<String> {
    if unit == EURO {
        return Some(
            "the unit euro is not read: money is the type amount, counted in eurocents; \
             declare type amount and write the value times 100"
                .to_string(),
        );
    }
    let ty = ty?;
    let read = match on {
        UnitOn::Field => ty.is_numeric(),
        UnitOn::SinceV0_9_0 => ty == Ty::Number,
    };
    (!read).then(|| {
        format!(
            "the unit {unit} is not read on {}: only a number has a unit; drop the unit, or \
             declare type number when the field holds a number in {unit}",
            with_article(ty)
        )
    })
}

/// [`unit_not_read`] for a declaration the article checker does not walk: a
/// property of a projection's state, or an input of one of its steps. The
/// loader refuses those itself.
pub(crate) fn unread_unit(
    ty: ParameterType,
    type_spec: Option<&TypeSpec>,
    on: UnitOn,
) -> Option<String> {
    let unit = type_spec.and_then(|spec| spec.unit.as_deref())?;
    unit_not_read(Some(Ty::of(ty)), unit, on)
}

/// A unit as a declaration of the article gives it: where, on what type, and
/// which unit, if any.
struct Declared {
    place: Place,
    /// The type of the field, or `None` where nothing says (a definition
    /// that holds `null`).
    ty: Option<Ty>,
    unit: Option<String>,
    on: UnitOn,
}

impl Declared {
    fn of(place: Place, ty: Option<Ty>, type_spec: Option<&TypeSpec>, on: UnitOn) -> Declared {
        Declared {
            place,
            ty,
            unit: type_spec.and_then(|spec| spec.unit.clone()),
            on,
        }
    }
}

impl<'l> ArticleChecker<'l, '_> {
    /// The law and the name of the output `input` reads, when its source
    /// names an output of this law or of a law the checker can consult. A
    /// call to an article as a whole reads no single output.
    pub(super) fn source_output(
        &self,
        input: &'l crate::article::Input,
    ) -> Option<(&'l ArticleBasedLaw, &'l str)> {
        let source = input.source.as_ref()?;
        if source.article.is_some() {
            return None;
        }
        match (&source.regulation, &source.output) {
            (Some(regulation), output) => {
                let law = self.law_named(regulation)?;
                Some((law, output.as_deref().unwrap_or(&input.name)))
            }
            (None, Some(output)) => Some((self.law, output.as_str())),
            (None, None) => None,
        }
    }
}

impl ArticleChecker<'_, '_> {
    /// T4 and U1 for an input that reads another article's output: it has
    /// that output's type, where `amount` and `number` are two types, and
    /// the same unit when both declare one.
    pub(super) fn check_source_measures(&mut self) {
        let article = self.article;
        for input in article.get_inputs() {
            let Some((target_law, output_name)) = self.source_output(input) else {
                continue;
            };
            let Some(output) = target_law
                .find_article_by_output(output_name)
                .and_then(|article| article.find_output(output_name))
            else {
                continue;
            };
            let ours = Ty::of(input.input_type);
            let theirs = Ty::of(output.output_type);
            let here = Measured::declared(input.input_type, input.type_spec.as_ref()).measure;
            let there = Measured::declared(output.output_type, output.type_spec.as_ref()).measure;
            let from = format!("'{output_name}' from {}", target_law.id);
            let another_type = || {
                format!(
                    "'{}' is declared {} and takes {from}, which is declared {}",
                    input.name,
                    ours.name(),
                    theirs.name()
                )
            };
            let finding = match (here, there) {
                _ if ours.kind() != theirs.kind() => Some((Rule::T4, another_type())),
                (Some(here), Some(there))
                    if (here == Measure::Amount) != (there == Measure::Amount) =>
                {
                    Some((Rule::T4, another_type()))
                }
                (Some(Measure::Unit(here)), Some(Measure::Unit(there))) if here != there => Some((
                    Rule::U1,
                    format!(
                        "'{}' is in {} and takes {from}, which is in {}",
                        input.name,
                        here.name(),
                        there.name()
                    ),
                )),
                _ => None,
            };
            if let Some((rule, message)) = finding {
                self.location = Place::Input {
                    name: input.name.clone(),
                };
                self.report(rule, message);
            }
        }
    }
}

/// What each operand is measured in, where that is known, for the end of a
/// message: `: 'toeslag' is an amount, 'termijn' is in days`. Of the result
/// of an operation it may be known only what it can be: `the MULTIPLY is an
/// amount or in days`.
fn measures_of(operands: &[&Info]) -> String {
    let known: Vec<String> = operands
        .iter()
        .filter_map(|operand| {
            let can_be = operand.measured.can_be();
            (!can_be.is_empty()).then(|| format!("{} is {}", operand.describe, phrases(&can_be)))
        })
        .collect();
    if known.is_empty() {
        String::new()
    } else {
        format!(": {}", known.join(", "))
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::super::tests::{check, check_defined, rules};
    use super::super::{Finding, Rule, check_law};
    use crate::article::{ArticleBasedLaw, LawLoad};
    use crate::diagnostic::Place;
    use crate::diagnostic::Severity;

    /// A number of every measure, a date, a record and a string, around one
    /// action for the output `x`, which is declared as `output` says: a type, and a
    /// unit after a space (`number days`).
    fn execution(output: &str, action: &str) -> String {
        let declared = match output.split_once(' ') {
            Some((ty, unit)) => format!("{ty}\n    type_spec:\n      unit: {unit}"),
            None => output.to_string(),
        };
        format!(
            r#"
parameters:
  - name: gegeven
    type: number
  - name: termijn
    type: number
    type_spec:
      unit: days
  - name: vergoeding
    type: amount
  - name: betaald
    type: amount
input:
  - name: bedrag
    type: amount
    source: {{}}
  - name: toeslag
    type: amount
    type_spec:
      unit: eurocent
    source: {{}}
  - name: aantal
    type: number
    source: {{}}
  - name: dagen
    type: number
    type_spec:
      unit: days
    source: {{}}
  - name: maanden
    type: number
    type_spec:
      unit: months
    source: {{}}
  - name: aandeel
    type: number
    type_spec:
      unit: ratio
    source: {{}}
  - name: procent
    type: number
    type_spec:
      unit: percentage
    source: {{}}
  - name: datum
    type: date
    source: {{}}
  - name: rij
    type: object
    source: {{}}
  - name: tekst
    type: string
    source: {{}}
output:
  - name: x
    type: {declared}
actions:
  - output: x
{action}"#
        )
    }

    /// An operation over `values`, as the value of the action.
    fn values(operation: &str, values: &[&str]) -> String {
        let listed: String = values
            .iter()
            .map(|value| format!("        - {value}\n"))
            .collect();
        format!("    value:\n      operation: {operation}\n      values:\n{listed}")
    }

    /// An operation over a `subject` and a `value`, as the value of the action.
    fn compared(operation: &str, subject: &str, value: &str) -> String {
        format!(
            "    value:\n      operation: {operation}\n      subject: {subject}\n      value: {value}\n"
        )
    }

    /// The findings in `action`, without the warning about an output that
    /// ends in a division (P2), which is the precision rules' business.
    fn found(output: &str, action: &str) -> Vec<Finding> {
        let mut findings = check(&execution(output, action));
        findings.retain(|finding| finding.rule != Rule::P2);
        findings
    }

    fn assert_clean(output: &str, action: &str) {
        let findings = found(output, action);
        assert!(findings.is_empty(), "{action}\n{findings:#?}");
    }

    /// The one finding in `action`, under `rule`, that says `needle`.
    fn only(output: &str, action: &str, rule: Rule, needle: &str) -> Finding {
        let findings = found(output, action);
        assert_eq!(rules(&findings), vec![rule], "{action}\n{findings:#?}");
        let finding = findings.into_iter().next().unwrap();
        assert!(
            finding.message.contains(needle),
            "message {:?} does not contain {needle:?}",
            finding.message
        );
        finding
    }

    /// As [`only`], for a finding that refuses the rulework.
    fn refused_under(output: &str, action: &str, rule: Rule, needle: &str) {
        let finding = only(output, action, rule, needle);
        assert!(finding.refuses(), "{action}");
    }

    /// As [`only`], for a finding of U1: it refuses.
    fn refused(output: &str, action: &str, needle: &str) {
        let finding = only(output, action, Rule::U1, needle);
        assert!(finding.refuses(), "{action}");
    }

    // -- U1 in an operation ---------------------------------------------------

    #[test]
    fn u1_adding_takes_numbers_of_one_measure() {
        assert_clean("amount", &values("ADD", &["$bedrag", "$toeslag"]));
        assert_clean("number days", &values("SUBTRACT", &["$dagen", "$dagen"]));
        assert_clean("number", &values("MAX", &["$aantal", "5"]));
        for operation in ["ADD", "SUBTRACT", "MIN", "MAX"] {
            refused_under(
                "amount",
                &values(operation, &["$bedrag", "$aantal"]),
                Rule::U1,
                &format!(
                    "Unit mismatch in {operation}: cannot combine amount and plain number: \
                     'bedrag' is an amount, 'aantal' is a plain number"
                ),
            );
        }
        refused_under(
            "amount",
            &values("ADD", &["$bedrag", "5000"]),
            Rule::U1,
            "a definition or field that holds money declares type amount",
        );
        // An amount that declares no unit is still no duration.
        let mixed = only(
            "amount",
            &values("ADD", &["$bedrag", "$dagen"]),
            Rule::U1,
            "'bedrag' is an amount, 'dagen' is in days",
        );
        assert_eq!(mixed.severity, Severity::Error);
        // The remedy for a bare number beside an amount is none for days.
        assert!(!mixed.message.contains("literal 0"), "{}", mixed.message);
        let scaled = only(
            "amount",
            &values("MULTIPLY", &["$bedrag", "$procent", "2"]),
            Rule::U1,
            "Unit mismatch in MULTIPLY",
        );
        assert!(!scaled.message.contains("literal 0"), "{}", scaled.message);
    }

    #[test]
    fn u1_a_parameter_declared_amount_is_an_amount() {
        assert_clean("amount", &values("ADD", &["$betaald", "$bedrag"]));
        refused_under(
            "amount",
            &values("ADD", &["$betaald", "$aantal"]),
            Rule::U1,
            "'betaald' is an amount, 'aantal' is a plain number",
        );
    }

    #[test]
    fn what_an_operation_gives_is_an_amount_or_a_number_by_its_measure() {
        // The message of T6 says of each operand what it is.
        let beside_text = |number: &str| {
            let action = format!(
                "    value:\n      operation: ADD\n      values:\n        - operation: {number}\n          values:\n            - $bedrag\n            - $bedrag\n        - $tekst\n"
            );
            let findings = found("string", &action);
            assert_eq!(rules(&findings), vec![Rule::T6], "{findings:#?}");
            findings[0].message.clone()
        };
        let sum = beside_text("ADD");
        assert!(sum.contains("the ADD is an amount"), "{sum}");
        // An amount divided by an amount is a plain number.
        let share = beside_text("DIVIDE");
        assert!(share.contains("the DIVIDE is a number"), "{share}");
    }

    #[test]
    fn u1_beside_an_amount_the_literal_zero_adds_and_a_definition_of_zero_does_not() {
        assert_clean("amount", &values("MAX", &["0", "$bedrag"]));
        assert_clean("amount", &values("SUBTRACT", &["0.0", "$bedrag"]));
        let definitions = "NUL: 0\nGRENS:\n  value: 5000\n  type: amount\n";
        let with = |value: &str| {
            check_defined(
                definitions,
                &execution("amount", &values("MAX", &[value, "$bedrag"])),
            )
        };
        assert_eq!(rules(&with("$NUL")), vec![Rule::U1]);
        // A definition that holds money says so.
        assert!(with("$GRENS").is_empty());
    }

    #[test]
    fn u1_a_plain_number_is_read_in_the_unit_beside_it() {
        assert_clean("number days", &values("ADD", &["$dagen", "$aantal", "2"]));
        assert_clean("number ratio", &values("SUBTRACT", &["1", "$aandeel"]));
    }

    #[test]
    fn u1_an_operand_of_unknown_measure_fits_every_row() {
        // A field of a record: nothing declares its measure.
        assert_clean("amount", &values("ADD", &["$bedrag", "$rij.bedrag"]));
        assert_clean("number days", &values("ADD", &["$dagen", "$rij.dagen"]));
        // It hides no mismatch among the others.
        refused_under(
            "amount",
            &values("ADD", &["$bedrag", "$rij.bedrag", "$dagen"]),
            Rule::U1,
            "Unit mismatch in ADD",
        );
    }

    #[test]
    fn u1_two_declared_units_that_differ_refuse_wherever_they_meet() {
        refused(
            "amount",
            &values("ADD", &["$toeslag", "$dagen"]),
            "Unit mismatch in ADD: cannot combine amount and days",
        );
        refused(
            "number days",
            &values("MIN", &["$dagen", "$maanden"]),
            "cannot combine days and months",
        );
        refused(
            "boolean",
            &compared("GREATER_THAN", "$aandeel", "$procent"),
            "cannot combine ratio and percentage",
        );
        refused(
            "boolean",
            "    value:\n      operation: IN\n      subject: $dagen\n      values:\n        - $maanden\n",
            "Unit mismatch in IN",
        );
        refused(
            "amount",
            &values("MULTIPLY", &["$toeslag", "$toeslag"]),
            "Unit mismatch in MULTIPLY: cannot combine amount and amount",
        );
        refused(
            "number",
            &values("DIVIDE", &["$dagen", "$toeslag"]),
            "Unit mismatch in DIVIDE: cannot combine days and amount",
        );
        // Nested, the measure of the product goes up to the sum.
        let nested = "    value:\n      operation: ADD\n      values:\n        - operation: MULTIPLY\n          values:\n            - $toeslag\n            - 2\n        - $dagen\n";
        refused("amount", nested, "cannot combine amount and days");
    }

    #[test]
    fn u1_a_string_among_the_outcomes_of_an_if_is_for_t6() {
        // Operands of which one is no number are not held against the
        // tables: the string among the outcomes is T6's, and it refuses.
        let outcomes = "    value:\n      operation: IF\n      cases:\n        - when: {operation: GREATER_THAN, subject: $aantal, value: 1}\n          then: $dagen\n        - when: {operation: GREATER_THAN, subject: $aantal, value: 0}\n          then: $toeslag\n      default: $tekst\n";
        let findings = found("amount", outcomes);
        assert!(
            findings
                .iter()
                .all(|finding| !finding.message.contains("Unit mismatch")),
            "{findings:#?}"
        );
        assert!(
            findings
                .iter()
                .any(|finding| finding.rule == Rule::T6 && finding.refuses()),
            "{findings:#?}"
        );
    }

    #[test]
    fn u1_a_refusal_names_the_first_operand_that_fits_no_row() {
        // The literal beside the amount is refused before the days are.
        let finding = only(
            "amount",
            &values("ADD", &["$toeslag", "100", "$dagen"]),
            Rule::U1,
            "Unit mismatch in ADD: cannot combine amount and plain number: 'toeslag' is an \
             amount, the literal is a plain number, 'dagen' is in days",
        );
        assert!(finding.refuses());
    }

    #[test]
    fn u1_a_product_of_unknown_measure_is_one_of_what_the_table_gives() {
        let nested = |outer: &str, inner: &str, operand: &str, beside: &str| {
            format!(
                "    value:\n      operation: {outer}\n      values:\n        - operation: {inner}\n          values:\n            - $dagen\n            - {operand}\n        - {beside}\n"
            )
        };
        // Days times a field of a record are in days, or an amount when the
        // field is one. Neither adds to months.
        refused(
            "number months",
            &nested("ADD", "MULTIPLY", "$rij.factor", "$maanden"),
            "Unit mismatch in ADD: cannot combine number and months: the MULTIPLY is an amount \
             or in days, 'maanden' is in months",
        );
        // Both add to what they can be, and the sum is then that.
        assert_clean(
            "number days",
            &nested("ADD", "MULTIPLY", "$rij.factor", "$dagen"),
        );
        assert_clean(
            "amount",
            &nested("ADD", "MULTIPLY", "$rij.factor", "$bedrag"),
        );
        // Rounded, the product is still one of the two.
        let rounded = "    value:\n      operation: ADD\n      values:\n        - operation: ROUND\n          precision: 0\n          value:\n            operation: MULTIPLY\n            values:\n              - $dagen\n              - $rij.factor\n        - $maanden\n";
        refused(
            "number months",
            rounded,
            "the ROUND is an amount or in days",
        );
        // Days divided by such a field are in days or plain: how many times
        // the one fits in the other. A plain number adds to months, so the
        // tables take the sum.
        assert_clean(
            "number months",
            &nested("ADD", "DIVIDE", "$rij.factor", "$maanden"),
        );
        // A product of two fields may be anything, and claims nothing.
        let unknown = "    value:\n      operation: ADD\n      values:\n        - operation: MULTIPLY\n          values:\n            - $rij.a\n            - $rij.b\n        - $maanden\n";
        assert_clean("number months", unknown);
    }

    #[test]
    fn u1_an_amount_divided_by_an_amount_is_plain_and_by_a_duration_an_amount() {
        // An amount divided by an amount is a plain number, which is read in
        // the unit beside it.
        let share = "        - operation: DIVIDE\n          values:\n            - $toeslag\n            - $toeslag\n";
        let added = |unit: &str| {
            format!("    value:\n      operation: ADD\n      values:\n{share}        - {unit}\n")
        };
        assert_clean("number days", &added("$dagen"));
        assert_clean("number percentage", &added("$procent"));
        // An amount divided by a duration is an amount, as an amount times
        // one is.
        assert_clean("amount", &values("DIVIDE", &["$toeslag", "$dagen"]));
        assert_clean("amount", &values("MULTIPLY", &["$toeslag", "$dagen"]));
    }

    #[test]
    fn u1_what_a_refused_operation_gives_has_no_measure() {
        // The product is refused. What stands beside it is then held
        // against nothing, so the one mistake gives one finding.
        // Were the product an amount, the days beside it would be a second
        // finding; were the sum then in days, the output would be a third.
        let action = "    value:\n      operation: ADD\n      values:\n        - operation: MULTIPLY\n          values:\n            - $toeslag\n            - $procent\n        - $dagen\n";
        refused("amount", action, "Unit mismatch in MULTIPLY");
        refused("number months", action, "Unit mismatch in MULTIPLY");
    }

    /// Days times, or divided by, a field of a record, as the value of the
    /// action or under `key` in an operation.
    fn scaled(operation: &str, indent: &str) -> String {
        format!(
            "operation: {operation}\n{indent}values:\n{indent}  - $dagen\n{indent}  - $rij.factor\n"
        )
    }

    #[test]
    fn u1_an_output_takes_a_value_that_can_be_what_it_declares() {
        let assigned =
            |operation: &str| format!("    value:\n      {}", scaled(operation, "      "));
        // Days or an amount: no months, and no plain number.
        refused(
            "number months",
            &assigned("MULTIPLY"),
            "output is in months but the MULTIPLY is an amount or in days",
        );
        refused(
            "number",
            &assigned("MULTIPLY"),
            "output is a plain number but the MULTIPLY is an amount or in days",
        );
        // It can be what these outputs declare.
        assert_clean("number days", &assigned("MULTIPLY"));
        assert_clean("amount", &assigned("MULTIPLY"));
        // Days or plain: a plain number goes into any output.
        for output in ["number months", "number days", "number", "amount"] {
            assert_clean(output, &assigned("DIVIDE"));
        }
    }

    #[test]
    fn u1_a_count_of_date_add_can_be_plain_or_in_the_unit_of_its_name() {
        let added = |part: &str, operation: &str| {
            format!(
                "    value:\n      operation: DATE_ADD\n      date: $datum\n      {part}:\n        {}",
                scaled(operation, "        ")
            )
        };
        refused(
            "date",
            &added("months", "MULTIPLY"),
            "DATE_ADD 'months' takes a plain number or a number in months, and the MULTIPLY is \
             an amount or in days",
        );
        assert_clean("date", &added("days", "MULTIPLY"));
        // Days divided by the field may be a plain count.
        assert_clean("date", &added("months", "DIVIDE"));
        assert_clean("date", &added("days", "DIVIDE"));
    }

    #[test]
    fn u1_multiplying_follows_the_table() {
        assert_clean("amount", &values("MULTIPLY", &["$bedrag", "$aandeel"]));
        assert_clean("amount", &values("MULTIPLY", &["$bedrag", "12"]));
        assert_clean("number days", &values("MULTIPLY", &["$dagen", "$aandeel"]));
        assert_clean("number", &values("MULTIPLY", &["$aantal", "$aandeel"]));
        assert_clean(
            "number percentage",
            &values("MULTIPLY", &["$procent", "$aantal"]),
        );
        // A daily amount times a number of days.
        assert_clean("amount", &values("MULTIPLY", &["$toeslag", "$dagen"]));
        // A percentage of an amount is no product.
        refused_under(
            "amount",
            &values("MULTIPLY", &["$toeslag", "$procent"]),
            Rule::U1,
            "Unit mismatch in MULTIPLY: cannot combine amount and percentage",
        );
        // One product pairs an amount with one duration.
        refused(
            "amount",
            &values("MULTIPLY", &["$bedrag", "$dagen", "$dagen"]),
            "Unit mismatch in MULTIPLY",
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
    fn u1_a_percentage_of_a_number_is_what_that_number_is() {
        // 21 percent of an amount is an amount, declared or written out.
        assert_clean("amount", &percentage_of("$procent", "$bedrag"));
        assert_clean("amount", &percentage_of("21", "$bedrag"));
        assert_clean("amount", &percentage_of("$aantal", "$toeslag"));
        assert_clean("number days", &percentage_of("50", "$dagen"));
        assert_clean("number ratio", &percentage_of("$procent", "$aandeel"));
        assert_clean("number", &percentage_of("$procent", "$aantal"));
        // A field of a record has no known measure and fits either side.
        assert_clean("amount", &percentage_of("$rij.tarief", "$bedrag"));
        assert_clean("number", &percentage_of("$procent", "$rij.grondslag"));
        // The result is an amount, which a number output does not take.
        refused_under(
            "number",
            &percentage_of("$procent", "$bedrag"),
            Rule::T4,
            "output is declared number but the PERCENTAGE_OF is an amount",
        );
        refused_under(
            "number",
            &percentage_of("$procent", "$dagen"),
            Rule::U1,
            "the PERCENTAGE_OF is in days and the output declares no unit",
        );
    }

    #[test]
    fn u1_the_percentage_of_a_percentage_of_is_in_percentage_or_plain() {
        for (percentage, phrase) in [
            ("$aandeel", "'aandeel' is in ratio"),
            ("$bedrag", "'bedrag' is an amount"),
            ("$dagen", "'dagen' is in days"),
        ] {
            let action = percentage_of(percentage, "$vergoeding");
            let finding = only("amount", &action, Rule::U1, phrase);
            assert_eq!(finding.severity, Severity::Error, "{percentage}");
            assert!(
                finding
                    .message
                    .starts_with("Unit mismatch in PERCENTAGE_OF: cannot combine percentage and"),
                "{}",
                finding.message
            );
            assert!(
                finding
                    .message
                    .ends_with("in hundredths: 21 for 21 percent"),
                "{}",
                finding.message
            );
        }
        // No measure is claimed for what a refused operation gives.
        refused_under(
            "number days",
            &percentage_of("$aandeel", "$bedrag"),
            Rule::U1,
            "Unit mismatch in PERCENTAGE_OF",
        );
    }

    #[test]
    fn u2_a_large_percentage_of_a_ratio_is_no_large_ratio() {
        // 21 is read as a percentage, whatever `of` is measured in.
        assert_clean("number ratio", &percentage_of("21", "$aandeel"));
    }

    #[test]
    fn t6_percentage_of_takes_numbers_only() {
        refused_under(
            "amount",
            &percentage_of("$tekst", "$bedrag"),
            Rule::T6,
            "PERCENTAGE_OF is not defined for (string, number)",
        );
        refused_under(
            "number",
            &percentage_of("$procent", "$datum"),
            Rule::T6,
            "PERCENTAGE_OF is not defined for (number, date)",
        );
    }

    #[test]
    fn u1_dividing_follows_the_table() {
        assert_clean("amount", &values("DIVIDE", &["$bedrag", "12"]));
        assert_clean("amount", &values("DIVIDE", &["$bedrag", "$maanden"]));
        // How many times the one fits in the other: a plain number, which an
        // output that stores it as a share declares a ratio.
        assert_clean("number", &values("DIVIDE", &["$bedrag", "$toeslag"]));
        assert_clean("number ratio", &values("DIVIDE", &["$bedrag", "$toeslag"]));
        assert_clean("number", &values("DIVIDE", &["$dagen", "$dagen"]));
        // One dimension, two units.
        refused_under(
            "number",
            &values("DIVIDE", &["$maanden", "$dagen"]),
            Rule::U1,
            "Unit mismatch in DIVIDE: cannot combine months and days",
        );
        refused_under(
            "number",
            &values("DIVIDE", &["$aantal", "$bedrag"]),
            Rule::U1,
            "cannot combine plain number and amount",
        );
    }

    #[test]
    fn u1_comparing_reads_a_plain_number_beside_an_amount_as_eurocents() {
        assert_clean("boolean", &compared("GREATER_THAN", "$bedrag", "2500000"));
        assert_clean("boolean", &compared("EQUALS", "$bedrag", "$aantal"));
        assert_clean("boolean", &compared("LESS_THAN", "$dagen", "30"));
        assert_clean(
            "boolean",
            "    value:\n      operation: IN\n      subject: $bedrag\n      values:\n        - 100\n        - $toeslag\n",
        );
        refused_under(
            "boolean",
            &compared("LESS_THAN", "$bedrag", "$dagen"),
            Rule::U1,
            "Unit mismatch in LESS_THAN: cannot combine amount and days",
        );
        // Two dates, and two strings, have no measure.
        assert_clean("boolean", &compared("LESS_THAN", "$datum", "'2025-01-01'"));
    }

    fn choice(then: &str, default: &str) -> String {
        format!(
            "    value:\n      operation: IF\n      cases:\n        - when:\n            operation: GREATER_THAN\n            subject: $aantal\n            value: 1\n          then: {then}\n      default: {default}\n"
        )
    }

    #[test]
    fn u1_the_outcomes_of_an_if_have_one_measure() {
        assert_clean("amount", &choice("$bedrag", "0"));
        assert_clean("amount", &choice("$bedrag", "5000"));
        assert_clean("number days", &choice("$dagen", "30"));
        assert_clean("amount", &choice("$bedrag", "$rij.bedrag"));
        // Each outcome is held against the output too, which says the same.
        let findings = found("amount", &choice("$bedrag", "$dagen"));
        assert_eq!(rules(&findings), vec![Rule::U1, Rule::U1], "{findings:#?}");
        assert!(
            findings[1]
                .message
                .contains("Unit mismatch in IF: cannot combine amount and days"),
            "{}",
            findings[1].message
        );
        // The chosen amount is one in the sum above it.
        let nested = "    value:\n      operation: ADD\n      values:\n        - $bedrag\n        - operation: IF\n          cases:\n            - when: {operation: GREATER_THAN, subject: $aantal, value: 1}\n              then: $toeslag\n          default: 0\n";
        assert_clean("amount", nested);
    }

    #[test]
    fn u1_rounding_keeps_the_measure() {
        let rounded = |value: &str| {
            format!(
                "    value:\n      operation: ROUND\n      value: {value}\n      precision: 0\n"
            )
        };
        assert_clean("amount", &rounded("$bedrag"));
        assert_clean("number days", &rounded("$dagen"));
        refused_under(
            "number",
            &rounded("$dagen"),
            Rule::U1,
            "the ROUND is in days and the output declares no unit",
        );
    }

    #[test]
    fn u1_a_reduction_has_the_measure_of_its_elements() {
        let sum = |body: &str| {
            format!(
                "    value:\n      operation: FOREACH\n      collection: $rij.regels\n      as: regel\n      body: {body}\n      combine: ADD\n"
            )
        };
        // An element of a collection has no declared measure.
        assert_clean("amount", &sum("$regel.bedrag"));
        assert_clean("number", &sum("$regel.bedrag"));
        refused_under(
            "number",
            &sum("$bedrag"),
            Rule::T4,
            "output is declared number but the FOREACH is an amount",
        );
    }

    // -- U1 for the date operations --------------------------------------------

    #[test]
    fn u1_an_age_is_in_years_and_a_date_difference_in_the_unit_it_names() {
        let age = "    value:\n      operation: AGE\n      date_of_birth: $datum\n      reference_date: $referencedate\n";
        assert_clean("number years", age);
        refused_under(
            "number",
            age,
            Rule::U1,
            "the AGE is in years and the output declares no unit; declare `type_spec.unit: years`",
        );
        refused_under(
            "number months",
            age,
            Rule::U1,
            "output is in months but the AGE is in years",
        );
        let difference = |unit: &str| {
            format!(
                "    value:\n      operation: DATE_DIFF\n      from: $datum\n      to: $referencedate\n      in: {unit}\n"
            )
        };
        assert_clean("number days", &difference("days"));
        refused_under(
            "number days",
            &difference("months"),
            Rule::U1,
            "output is in days but the DATE_DIFF is in months",
        );
        // A unit that is computed is not known.
        assert_clean("number", &difference("$rij.eenheid"));
    }

    #[test]
    fn u1_a_part_of_a_date_is_a_plain_number() {
        let part = "    value:\n      operation: DATE_PART\n      date: $datum\n      in: year\n";
        assert_clean("number", part);
        let weekday = "    value:\n      operation: DAY_OF_WEEK\n      date: $datum\n";
        assert_clean("number", weekday);
        // The Leerplichtwet counts school days by adding weekday numbers to
        // a difference in days.
        let school_days = "    value:\n      operation: ADD\n      values:\n        - $dagen\n        - operation: DAY_OF_WEEK\n          date: $datum\n";
        assert_clean("number days", school_days);
        assert_clean(
            "number",
            &values("SUBTRACT", &["$referencedate.year", "$aantal"]),
        );
    }

    #[test]
    fn u1_a_count_of_date_add_is_plain_or_in_the_unit_of_its_name() {
        let add = |count: &str| {
            format!(
                "    value:\n      operation: DATE_ADD\n      date: $datum\n      months: {count}\n"
            )
        };
        assert_clean("date", &add("6"));
        assert_clean("date", &add("$maanden"));
        assert_clean("date", &add("$rij.termijn"));
        refused_under(
            "date",
            &add("$dagen"),
            Rule::U1,
            "DATE_ADD 'months' takes a plain number or a number in months, and 'dagen' is in days",
        );
        refused_under("date", &add("$bedrag"), Rule::U1, "'bedrag' is an amount");
    }

    #[test]
    fn u1_the_parts_of_a_date_are_plain_numbers() {
        let date = |year: &str| {
            format!(
                "    value:\n      operation: DATE\n      year: {year}\n      month: 1\n      day: 1\n"
            )
        };
        assert_clean("date", &date("$referencedate.year"));
        assert_clean("date", &date("$aantal"));
        // A part of the reference date is one too, and no amount.
        refused_under(
            "amount",
            &values("ADD", &["$bedrag", "$referencedate.year"]),
            Rule::U1,
            "'referencedate.year' is a plain number",
        );
        refused_under(
            "date",
            &date("$bedrag"),
            Rule::U1,
            "Unit mismatch in DATE: cannot combine plain number and amount",
        );
    }

    // -- T4 and U1 where a value meets its output ---------------------------------

    #[test]
    fn t4_an_amount_is_no_value_for_a_number_output() {
        refused_under(
            "number",
            "    value: $bedrag\n",
            Rule::T4,
            "output is declared number but 'bedrag' is an amount; declare the output amount",
        );
        refused_under(
            "number",
            &values("ADD", &["$bedrag", "$toeslag"]),
            Rule::T4,
            "the ADD is an amount",
        );
        refused_under(
            "number",
            &choice("$aantal", "$bedrag"),
            Rule::T4,
            "'bedrag' is an amount",
        );
        // A plain number is a value for an amount output, and for one in a
        // unit.
        assert_clean("amount", "    value: $aantal\n");
        assert_clean("amount", "    value: 5000\n");
        assert_clean("number days", "    value: $aantal\n");
    }

    #[test]
    fn u1_an_output_takes_a_number_in_its_unit_and_declares_the_unit_its_value_has() {
        assert_clean("number days", "    value: $dagen\n");
        refused_under(
            "number",
            "    value: $dagen\n",
            Rule::U1,
            "'dagen' is in days and the output declares no unit",
        );
        refused_under(
            "number months",
            "    value: $dagen\n",
            Rule::U1,
            "output is in months but 'dagen' is in days",
        );
        refused_under(
            "amount",
            "    value: $dagen\n",
            Rule::U1,
            "output is an amount but 'dagen' is in days",
        );
        refused_under(
            "number days",
            "    value: $bedrag\n",
            Rule::U1,
            "output is in days but 'bedrag' is an amount",
        );
    }

    #[test]
    fn t4_holds_every_value_and_refuses_what_it_refused_for_a_literal() {
        // A literal and a RECORD were held before RFC-055, and still refuse.
        let literal = only(
            "number",
            "    value: tekst\n",
            Rule::T4,
            "is assigned a string literal",
        );
        assert!(literal.refuses());
        let branch = only(
            "number",
            &choice("$rij.veld", "tekst"),
            Rule::T4,
            "a branch assigns a string literal",
        );
        assert!(branch.refuses());
        // A reference and the result of an operation are held since RFC-055.
        refused_under(
            "number",
            "    value: $datum\n",
            Rule::T4,
            "output is declared number but is assigned 'datum', which is a date",
        );
        refused_under(
            "string",
            &compared("EQUALS", "$aantal", "1"),
            Rule::T4,
            "output is declared string but is assigned the EQUALS, which gives a boolean",
        );
        refused_under(
            "boolean",
            &choice("$rij.veld", "$aantal"),
            Rule::T4,
            "output is declared boolean but a branch assigns 'aantal', which is a number",
        );
        // A value whose type is not known makes no claim.
        assert_clean("boolean", "    value: $rij.veld\n");
    }

    #[test]
    fn u1_a_parameter_is_measured_in_what_it_declares_as_an_input_is() {
        assert_clean("number days", &values("ADD", &["$dagen", "$termijn"]));
        assert_clean("amount", &values("ADD", &["$bedrag", "$vergoeding"]));
        // Without a unit it is a plain number, read in the unit beside it.
        assert_clean("number days", &values("ADD", &["$dagen", "$gegeven"]));
        // In another unit than the one beside it, it refuses the rulework.
        refused_under(
            "number days",
            &values("ADD", &["$maanden", "$termijn"]),
            Rule::U1,
            "Unit mismatch in ADD",
        );
        refused_under(
            "amount",
            &values("ADD", &["$bedrag", "$termijn"]),
            Rule::U1,
            "Unit mismatch in ADD",
        );
    }

    #[test]
    fn u1_the_unit_euro_on_a_parameter_is_refused() {
        let findings = check(
            "parameters:\n  - name: prijs\n    type: number\n    type_spec:\n      unit: euro\n\
             output:\n  - name: x\n    type: number\nactions:\n  - output: x\n    value: 1\n",
        );
        assert_eq!(rules(&findings), vec![Rule::U1], "{findings:#?}");
        assert_eq!(findings[0].location.to_string(), "parameter 'prijs'");
        assert!(findings[0].message.contains("the unit euro is not read"));
        assert!(findings[0].refuses());
    }

    // -- units of the released schemas -------------------------------------------

    #[test]
    fn u1_eurocent_on_a_number_is_an_amount_and_euro_is_refused() {
        let law_of = |ty: &str, unit: &str| {
            format!(
                "input:\n  - name: prijs\n    type: {ty}\n    type_spec:\n      unit: {unit}\n    source: {{}}\n  - name: bedrag\n    type: amount\n    type_spec:\n      unit: eurocent\n    source: {{}}\noutput:\n  - name: x\n    type: amount\nactions:\n  - output: x\n    operation: ADD\n    values:\n      - $prijs\n      - $bedrag\n"
            )
        };
        let law = |unit: &str| law_of("number", unit);
        assert!(check(&law("eurocent")).is_empty());
        // A number in `euro` is refused where it is declared. It has no
        // measure, so the sum it stands in is held against nothing.
        for ty in ["number", "amount"] {
            let findings = check(&law_of(ty, "euro"));
            assert_eq!(rules(&findings), vec![Rule::U1], "{findings:#?}");
            assert_eq!(findings[0].location.to_string(), "input 'prijs'");
            assert!(findings[0].message.contains("the unit euro is not read"));
            assert!(findings[0].refuses());
        }
    }

    /// A law with one declaration of `ty` in the unit `days`, as an input,
    /// an output, a parameter or a definition, and nothing that reads it.
    fn declaring(place: &str, ty: &str) -> Vec<Finding> {
        let field = format!("  - name: veld\n    type: {ty}\n    type_spec:\n      unit: days\n");
        let rest =
            "output:\n  - name: x\n    type: number\nactions:\n  - output: x\n    value: 1\n";
        match place {
            "input" => check(&format!("input:\n{field}    source: {{}}\n{rest}")),
            "parameter" => check(&format!("parameters:\n{field}{rest}")),
            "output" => check(&format!(
                "input:\n  - name: bron\n    type: {ty}\n    source: {{}}\noutput:\n{field}actions:\n  - output: veld\n    value: $bron\n"
            )),
            _ => panic!("no declaration of {place}"),
        }
    }

    #[test]
    fn u1_a_unit_on_a_field_that_is_no_number_is_refused() {
        for place in ["input", "output", "parameter"] {
            for (ty, named) in [
                ("string", "a string"),
                ("object", "an object"),
                ("array", "an array"),
                ("date", "a date"),
                ("boolean", "a boolean"),
            ] {
                let findings = declaring(place, ty);
                assert_eq!(
                    rules(&findings),
                    vec![Rule::U1],
                    "{place} {ty} {findings:#?}"
                );
                assert_eq!(findings[0].location.to_string(), format!("{place} 'veld'"));
                assert_eq!(
                    findings[0].message,
                    format!(
                        "the unit days is not read on {named}: only a number has a unit; drop \
                         the unit, or declare type number when the field holds a number in days"
                    )
                );
                assert!(findings[0].refuses());
            }
            // A number has a unit, and an amount of a released schema may
            // carry one that says nothing.
            for ty in ["number", "amount"] {
                let findings = declaring(place, ty);
                assert!(
                    findings
                        .iter()
                        .all(|finding| !finding.message.contains("not read")),
                    "{place} {ty} {findings:#?}"
                );
            }
        }
    }

    #[test]
    fn u1_a_unit_on_an_open_term_that_is_no_number_is_refused() {
        let alone = |term: &str| super::super::check_law_alone(&delegating(term));
        for (ty, named) in [
            ("string", "a string"),
            ("object", "an object"),
            ("array", "an array"),
            ("date", "a date"),
            ("boolean", "a boolean"),
        ] {
            let findings: Vec<Finding> = alone(&format!("type: {ty}\ntype_spec:\n  unit: days"))
                .into_iter()
                .filter(|finding| finding.location.to_string() == "open term 'tarief'")
                .collect();
            assert_eq!(rules(&findings), vec![Rule::U1], "{ty} {findings:#?}");
            assert_eq!(
                findings[0].location,
                Place::OpenTerm {
                    name: "tarief".to_string()
                }
            );
            assert_eq!(
                findings[0].message,
                format!(
                    "the unit days is not read on {named}: only a number has a unit; drop the \
                     unit, or declare type number when the field holds a number in days"
                )
            );
            assert!(findings[0].refuses());
        }
        // A term that is no number is not refused for its precision, and a
        // number has a unit.
        let at_the_term = |term: &str| {
            alone(term)
                .into_iter()
                .filter(|finding| matches!(finding.location, Place::OpenTerm { .. }))
                .count()
        };
        assert_eq!(at_the_term("type: string\ntype_spec:\n  precision: 2"), 0);
        assert_eq!(at_the_term("type: string"), 0);
        assert_eq!(at_the_term(IN_PERCENTAGE), 0);
        assert_eq!(at_the_term("type: amount"), 0);
        // A term has a `type_spec` from schema v0.9.0 only, which has no
        // unit on an amount: not the one an earlier schema wrote on a field.
        for unit in ["days", "eurocent"] {
            let amount: Vec<Finding> = alone(&format!("type: amount\ntype_spec:\n  unit: {unit}"))
                .into_iter()
                .filter(|finding| matches!(finding.location, Place::OpenTerm { .. }))
                .collect();
            assert_eq!(rules(&amount), vec![Rule::U1], "{amount:#?}");
            assert!(
                amount[0]
                    .message
                    .starts_with(&format!("the unit {unit} is not read on an amount")),
                "{}",
                amount[0].message
            );
        }
        // The unit RFC-055 drops is refused on a term as on a field.
        let euro = alone("type: number\ntype_spec:\n  unit: euro");
        assert!(
            euro.iter().any(|finding| finding.rule == Rule::U1
                && finding.location.to_string() == "open term 'tarief'"
                && finding.message.starts_with("the unit euro is not read")),
            "{euro:#?}"
        );
    }

    /// The finding refuses the rulework where it loads, not only in the
    /// checker.
    #[test]
    fn u1_a_unit_on_an_open_term_that_is_no_number_refuses_the_load() {
        let law = |term: &str| {
            format!(
                r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.9.0/schema/v0.9.0/schema.json
$id: wet
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '4'
    text: t
    machine_readable:
      open_terms:
        - id: termijn
          {term}
      execution:
        output:
          - name: x
            type: number
        actions:
          - output: x
            value: 1
"#
            )
        };
        let load = |term: &str| crate::service::LawExecutionService::new().load_law(&law(term));
        for (term, named) in [("type: string", "a string"), ("type: amount", "an amount")] {
            let err =
                load(&format!("{term}\n          type_spec: {{unit: days}}")).expect_err(term);
            let why = format!("[U1] the unit days is not read on {named}");
            let sentence = err.to_string();
            assert!(
                sentence.contains(&why) && sentence.contains("open term 'termijn'"),
                "{why}: {sentence}"
            );
        }
        load("type: number\n          type_spec: {unit: days}").unwrap();
        load("type: string").unwrap();
    }

    #[test]
    fn u1_a_unit_on_a_definition_that_holds_no_number_is_refused() {
        let execution =
            "output:\n  - name: x\n    type: number\nactions:\n  - output: x\n    value: 1\n";
        let unit = "\n  type_spec:\n    unit: days\n";
        let not_read = |definitions: &str| {
            let findings = check_defined(definitions, execution);
            let named: Vec<String> = findings
                .iter()
                .filter(|finding| finding.message.contains("is not read on"))
                .map(|finding| format!("{}: {}", finding.location, finding.message))
                .collect();
            named.join("\n")
        };
        // By the type it declares, and without one by the value it holds.
        let declared = not_read(&format!("NAAM:\n  value: 5\n  type: string{unit}"));
        assert!(
            declared.starts_with("definition 'NAAM': the unit days is not read on a string"),
            "{declared}"
        );
        let held = not_read(&format!("NAAM:\n  value: tekst{unit}"));
        assert!(
            held.starts_with("definition 'NAAM': the unit days is not read on a string"),
            "{held}"
        );
        assert_eq!(not_read(&format!("DUUR:\n  value: 5{unit}")), "");
        assert_eq!(
            not_read(&format!("DUUR:\n  value: 5\n  type: number{unit}")),
            ""
        );
    }

    #[test]
    fn u1_a_field_of_a_record_has_no_measure() {
        // Nothing declares what a field of a record is measured in, so it
        // fits beside any number.
        assert_clean("number days", &values("ADD", &["$rij.duur", "$dagen"]));
        assert_clean("amount", &values("ADD", &["$toeslag", "$rij.duur"]));
    }

    // -- U2 ----------------------------------------------------------------------

    #[test]
    fn u2_a_ratio_above_ten_is_probably_a_percentage() {
        let warned = |findings: Vec<Finding>, needle: &str| {
            assert_eq!(rules(&findings), vec![Rule::U2], "{findings:#?}");
            assert_eq!(findings[0].severity, Severity::Warning);
            assert!(
                findings[0].message.contains(needle),
                "{}",
                findings[0].message
            );
        };
        let definition = |value: &str| {
            check_defined(
                &format!(
                    "TARIEF:\n  value: {value}\n  type: number\n  type_spec:\n    unit: ratio\n"
                ),
                &execution("number ratio", "    value: $TARIEF\n"),
            )
        };
        warned(
            definition("13.7"),
            "definition 'TARIEF' is a ratio above 10",
        );
        assert!(definition("0.137").is_empty());
        // Ten itself is not above ten, and a small ratio cannot be told.
        assert!(definition("10").is_empty());
        assert!(definition("1.896").is_empty());
        // A literal that is read as a ratio beside one.
        warned(
            found("boolean", &compared("GREATER_THAN", "$aandeel", "50")),
            "the literal is a ratio above 10",
        );
        warned(
            found("number ratio", &values("ADD", &["$aandeel", "20"])),
            "the literal is a ratio above 10",
        );
        // A literal assigned to an output in ratio.
        warned(
            found("number ratio", "    value: 21\n"),
            "the literal is a ratio above 10",
        );
        // Ten itself is not above ten; a fraction above it is.
        assert_clean("boolean", &compared("GREATER_THAN", "$aandeel", "10"));
        warned(
            found("boolean", &compared("GREATER_THAN", "$aandeel", "10.5")),
            "the literal is a ratio above 10",
        );
        // A plain number that scales a ratio is not read as one.
        assert_clean("number", &values("MULTIPLY", &["$aandeel", "100"]));
        assert_clean("boolean", &compared("GREATER_THAN", "$procent", "50"));
    }

    // -- an input that reads an output ---------------------------------------------

    /// A law `bron` with one output, and a law that reads it into an input.
    fn reading(output: &str, input: &str) -> Vec<Finding> {
        let declared = |declaration: &str| match declaration.split_once(' ') {
            Some((ty, unit)) => format!("{ty}\n            type_spec:\n              unit: {unit}"),
            None => declaration.to_string(),
        };
        let bron = format!(
            "$id: bron\nregulatory_layer: WET\npublication_date: '2025-01-01'\narticles:\n  - number: '1'\n    text: t\n    machine_readable:\n      execution:\n        output:\n          - name: uitkomst\n            type: {}\n        actions:\n          - output: uitkomst\n            value: 1\n",
            declared(output)
        );
        let afnemer = format!(
            "$id: afnemer\nregulatory_layer: WET\npublication_date: '2025-01-01'\narticles:\n  - number: '1'\n    text: t\n    machine_readable:\n      execution:\n        input:\n          - name: gelezen\n            type: {}\n            source:\n              regulation: bron\n              output: uitkomst\n        output:\n          - name: x\n            type: boolean\n        actions:\n          - output: x\n            value: true\n",
            declared(input)
        );
        let bron = ArticleBasedLaw::from_yaml_str(&bron).unwrap();
        let afnemer = ArticleBasedLaw::from_yaml_str(&afnemer).unwrap();
        let lookup = |id: &str| (id == "bron").then_some(&bron);
        check_law(&afnemer, &lookup)
    }

    #[test]
    fn an_input_has_the_type_and_the_unit_of_the_output_it_reads() {
        assert!(reading("amount", "amount").is_empty());
        assert!(reading("number days", "number days").is_empty());
        // Units are compared when both declare one.
        assert!(reading("number days", "number").is_empty());
        let other_type = reading("amount", "number");
        assert_eq!(rules(&other_type), vec![Rule::T4], "{other_type:#?}");
        assert!(other_type[0].message.contains(
            "'gelezen' is declared number and takes 'uitkomst' from bron, which is declared amount"
        ));
        assert!(other_type[0].refuses());
        assert_eq!(other_type[0].location.to_string(), "input 'gelezen'");
        assert_eq!(rules(&reading("number", "string")), vec![Rule::T4]);
        let other_unit = reading("number months", "number days");
        assert_eq!(rules(&other_unit), vec![Rule::U1], "{other_unit:#?}");
        assert!(
            other_unit[0].message.contains(
                "'gelezen' is in days and takes 'uitkomst' from bron, which is in months"
            )
        );
    }
    // -- An open term that declares `type_spec` (schema v0.9.0) -----------------

    /// A law whose article 4 leaves `tarief` open, declared as `term` says
    /// (the lines under its id), and computes a levy with it.
    fn delegating(term: &str) -> ArticleBasedLaw {
        let term: String = term
            .lines()
            .map(|line| format!("          {line}\n"))
            .collect();
        let yaml = format!(
            r#"
$id: wet
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '4'
    text: t
    machine_readable:
      definitions:
        VAST_AANDEEL:
          value: 0.21
          type: number
          type_spec:
            unit: ratio
      open_terms:
        - id: tarief
{term}
      execution:
        parameters:
          - name: grondslag
            type: amount
          - name: aandeel
            type: number
            type_spec:
              unit: ratio
          - name: procent
            type: number
            type_spec:
              unit: percentage
        output:
          - name: heffing
            type: amount
        actions:
          - output: heffing
            value:
              operation: PERCENTAGE_OF
              percentage: $tarief
              of: $grondslag
"#
        );
        ArticleBasedLaw::from_yaml_str(&yaml).unwrap_or_else(|e| panic!("{e}\n{yaml}"))
    }

    /// A regulation whose output `tarief`, declared as `output` says
    /// ([`execution`]), implements the term of [`delegating`].
    fn implementing(output: &str) -> ArticleBasedLaw {
        let declared = match output.split_once(' ') {
            Some((ty, unit)) => format!("{ty}\n            type_spec:\n              unit: {unit}"),
            None => output.to_string(),
        };
        let yaml = format!(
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
          open_term: tarief
      execution:
        output:
          - name: tarief
            type: {declared}
        actions:
          - output: tarief
            value: 1
"#
        );
        ArticleBasedLaw::from_yaml_str(&yaml).unwrap_or_else(|e| panic!("{e}\n{yaml}"))
    }

    const IN_PERCENTAGE: &str = "type: number\ntype_spec:\n  unit: percentage";

    #[test]
    fn u1_an_implementing_output_has_the_unit_its_open_term_declares() {
        let implemented = |term: &str, output: &str| {
            let wet = delegating(term);
            let lookup = |id: &str| (id == "wet").then_some(&wet);
            check_law(&implementing(output), &lookup)
        };
        assert!(implemented(IN_PERCENTAGE, "number percentage").is_empty());
        // Units are compared when both declare one.
        assert!(implemented(IN_PERCENTAGE, "number").is_empty());
        assert!(implemented("type: number", "number ratio").is_empty());
        assert!(implemented("type: number\ntype_spec:\n  precision: 2", "number ratio").is_empty());
        let other_unit = implemented(IN_PERCENTAGE, "number ratio");
        assert_eq!(rules(&other_unit), vec![Rule::U1], "{other_unit:#?}");
        assert_eq!(other_unit[0].severity, Severity::Error);
        assert_eq!(other_unit[0].location.to_string(), "output 'tarief'");
        assert_eq!(
            other_unit[0].message,
            "'tarief' is in ratio and implements the term 'tarief' of wet article 4, which is in \
             percentage"
        );
        // The delegating law not in view: silent.
        assert!(check_law(&implementing("number ratio"), &|_| None).is_empty());
    }

    #[test]
    fn u1_an_open_term_is_measured_in_the_unit_it_declares() {
        let alone = |term: &str| super::super::check_law_alone(&delegating(term));
        assert!(alone(IN_PERCENTAGE).is_empty());
        // Without a unit the term is of no known measure, and fits.
        assert!(alone("type: number").is_empty());
        assert!(alone("type: number\ntype_spec:\n  precision: 2").is_empty());
        let ratio = alone("type: number\ntype_spec:\n  unit: ratio");
        assert_eq!(rules(&ratio), vec![Rule::U1], "{ratio:#?}");
        assert_eq!(ratio[0].severity, Severity::Error);
        assert!(
            ratio[0]
                .message
                .contains("cannot combine percentage and ratio: 'tarief' is in ratio"),
            "{}",
            ratio[0].message
        );
        // An amount is one with or without `type_spec`.
        let amount = alone("type: amount");
        assert_eq!(rules(&amount), vec![Rule::U1], "{amount:#?}");
    }

    /// [`delegating`] with a term declared `term` whose default gives it
    /// `value`.
    fn defaulted(term: &str, value: &str) -> Vec<Finding> {
        let term = format!(
            "{term}\ndefault:\n  actions:\n    - output: tarief\n      value: {value}\n    - \
             output: anders\n      value: tekst"
        );
        super::super::check_law_alone(&delegating(&term))
    }

    #[test]
    fn u1_the_default_of_an_open_term_is_in_the_unit_the_term_declares() {
        assert!(defaulted(IN_PERCENTAGE, "$procent").is_empty());
        assert!(defaulted(IN_PERCENTAGE, "21").is_empty());
        let ratio = defaulted(IN_PERCENTAGE, "$aandeel");
        assert_eq!(rules(&ratio), vec![Rule::U1], "{ratio:#?}");
        assert_eq!(ratio[0].severity, Severity::Error);
        assert_eq!(ratio[0].location.to_string(), "output 'tarief'");
        assert_eq!(
            ratio[0].message,
            "output is in percentage but 'aandeel' is in ratio"
        );
        // Without a unit on the term, units are not compared.
        assert!(defaulted("type: number", "$aandeel").is_empty());
        assert!(defaulted("type: number\ntype_spec:\n  precision: 2", "$aandeel").is_empty());
        // A default runs apart from the article and reads none of its
        // definitions, so the unit of one is no claim about the default.
        assert!(defaulted(IN_PERCENTAGE, "$VAST_AANDEEL").is_empty());
        // Another term is in view, with the unit it declares.
        let own = defaulted("type: number\ntype_spec:\n  unit: ratio", "$tarief");
        assert!(
            own.iter()
                .all(|finding| finding.location.to_string() != "output 'tarief'"),
            "{own:#?}"
        );
    }

    #[test]
    fn the_default_of_an_open_term_has_its_type_and_keeps_its_precision() {
        let whole = "type: number\ntype_spec:\n  precision: 0";
        assert!(defaulted(whole, "21").is_empty());
        let fraction = defaulted(whole, "20.5");
        assert_eq!(rules(&fraction), vec![Rule::P1], "{fraction:#?}");
        assert_eq!(fraction[0].location.to_string(), "output 'tarief'");
        assert!(
            fraction[0]
                .message
                .starts_with("output declares precision 0 and"),
            "{}",
            fraction[0].message
        );
        let text = defaulted(whole, "hoog");
        assert_eq!(rules(&text), vec![Rule::T4], "{text:#?}");
        // A default is held as an action is: the finding refuses.
        assert!(text[0].refuses());
        // A term without `type_spec` has its default held when it runs.
        assert!(defaulted("type: number", "hoog").is_empty());
    }
}
