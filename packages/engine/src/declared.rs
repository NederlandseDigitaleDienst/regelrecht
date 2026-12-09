//! A value held against the type of the field it crosses (RFC-055, "Where a
//! value meets a declaration").
//!
//! Two rules, for two kinds of field. A value that *enters* from outside the
//! rulework (a parameter, an input read from a data source or another law, a
//! finding, a value set into a projection's state) goes through [`admit`],
//! which makes conversions 1, 2, 6 and 7: the writer of such a value is not
//! bound by the format. A value the rulework *computes* for a field it
//! declares (an output, an override, an open term filled by an implementation
//! or its default) goes through [`hold`], which makes only conversions 1 and
//! 2, a date written as text and the reference date: the law that computes
//! it is held to its own declaration.
//!
//! Neither looks at whether a number is an amount or carries a unit, which a
//! value does not show; that is the checker's business at load.
//!
//! A field that declares a `precision` takes no number with more decimals
//! ([`keep_precision`]). Such a value is never rounded to fit: every rounding
//! is one the rulework writes (RFC-055, "Precision"). While the corpora are
//! brought along it is reported and let through as it is, and
//! [`crate::typecheck::REPORTED`] is the switch that makes it a refusal.

use crate::diagnostic::Severity;
use crate::error::{EngineError, Result};
use crate::typecheck::REPORTED;
use crate::types::{ParameterType, Value};
use regelrecht_law_model::{Number, Rounding, TypeSpec};

/// How many decimals past the declared ones a refused number is shown with.
const SHOWN_PAST_DECLARED: i32 = 2;

/// A value where it enters a field of the rulework `law_id`, held against the
/// type the field declares: what the value shows has to be that type. `role`
/// says what the field is (`parameter`, `input`, `finding for open term`),
/// for the error.
///
/// A value without a kind (`null`, unknown, untranslatable) passes; whether
/// an absence is allowed is the nullability check's business (RFC-036). A
/// string in the form `YYYY-MM-DD` and a reference date become a date when
/// they enter a field declared `date`. An integer and a date become their text
/// when they enter a field declared `string`: a BSN or an SBI code written
/// without quotes by whatever wrote the data is still the code it denotes.
///
/// # Errors
///
/// [`EngineError::TypeMismatch`] for a value of another type, and
/// [`EngineError::InvalidDate`] for a string that is no date in a `date`
/// field.
pub(crate) fn admit(
    law_id: &str,
    role: &str,
    name: &str,
    declared: ParameterType,
    value: Value,
) -> Result<Value> {
    let field = Field { law_id, role, name };
    match value {
        // A date is written as text, and stays readable as text where a
        // field declares a string: a date parameter passed on to such a
        // field arrives as the caller wrote it.
        Value::Date(day) if declared == ParameterType::String => Ok(Value::String(day.to_string())),
        // An identifier made of digits (a BSN, a KvK number) arrives as a
        // number from every writer that does not quote it: YAML, JSON, a
        // scenario. A decimal does not, because its notation (`1.50`) is gone
        // by now and its text would not be what was written.
        Value::Int(number) if declared == ParameterType::String => {
            Ok(Value::String(number.to_string()))
        }
        value => field.check(declared, value),
    }
}

/// A value the rulework `law_id` computes for a field it declares, held
/// against the declared type. Only a string in the form `YYYY-MM-DD` and the
/// reference date are converted in a field declared `date` (conversions 1
/// and 2): at run time a date literal cannot be told from a computed text.
/// Refusing the latter is left to the type checker at load, which does not
/// hold every value yet (RFC-055, T4 and T6). An integer or a date in a
/// `string` field is a mismatch, since conversions 6 and 7 are for values
/// whose writer the format does not control.
///
/// # Errors
///
/// As [`admit`].
pub(crate) fn hold(
    law_id: &str,
    role: &str,
    name: &str,
    declared: ParameterType,
    value: Value,
) -> Result<Value> {
    Field { law_id, role, name }.check(declared, value)
}

/// `value` held against the `precision` the field declares in `type_spec`: a
/// number has no more decimals than that. A field that declares none, and a
/// value that is no number, pass. `role` and `name` are as for [`admit`].
///
/// A number with more decimals is reported under [`REPORTED`]: logged and
/// let through as it is while that is a warning, and refused once it is an
/// error. It is never rounded.
///
/// # Errors
///
/// [`EngineError::PrecisionExceeded`] for a number with more decimals than
/// declared, when [`REPORTED`] refuses.
pub(crate) fn keep_precision(
    law_id: &str,
    role: &str,
    name: &str,
    type_spec: Option<&TypeSpec>,
    value: &Value,
) -> Result<()> {
    match precision_excess(law_id, role, name, type_spec, value) {
        Some(excess) => settle(excess, REPORTED),
        None => Ok(()),
    }
}

