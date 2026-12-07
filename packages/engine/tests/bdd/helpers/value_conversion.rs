//! Value conversion helpers for Gherkin data tables
//!
//! Converts string values from feature files to engine Value types.

use regelrecht_engine::Number;
use regelrecht_engine::Value;

/// Convert a Gherkin table cell value to an engine Value.
///
/// Supports:
/// - `true` / `false` -> Bool
/// - `null` -> Null
/// - A value in double quotes (`"56102"`) -> String, without the quotes
/// - A JSON array or object literal (`[...]` / `{...}`) -> Array / Object
/// - Digits behind a leading zero (`014`) -> String, see [`is_zero_led_code`]
/// - Integer literals -> Int
/// - Decimal literals -> Decimal
/// - Everything else -> String
///
/// The JSON form exists because a Gherkin cell is otherwise a scalar: a
/// register input of type `array` or `object` (a list of children, an address)
/// has no other way into a data-source table. A cell that starts like JSON but
/// does not parse stays a string, so a stray bracket cannot turn into a
/// silent Null.
///
/// The quoted form is how a table cell says "this is text": an identifier
/// that looks like a number (a BSN, an SBI code with a leading zero) is read
/// as a number otherwise, and RFC-055 no longer lets a number pass for a
/// string.
pub fn convert_gherkin_value(val: &str) -> Value {
    let trimmed = val.trim();

    // Text, written in double quotes: read as it stands, whatever it looks like.
    if trimmed.len() >= 2
        && let Some(text) = trimmed
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
    {
        return Value::String(text.to_string());
    }

    // Boolean
    if trimmed == "true" {
        return Value::Bool(true);
    }
    if trimmed == "false" {
        return Value::Bool(false);
    }

    // Null
    if trimmed == "null" || trimmed.is_empty() {
        return Value::Null;
    }

    // JSON array / object
    if (trimmed.starts_with('[') || trimmed.starts_with('{'))
        && let Ok(json) = serde_json::from_str::<serde_json::Value>(trimmed)
    {
        return Value::from(json);
    }

    if is_zero_led_code(trimmed) {
        return Value::String(trimmed.to_string());
    }

    // Try integer first
    if let Ok(i) = trimmed.parse::<i64>() {
        return Value::Int(i);
    }

    // Try decimal
    // Plain decimal notation only: `Number` also reads `1/3` and `1e3`, which
    // in a feature file are text.
    let plain = trimmed
        .bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'+'));
    if let Some(d) = plain.then(|| trimmed.parse::<Number>().ok()).flatten() {
        return Value::Decimal(d);
    }

    // Default to string
    Value::String(trimmed.to_string())
}

/// Whether a value is written as a code that happens to consist of digits: an
/// SBI code (`014`), a postcode area, a BSN that starts with `0`.
///
/// Nobody writes a number with a zero in front of another digit, and reading
/// one as a number drops the zero, so `014` would reach the law as 14 and miss
/// an `IN ['011', ..., '016']` without any error. `0` and `0.5` are numbers.
///
/// A workaround for this one case. A code without a leading zero (`6201`)
/// still becomes a number; what a scenario value is follows from the type the
/// law declares, which is RFC-055. Mirrors `isZeroLedCode` in the JS runner.
/// The open pull requests that change the same rule are listed at
/// `value_typing` in bdd/grammar.yaml.
fn is_zero_led_code(val: &str) -> bool {
    let mut digits = val.strip_prefix('-').unwrap_or(val).chars();
    digits.next() == Some('0') && digits.next().is_some_and(|c| c.is_ascii_digit())
}

/// The tolerance two numbers may differ by and still compare equal: 1e-9.
fn tolerance() -> Number {
    Number::one()
        .checked_div(&Number::from(1_000_000_000_i64))
        .unwrap_or_else(Number::zero)
}

