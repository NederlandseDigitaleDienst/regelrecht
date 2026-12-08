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

use crate::error::{EngineError, Result};
use crate::types::{ParameterType, Value};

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