/// The error for `value` when it has more decimals than the field declares
/// in `type_spec`, and `None` when it fits, the field declares no
/// `precision`, or the value is no number.
fn precision_excess(
    law_id: &str,
    role: &str,
    name: &str,
    type_spec: Option<&TypeSpec>,
    value: &Value,
) -> Option<EngineError> {
    let precision = type_spec.and_then(|spec| spec.precision)?;
    let number = match value {
        Value::Int(number) => Number::from(*number),
        Value::Decimal(number) => number.clone(),
        _ => return None,
    };
    if fits(&number, precision) {
        return None;
    }
    Some(EngineError::PrecisionExceeded {
        field: format!("{role} '{name}' of {law_id}"),
        precision,
        received: abbreviated(&number, precision),
    })
}

/// What becomes of a value that exceeds its declared precision, under
/// `severity`: an error refuses it, a warning logs it and lets it through.
fn settle(excess: EngineError, severity: Severity) -> Result<()> {
    match severity {
        Severity::Error => Err(excess),
        Severity::Warning => {
            tracing::warn!("precision: {excess}");
            Ok(())
        }
    }
}

/// Whether `number` is written exactly with `precision` decimals. A negative
/// `precision` counts in tens: `-2` takes whole hundreds. The schema admits
/// none below zero, but the engine also loads a rulework that was never held
/// against the schema, and the model keeps the field as a signed integer.
fn fits(number: &Number, precision: i64) -> bool {
    if precision >= 0 {
        return number
            .decimal_places()
            .is_some_and(|places| i64::from(places) <= precision);
    }
    // Beyond what the model rounds to, only zero is a whole multiple.
    i32::try_from(precision)
        .ok()
        .and_then(|decimals| number.round_to(decimals, Rounding::Floor))
        .map_or_else(|| number.is_zero(), |rounded| rounded == *number)
}

/// `number` for the message of a refusal: cut off, not rounded, a few
/// decimals past the declared ones, with `…` when that leaves decimals out.
fn abbreviated(number: &Number, precision: i64) -> String {
    let shown = i32::try_from(precision.max(0))
        .unwrap_or(i32::MAX)
        .saturating_add(SHOWN_PAST_DECLARED);
    let toward_zero = if number.is_negative() {
        Rounding::Ceil
    } else {
        Rounding::Floor
    };
    match number.round_to(shown, toward_zero) {
        Some(cut) if cut != *number => {
            let width = usize::try_from(shown).unwrap_or(0);
            format!("{cut:.width$}…")
        }
        _ => number.to_string(),
    }
}

/// The field a value crosses, for the errors.
struct Field<'a> {
    law_id: &'a str,
    role: &'a str,
    name: &'a str,
}

impl Field<'_> {
    /// `value` if it shows `declared`, a text in the form `YYYY-MM-DD` as a
    /// date where `declared` is a date.
    fn check(&self, declared: ParameterType, value: Value) -> Result<Value> {
        use ParameterType as T;
        if matches!(
            value,
            Value::Null | Value::Unknown(_) | Value::Untranslatable { .. }
        ) {
            return Ok(value);
        }
        // Every declared type is named here, so a new one does not compile
        // until it says what it takes.
        let (declared_name, fits) = match declared {
            T::Boolean => ("boolean", matches!(value, Value::Bool(_))),
            T::Number => ("number", matches!(value, Value::Int(_) | Value::Decimal(_))),
            T::Amount => ("amount", matches!(value, Value::Int(_) | Value::Decimal(_))),
            T::String => ("string", matches!(value, Value::String(_))),
            T::Array => ("array", matches!(value, Value::Array(_))),
            T::Object => ("object", matches!(value, Value::Object(_))),
            T::Decision => ("decision", matches!(value, Value::Object(_))),
            T::Date => return self.date(value),
        };
        if fits {
            Ok(value)
        } else {
            Err(self.mismatch(declared_name, &value))
        }
    }

    /// `value` in a field declared `date`: a date, a string in the form
    /// `YYYY-MM-DD` (conversion 1), or the reference date, whose day is its
    /// `iso` field (conversion 2).
    fn date(&self, value: Value) -> Result<Value> {
        let value = match value {
            Value::Object(ref fields) => match fields.get("iso") {
                Some(day @ (Value::Date(_) | Value::String(_))) => day.clone(),
                _ => return Err(self.mismatch("date", &value)),
            },
            value => value,
        };
        match value {
            // `check` lets an absence, unknown and untranslatable through
            // before it gets here.
            Value::Date(_) => Ok(value),
            Value::String(text) => text
                .parse::<regelrecht_law_model::Date>()
                .map(Value::Date)
                .map_err(|_| {
                    EngineError::InvalidDate(format!(
                        "{} '{}' of {} is declared a date, and '{text}' is not a date in the \
                         form YYYY-MM-DD",
                        self.role, self.name, self.law_id
                    ))
                }),
            other => Err(self.mismatch("date", &other)),
        }
    }

    fn mismatch(&self, declared_name: &str, value: &Value) -> EngineError {
        EngineError::TypeMismatch {
            expected: format!(
                "{declared_name} for {} '{}' of {}",
                self.role, self.name, self.law_id
            ),
            actual: kind_name(value).to_string(),
        }
    }
}

