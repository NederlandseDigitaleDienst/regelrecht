//! The signature table as data for the docs (RFC-055, "One table").
//!
//! The reference page `/reference/operation-signatures` renders
//! `docs/src/data/operation-signatures.json`. That file is written here, from
//! the table the engine and the type checker read, and this test fails when
//! the two differ. So the page cannot describe a signature or a kind rule the
//! engine does not have.
//!
//! The file is never edited by hand. After a change to the table, write it
//! anew with `just signature-reference`, which runs this test with
//! `UPDATE_EXPECTED=1`.
//!
//! The kind tables are not copied out of the module: every cell is what
//! [`measured`] answers for the two measures, the function rule U1 calls.

#![allow(clippy::panic)]

use std::fs;
use std::path::PathBuf;

use regelrecht_engine::article::CombineOp;
use regelrecht_engine::signatures::{
    Gives, Measure, Measures, Operands, Positional, Quantity, Signature, Unit, combine_measures,
    combine_signatures, count_fits, measured, measures, named_unit, signatures,
};
use regelrecht_engine::types::Operation;
use serde_json::{Value, json};

const SNAPSHOT: &str = "../../docs/src/data/operation-signatures.json";

const COMBINES: [CombineOp; 7] = [
    CombineOp::Add,
    CombineOp::And,
    CombineOp::Or,
    CombineOp::Min,
    CombineOp::Max,
    CombineOp::Only,
    CombineOp::Distinct,
];

/// The rules that are a table of two measures, under the name the page
/// knows them by.
const TABLES: [(&str, Measures); 4] = [
    ("alike", Measures::Alike),
    ("compared", Measures::Compared),
    ("product", Measures::Product),
    ("quotient", Measures::Quotient),
];

/// The operands of one row: a `form` the page has a sentence for, and the
/// kinds that form names.
fn operands(operands: Operands) -> Value {
    let (form, kinds) = match operands {
        Operands::Positional(Positional::Each(kind)) => ("each", vec![kind]),
        Operands::Positional(Positional::Any(kind)) => ("any", vec![kind]),
        Operands::Positional(Positional::One(kind)) => ("one", vec![kind]),
        Operands::Positional(Positional::Two(first, second)) => ("two", vec![first, second]),
        Operands::Positional(Positional::Three(kind)) => ("three", vec![kind]),
        Operands::Positional(Positional::Alike) => ("alike", Vec::new()),
        Operands::MemberOf => ("member_of", Vec::new()),
        Operands::Subject => ("subject", Vec::new()),
        Operands::Cases => ("cases", Vec::new()),
        Operands::Values => ("values", Vec::new()),
        Operands::Elements => ("elements", Vec::new()),
        Operands::Collection => ("collection", Vec::new()),
        Operands::DateAndCounts => ("date_and_counts", Vec::new()),
        Operands::DateAndPart => ("date_and_part", Vec::new()),
        Operands::DatesAndUnit => ("dates_and_unit", Vec::new()),
    };
    let kinds: Vec<&str> = kinds.into_iter().map(|kind| kind.name()).collect();
    json!({ "form": form, "kinds": kinds })
}

fn rows(rows: &[Signature]) -> Vec<Value> {
    rows.iter()
        .map(|row| {
            let gives = match row.gives {
                Gives::Kind(kind) => kind.name(),
                Gives::Operand => "operand",
            };
            json!({ "operands": operands(row.operands), "gives": gives })
        })
        .collect()
}

/// The rule an operation has for the measures of its numbers, or `null` for
/// one that takes and gives no numbers.
fn rule(rule: Option<Measures>) -> Value {
    let Some(rule) = rule else {
        return Value::Null;
    };
    let name = match rule {
        Measures::Alike => "alike",
        Measures::Compared => "compared",
        Measures::Product => "product",
        Measures::Quotient => "quotient",
        Measures::Kept => "kept",
        Measures::PercentageOf => "percentage_of",
        Measures::Gives(measure) => return json!({ "rule": "gives", "measure": measure.name() }),
        Measures::NamedUnit => "named_unit",
        Measures::PlainParts => "plain_parts",
        Measures::Counts => "counts",
    };
    json!({ "rule": name })
}

/// What `rule` gives for two operands: the name of the measure, or `null`
/// where the rule refuses the pair.
fn cell(rule: Measures, left: Quantity, right: Quantity) -> Value {
    match measured(rule, "OP", &[left, right]) {
        Ok(Some(measure)) => json!(measure.name()),
        Ok(None) => panic!("two known measures give a known one under {rule:?}"),
        Err(_) => Value::Null,
    }
}