/// Compare two Values with a small numeric tolerance.
///
/// For numeric values (Int/Decimal), uses an exact-decimal tolerance of 1e-9 to
/// absorb any literal-parsing noise; other types use exact equality. The
/// comparison stays in `Decimal` (no f64 round-trip) so it doesn't reintroduce
/// the float imprecision the engine deliberately avoids.
pub fn values_equal_with_tolerance(a: &Value, b: &Value) -> bool {
    match (a.as_decimal(), b.as_decimal()) {
        (Some(da), Some(db)) => (&da - &db).abs() < tolerance(),
        // A feature file writes a date as text; the engine answers with a
        // date. The same day is the same value.
        _ => match (a, b) {
            (Value::Date(date), Value::String(text)) | (Value::String(text), Value::Date(date)) => {
                date.as_str() == text
            }
            _ => a == b,
        },
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod tests {
    use super::{convert_gherkin_value, values_equal_with_tolerance};
    use regelrecht_engine::Value;
    // The cucumber runner (`harness = false`) compiles this module without
    // its `#[test]` functions, so there the helper has no caller.
    #[allow(dead_code)]
    fn dec(text: &str) -> regelrecht_engine::Number {
        text.parse().expect("test literal should be a number")
    }

    #[test]
    fn a_value_in_double_quotes_is_text_whatever_it_looks_like() {
        for (cell, text) in [
            ("\"56102\"", "56102"),
            ("\"0111\"", "0111"),
            ("\"true\"", "true"),
            ("\"null\"", "null"),
            ("\"\"", ""),
            ("  \"2.5\"  ", "2.5"),
            ("\"[1]\"", "[1]"),
        ] {
            assert_eq!(
                convert_gherkin_value(cell),
                Value::String(text.to_string()),
                "{cell}"
            );
        }
        // One quote is no pair: the cell stays as written.
        assert_eq!(convert_gherkin_value("\""), Value::String("\"".to_string()));
    }

    #[test]
    fn test_convert_bool() {
        assert_eq!(convert_gherkin_value("true"), Value::Bool(true));
        assert_eq!(convert_gherkin_value("false"), Value::Bool(false));
        assert_eq!(convert_gherkin_value(" true "), Value::Bool(true));
    }

    #[test]
    fn test_convert_null() {
        assert_eq!(convert_gherkin_value("null"), Value::Null);
        assert_eq!(convert_gherkin_value(""), Value::Null);
    }

    #[test]
    fn test_convert_int() {
        assert_eq!(convert_gherkin_value("42"), Value::Int(42));
        assert_eq!(convert_gherkin_value("-10"), Value::Int(-10));
        assert_eq!(convert_gherkin_value("0"), Value::Int(0));
    }

    #[test]
    fn test_convert_float() {
        assert_eq!(convert_gherkin_value("3.14"), Value::Decimal(dec("3.14")));
        assert_eq!(convert_gherkin_value("-1.5"), Value::Decimal(dec("-1.5")));
        assert_eq!(convert_gherkin_value("0.5"), Value::Decimal(dec("0.5")));
    }

    #[test]
    fn test_convert_zero_led_code_stays_text() {
        for code in ["014", "0123456789", "007.5", "-014"] {
            assert_eq!(convert_gherkin_value(code), Value::String(code.to_string()));
        }
        // A zero and a fraction below one are numbers.
        assert_eq!(convert_gherkin_value("0"), Value::Int(0));
        assert_eq!(convert_gherkin_value("-0.5"), Value::Decimal(dec("-0.5")));
        assert_eq!(convert_gherkin_value("100"), Value::Int(100));
    }

    #[test]
    fn test_convert_json_array_and_object() {
        assert_eq!(
            convert_gherkin_value("[5, 7]"),
            Value::Array(vec![Value::Int(5), Value::Int(7)])
        );
        assert_eq!(convert_gherkin_value("[]"), Value::Array(vec![]));
        let obj = convert_gherkin_value(r#"{"postcode": "1234AB", "huisnummer": "10"}"#);
        match obj {
            Value::Object(map) => {
                assert_eq!(
                    map.get("postcode"),
                    Some(&Value::String("1234AB".to_string()))
                );
                assert_eq!(
                    map.get("huisnummer"),
                    Some(&Value::String("10".to_string()))
                );
            }
            other => panic!("expected Object, got {other:?}"),
        }
        // A cell that merely starts with a bracket but is not JSON stays a string.
        assert_eq!(
            convert_gherkin_value("[not json"),
            Value::String("[not json".to_string())
        );
    }

    #[test]
    fn test_convert_string() {
        assert_eq!(
            convert_gherkin_value("GM0384"),
            Value::String("GM0384".to_string())
        );
        assert_eq!(
            convert_gherkin_value("hello world"),
            Value::String("hello world".to_string())
        );
    }

    #[test]
    fn test_values_equal_with_tolerance() {
        // Exact int match
        assert!(values_equal_with_tolerance(
            &Value::Int(100),
            &Value::Int(100)
        ));

        // Decimal tolerance
        assert!(values_equal_with_tolerance(
            &Value::Decimal(dec("1.0")),
            &Value::Decimal(dec("1.0000000001"))
        ));

        // Int vs Decimal
        assert!(values_equal_with_tolerance(
            &Value::Int(100),
            &Value::Decimal(dec("100.0"))
        ));

        // Different values
        assert!(!values_equal_with_tolerance(
            &Value::Int(100),
            &Value::Int(101)
        ));
    }
}
