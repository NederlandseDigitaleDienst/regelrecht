//! A step of a projection reads the variant of its record as
//! `$record.variant` (schema v0.10.0, RFC-062): the variant the article the
//! record rests on gives it, a name or the name an output gives, as a hook
//! narrows on it with `applies_to.variant`.
//!
//! A fictional law grants or refuses a pass, the variant following from the
//! output `verleend`, and records the hand-out of a pass as a fact. The
//! reduction plays one aggregate per decision and keeps its variant; a read
//! model counts the granted passes that were not handed out. A hook on an act
//! that refers to such a record reads the same variant. Every name here is
//! made up.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;

use chrono::NaiveDate;
use regelrecht_engine::{ChronicleRecord, LawExecutionService, Value};

fn schema(version: &str) -> String {
    format!(
        "https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-{version}/schema/{version}/schema.json"
    )
}

/// Article 1 declares the decision and grants or refuses a pass, the
/// variant following from `verleend`; article 2 declares the hand-out of a
/// pass as a fact.
fn law() -> String {
    format!(
        r#"
$schema: {}
$id: wet_pas_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Het college verleent of weigert de pas.
    machine_readable:
      act_kinds:
        - kind: BESLUIT
          variants: [TOEKENNING, AFWIJZING]
      execution:
        acts:
          - kind: BESLUIT
            legal_character: BESCHIKKING
            variant: $soort
            outputs: [verleend, soort]
        parameters:
          - {{name: bsn, type: string}}
          - {{name: verleend, type: boolean}}
        output:
          - {{name: verleend, type: boolean}}
          - {{name: soort, type: string}}
        actions:
          - {{output: verleend, value: $verleend}}
          - output: soort
            value:
              operation: IF
              cases:
                - {{when: $verleend, then: TOEKENNING}}
              default: AFWIJZING
  - number: '2'
    text: Het college reikt de verleende pas uit.
    machine_readable:
      act_kinds:
        - kind: UITREIKING
          fields:
            - {{name: dag_van_uitreiking, type: date, act_date: true}}
"#,
        schema("v0.10.0")
    )
}