/// One kind table: a row per measure of the first operand, a cell per
/// measure of the second, in the order of `measures`. The rules that read the
/// literal `0` in every measure have a row for it as well.
fn table(name: &str, rule: Measures) -> Value {
    let known = |measure: Measure| Quantity::of(Some(measure));
    let results: Vec<Value> = Measure::ALL
        .into_iter()
        .map(|left| {
            let cells: Vec<Value> = Measure::ALL
                .into_iter()
                .map(|right| cell(rule, known(left), known(right)))
                .collect();
            json!({ "first": left.name(), "results": cells })
        })
        .collect();
    let zero: Value = if matches!(rule, Measures::Alike | Measures::Compared) {
        Measure::ALL
            .into_iter()
            .map(|other| cell(rule, Quantity::zero(), known(other)))
            .collect()
    } else {
        Value::Null
    };
    json!({ "rule": name, "rows": results, "zero": zero })
}

fn units() -> impl Iterator<Item = Unit> {
    Measure::ALL
        .into_iter()
        .filter_map(|measure| match measure {
            Measure::Unit(unit) => Some(unit),
            Measure::Amount | Measure::Plain => None,
        })
}

/// The whole table as the docs read it.
fn reference() -> Value {
    let operation = |operation: &Operation, compat: bool| {
        json!({
            "name": operation.name(),
            "compat": compat,
            "signatures": rows(signatures(*operation)),
            "measures": rule(measures(*operation)),
        })
    };
    let operations: Vec<Value> = Operation::SCHEMA_OPERATIONS
        .iter()
        .map(|schema| operation(schema, false))
        .chain(
            Operation::COMPAT_ALIASES
                .iter()
                .map(|alias| operation(alias, true)),
        )
        .collect();
    let combines: Vec<Value> = COMBINES
        .into_iter()
        .map(|combine| {
            json!({
                "name": combine.as_str(),
                "signatures": rows(combine_signatures(combine)),
                "measures": rule(combine_measures(combine)),
            })
        })
        .collect();
    let measure_names: Vec<&str> = Measure::ALL.into_iter().map(Measure::name).collect();
    let durations: Vec<&str> = units()
        .filter(|unit| unit.is_duration())
        .map(Unit::name)
        .collect();
    let date_diff_units: Vec<&str> = units()
        .filter(|unit| named_unit(unit.name()).is_some())
        .map(Unit::name)
        .collect();
    // The measures a count of `DATE_ADD` takes, per count it names.
    let date_add_counts: Vec<Value> = units()
        .filter(|unit| unit.is_duration())
        .map(|part| {
            let takes: Vec<&str> = Measure::ALL
                .into_iter()
                .filter(|measure| count_fits(part, *measure))
                .map(Measure::name)
                .collect();
            json!({ "count": part.name(), "takes": takes })
        })
        .collect();
    let tables: Vec<Value> = TABLES
        .into_iter()
        .map(|(name, rule)| table(name, rule))
        .collect();
    json!({
        "generated": "Written by `just signature-reference` from the signature table of the engine \
                      (packages/engine/src/signatures.rs). Never edit this file by hand.",
        "operations": operations,
        "combines": combines,
        "measures": measure_names,
        "durations": durations,
        "date_diff_units": date_diff_units,
        "date_add_counts": date_add_counts,
        "tables": tables,
    })
}

#[test]
fn the_reference_lists_every_operation_and_every_combine() {
    let reference = reference();
    let count = |key: &str| reference[key].as_array().map(Vec::len);
    assert_eq!(count("operations"), Some(Operation::ALL_VARIANTS.len()));
    // A `combine` missing from `COMBINES` fails to compile here.
    for combine in COMBINES {
        match combine {
            CombineOp::Add
            | CombineOp::And
            | CombineOp::Or
            | CombineOp::Min
            | CombineOp::Max
            | CombineOp::Only
            | CombineOp::Distinct => {}
        }
    }
    let mut names: Vec<&str> = COMBINES.into_iter().map(CombineOp::as_str).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), COMBINES.len());
}

#[test]
fn the_docs_snapshot_is_the_signature_table() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(SNAPSHOT);
    let mut rendered = serde_json::to_string_pretty(&reference())
        .unwrap_or_else(|e| panic!("the reference is plain JSON: {e}"));
    rendered.push('\n');
    if std::env::var_os("UPDATE_EXPECTED").is_some() {
        fs::write(&path, &rendered).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
        return;
    }
    let committed = fs::read_to_string(&path).unwrap_or_default();
    assert!(
        committed == rendered,
        "{} is not what the signature table gives. Do not edit it by hand: run `just \
         signature-reference` and commit the result.",
        path.display()
    );
}