/// The word the format has for what `value` shows.
fn kind_name(value: &Value) -> &'static str {
    crate::signatures::Kind::of(value).map_or_else(|| value.type_name(), |kind| kind.name())
}

/// `value` as it enters a field declared `declared` ([`admit`]), or `None`
/// when it does not fit; for a caller that words its own error, such as a
/// projection's state.
pub(crate) fn admitted(declared: ParameterType, value: Value) -> Option<Value> {
    admit("", "", "", declared, value).ok()
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    fn number(text: &str) -> Value {
        match text.parse::<Number>() {
            Ok(number) => Value::Decimal(number),
            Err(error) => panic!("{text} is no number: {error}"),
        }
    }

    fn precision(decimals: i64) -> TypeSpec {
        TypeSpec {
            precision: Some(decimals),
            ..TypeSpec::default()
        }
    }

    /// Whether `value` fits a field of `decimals` decimals: `Err` with what
    /// the engine reports when it does not, whether or not it refuses yet.
    fn kept(decimals: i64, value: &Value) -> Result<()> {
        let spec = precision(decimals);
        match precision_excess("wet", "output", "toeslag", Some(&spec), value) {
            Some(excess) => Err(excess),
            None => Ok(()),
        }
    }

    #[test]
    fn an_excess_is_refused_under_an_error_and_let_through_under_a_warning() {
        let excess = || kept(0, &number("0.5")).unwrap_err();
        let refused = settle(excess(), Severity::Error).unwrap_err();
        assert!(matches!(refused, EngineError::PrecisionExceeded { .. }));
        assert!(settle(excess(), Severity::Warning).is_ok());
    }

    #[test]
    fn keep_precision_follows_the_switch_of_the_type_check() {
        let spec = precision(0);
        let kept = keep_precision("wet", "output", "toeslag", Some(&spec), &number("0.5"));
        assert_eq!(kept.is_err(), REPORTED == Severity::Error);
        let whole = keep_precision("wet", "output", "toeslag", Some(&spec), &Value::Int(5));
        assert!(whole.is_ok());
    }

    #[test]
    fn a_number_with_no_more_decimals_than_declared_passes() {
        assert!(kept(0, &Value::Int(83)).is_ok());
        assert!(kept(0, &number("83.0")).is_ok());
        assert!(kept(2, &number("83.33")).is_ok());
        assert!(kept(2, &number("83.3")).is_ok());
        assert!(kept(4, &number("0.3693")).is_ok());
    }

    #[test]
    fn a_number_with_more_decimals_than_declared_is_refused_and_not_rounded() {
        let error = kept(0, &number("250/3")).unwrap_err();
        assert!(
            matches!(&error, EngineError::PrecisionExceeded { precision: 0, .. }),
            "{error:?}"
        );
        assert_eq!(
            error.to_string(),
            "output 'toeslag' of wet declares precision 0 and received 83.33…"
        );
        assert!(kept(2, &number("83.335")).is_err());
        assert!(kept(0, &number("0.5")).is_err());
    }

    #[test]
    fn a_refused_number_is_shown_cut_off_or_whole() {
        let message =
            |decimals, value: &str| kept(decimals, &number(value)).unwrap_err().to_string();
        assert!(message(0, "12.5").ends_with("received 12.5"));
        assert!(message(0, "-2/3").ends_with("received -0.66…"));
        assert!(message(2, "1/3").ends_with("received 0.3333…"));
        assert!(message(1, "0.125").ends_with("received 0.125"));
    }

    #[test]
    fn a_negative_precision_counts_in_tens() {
        assert!(kept(-2, &Value::Int(209_700)).is_ok());
        assert!(kept(-2, &Value::Int(209_650)).is_err());
        assert!(kept(-2, &Value::Int(0)).is_ok());
        assert!(kept(-1000, &Value::Int(0)).is_ok());
        assert!(kept(-1000, &Value::Int(10)).is_err());
    }

    #[test]
    fn a_field_without_precision_and_a_value_that_is_no_number_pass() {
        let third = number("1/3");
        assert!(precision_excess("wet", "input", "x", None, &third).is_none());
        let unit_only = TypeSpec {
            unit: Some("days".to_string()),
            ..TypeSpec::default()
        };
        assert!(precision_excess("wet", "input", "x", Some(&unit_only), &third).is_none());
        for value in [Value::Null, Value::Bool(true), Value::String("1.5".into())] {
            assert!(kept(0, &value).is_ok(), "{value:?}");
        }
    }
}