/// One aggregate per decision that keeps its variant and the hand-out, and
/// a read model that counts the granted passes not handed out yet.
fn reduction(version: &str) -> String {
    // From v0.10.0 a record is the address of an act (RFC-062).
    let (decision, hand_out) = if version == "v0.10.0" {
        (
            "{kind: wet_pas_fictief#BESLUIT, article: wet_pas_fictief#1}",
            "{kind: wet_pas_fictief#UITREIKING, article: wet_pas_fictief#2}",
        )
    } else {
        ("wet_pas_fictief#1#BESLUIT", "wet_pas_fictief#2")
    };
    format!(
        r#"
$schema: {}
$id: reductie_pas_fictief
regulatory_layer: REDUCTIE
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: besluit
    text: t
    machine_readable:
      projection:
        per: {decision}
        state:
          - {{name: variant, type: string}}
          - {{name: uitgereikt, type: string}}
        steps:
          - record: {decision}
            actions:
              - {{output: variant, value: $record.variant}}
          - record: {hand_out}
            actions:
              - {{output: uitgereikt, value: $record.id}}
  - number: uit_te_reiken
    text: t
    machine_readable:
      execution:
        input:
          - name: besluiten
            type: array
            source: {{projections: reductie_pas_fictief#besluit}}
        output:
          - {{name: uit_te_reiken, type: number}}
        actions:
          - output: uit_te_reiken
            value:
              operation: FOREACH
              collection: $besluiten
              as: b
              filter:
                operation: AND
                conditions:
                  - {{operation: EQUALS, subject: $b.variant, value: wet_pas_fictief#TOEKENNING}}
                  - {{operation: EQUALS, subject: $b.uitgereikt, value: null}}
              body: 1
              combine: ADD
"#,
        schema(version)
    )
}

fn day() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 3, 1).unwrap()
}

/// A decision on pass `id`, granted or refused, with the variant its
/// output `soort` holds.
fn decision(id: &str, verleend: bool) -> ChronicleRecord {
    ChronicleRecord {
        id: id.to_string(),
        kind: "BESLUIT".to_string(),
        basis: "wet_pas_fictief#1".to_string(),
        fact: None,
        recorded_on: day(),
        refers_to: None,
        fields: BTreeMap::from([("bsn".to_string(), Value::String("999990019".into()))]),
        outputs: BTreeMap::from([
            ("verleend".to_string(), Value::Bool(verleend)),
            (
                "soort".to_string(),
                Value::String(if verleend { "TOEKENNING" } else { "AFWIJZING" }.into()),
            ),
        ]),
    }
}

/// The hand-out of the pass decision `of` granted.
fn handed_out(id: &str, of: &str) -> ChronicleRecord {
    ChronicleRecord {
        id: id.to_string(),
        kind: "UITREIKING".to_string(),
        basis: "wet_pas_fictief#2".to_string(),
        fact: Some("UITREIKING".to_string()),
        recorded_on: day(),
        refers_to: Some(of.to_string()),
        fields: BTreeMap::from([(
            "dag_van_uitreiking".to_string(),
            Value::Date("2026-03-01".parse().unwrap()),
        )]),
        outputs: BTreeMap::new(),
    }
}

fn service() -> LawExecutionService {
    let mut service = LawExecutionService::new();
    service.load_law(&law()).unwrap();
    service.load_law(&reduction("v0.10.0")).unwrap();
    service
}

fn variant_of(service: &LawExecutionService, records: &[ChronicleRecord], root: &str) -> Value {
    service
        .aggregates(
            "reductie_pas_fictief#besluit",
            records,
            &BTreeMap::new(),
            "2026-03-01",
        )
        .unwrap()
        .into_iter()
        .find(|a| a.root == root)
        .unwrap()
        .state["variant"]
        .clone()
}

fn to_hand_out(service: &LawExecutionService, records: &[ChronicleRecord]) -> Value {
    service
        .evaluate_projection(
            "reductie_pas_fictief",
            &["uit_te_reiken"],
            records,
            BTreeMap::new(),
            "2026-03-01",
            false,
        )
        .unwrap()
        .result
        .outputs["uit_te_reiken"]
        .clone()
}

#[test]
fn a_step_reads_the_variant_its_article_gives_the_record() {
    let service = service();
    let records = [decision("a", true), decision("b", false)];
    assert_eq!(
        variant_of(&service, &records, "a"),
        Value::String("wet_pas_fictief#TOEKENNING".into())
    );
    assert_eq!(
        variant_of(&service, &records, "b"),
        Value::String("wet_pas_fictief#AFWIJZING".into())
    );
}

/// The variant a hook reads of the record an act refers to: the full name,
/// null for a record that has none, unknown (`None`) when the record lacks
/// the output that gives it or holds it as unknown, and an error when no
/// article in force gives the record.
#[test]
fn a_referred_record_gives_its_variant_null_or_unknown() {
    let service = service();
    let granted = decision("a", true);
    assert_eq!(
        service.referred_variant(&granted).unwrap(),
        Some(Value::String("wet_pas_fictief#TOEKENNING".into()))
    );
    assert_eq!(
        service.referred_variant(&handed_out("h", "a")).unwrap(),
        Some(Value::Null)
    );

    let mut without = granted.clone();
    without.outputs.remove("soort");
    assert_eq!(service.referred_variant(&without).unwrap(), None);

    let mut unknown = granted.clone();
    let missing: Value = serde_json::from_value(serde_json::json!({
        "__unknown": true,
        "missing": [{"law": "wet_pas_fictief", "name": "soort", "kind": "no_data"}],
    }))
    .unwrap();
    assert!(missing.is_unknown());
    unknown.outputs.insert("soort".to_string(), missing);
    assert_eq!(service.referred_variant(&unknown).unwrap(), None);

    let mut elsewhere = granted;
    elsewhere.basis = "wet_niet_geladen_fictief#1".to_string();
    assert!(service.referred_variant(&elsewhere).is_err());
}

#[test]
fn a_read_model_narrows_on_the_variant() {
    let service = service();
    let granted_and_refused = [decision("a", true), decision("b", false)];
    assert_eq!(to_hand_out(&service, &granted_and_refused), Value::Int(1));
    let handed = [
        decision("a", true),
        decision("b", false),
        handed_out("c", "a"),
    ];
    assert_eq!(to_hand_out(&service, &handed), Value::Int(0));
}

/// The hand-out is an act of a kind without a variant (RFC-062).
#[test]
fn a_fact_has_no_variant() {
    let reads_fact_variant = reduction("v0.10.0").replace(
        "              - {output: uitgereikt, value: $record.id}",
        "              - {output: uitgereikt, value: $record.variant}",
    );
    let mut service = LawExecutionService::new();
    service.load_law(&law()).unwrap();
    service.load_law(&reads_fact_variant).unwrap();
    let records = [decision("a", true), handed_out("c", "a")];
    let state = service
        .aggregates(
            "reductie_pas_fictief#besluit",
            &records,
            &BTreeMap::new(),
            "2026-03-01",
        )
        .unwrap()
        .into_iter()
        .find(|a| a.root == "a")
        .unwrap()
        .state;
    assert_eq!(state["uitgereikt"], Value::Null);
}

#[test]
fn a_reduction_before_v0_10_0_cannot_read_the_variant() {
    let mut service = LawExecutionService::new();
    service.load_law(&law()).unwrap();
    let error = service
        .load_law(&reduction("v0.9.0"))
        .unwrap_err()
        .to_string();
    assert!(error.contains("variant"), "{error}");
}

#[test]
fn a_fixed_variant_on_the_item_is_read_as_is() {
    let fixed = law().replace(
        "            variant: $soort\n",
        "            variant: TOEKENNING\n",
    );
    assert_ne!(fixed, law(), "the fixture must change");
    let mut service = LawExecutionService::new();
    service.load_law(&fixed).unwrap();
    service.load_law(&reduction("v0.10.0")).unwrap();
    // `soort` says AFWIJZING, but the item names its variant itself.
    let records = [decision("a", false)];
    assert_eq!(
        variant_of(&service, &records, "a"),
        Value::String("wet_pas_fictief#TOEKENNING".into())
    );
}

#[test]
fn the_variant_hides_a_field_or_output_of_that_name() {
    let service = service();
    let mut refused = decision("a", false);
    refused
        .fields
        .insert("variant".to_string(), Value::String("TOEKENNING".into()));
    refused
        .outputs
        .insert("variant".to_string(), Value::String("TOEKENNING".into()));
    assert_eq!(
        variant_of(&service, &[refused], "a"),
        Value::String("wet_pas_fictief#AFWIJZING".into())
    );
}
