//! A fact is an act of a declared kind (schema v0.10.0, RFC-062): the cell
//! records it as an act of that kind, fills the field of the kind that holds
//! the date of the act with the day it records the act, and stores what the
//! hooks on that kind give. A kind the article declares without an item is
//! recorded by its kind alone. A fact below v0.10.0 stays an executogram.

// Test helpers outside a `#[test]` fn may unwrap and panic too; that is how
// a failing fixture reports itself.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use regelrecht_cel::{Cell, EXECUTOGRAM, shape};
use regelrecht_engine::LawExecutionService;
use serde_json::{Map, Value, json};

mod common;
use common::{cell_tempdir, day};

const ACTOR: &str = "gemeente_fictief";

/// A fictional pass, handed out by the municipality. Article 1 declares the
/// kind UITREIKING with its date field, article 2 has the hand-out as an act
/// of that kind and declares the order as a kind of its own, recorded by its
/// kind alone, and article 3 hooks on UITREIKING to say how long the pass
/// holds.
const LAW: &str = r#"
$schema: https://regelrecht.rijks.app/schema/v0.10.0/schema.json
$id: wet_pas_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: De pas wordt uitgereikt.
    machine_readable:
      act_kinds:
        - kind: UITREIKING
          fields:
            - {name: dag_van_uitreiking, type: date, act_date: true}
  - number: '2'
    text: Het college reikt de pas uit.
    machine_readable:
      act_kinds:
        - kind: BESTELLING
          fields:
            - {name: pasnummer, type: string}
      execution:
        acts:
          - kind: UITREIKING
            parameters: [pasnummer]
        parameters:
          - {name: pasnummer, type: string}
  - number: '3'
    text: De pas is geldig tot een jaar na de uitreiking.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {kind: UITREIKING}
      execution:
        parameters:
          - {name: dag_van_uitreiking, type: date}
        output:
          - {name: geldig_tot, type: date}
        actions:
          - output: geldig_tot
            value:
              operation: DATE_ADD
              date: $dag_van_uitreiking
              years: 1
"#;

const HANDED_OUT: &str = "wet_pas_fictief#2#UITREIKING";
const ORDERED: &str = "wet_pas_fictief#2#BESTELLING";

fn service(law: &str) -> LawExecutionService {
    let mut service = LawExecutionService::new();
    service.load_law(law).unwrap();
    service
}

fn pass() -> Map<String, Value> {
    json!({ "pasnummer": "P-1" }).as_object().unwrap().clone()
}

#[test]
fn a_required_fact_with_a_kind_fills_its_act_date_field() {
    let service = service(LAW);
    let dir = cell_tempdir();
    let mut cell = Cell::in_memory(ACTOR, dir.path()).unwrap();
    // The form does not ask the date of the act: the cell fills it.
    let asked: Vec<String> = shape::fact_fields(&service, HANDED_OUT, day("2026-03-02"), None)
        .unwrap()
        .into_iter()
        .map(|f| f.name)
        .collect();
    assert_eq!(asked, ["pasnummer"]);
    let gram = cell
        .record_executogram(&service, HANDED_OUT, &pass(), day("2026-03-02"))
        .unwrap();
    assert_eq!(gram.kind, "UITREIKING");
    assert_eq!(gram.fact.as_deref(), Some("UITREIKING"));
    assert_eq!(gram.fields["dag_van_uitreiking"], json!("2026-03-02"));
}

#[test]
fn a_hook_fires_on_a_required_fact_with_a_kind() {
    let service = service(LAW);
    let dir = cell_tempdir();
    let mut cell = Cell::in_memory(ACTOR, dir.path()).unwrap();
    let gram = cell
        .record_executogram(&service, HANDED_OUT, &pass(), day("2026-03-02"))
        .unwrap();
    assert_eq!(gram.outputs["geldig_tot"], json!("2027-03-02"));
}

/// The date of the act is the day of recording by default; whoever
/// records the act may give an earlier day, and the record says so (P14).
#[test]
fn a_required_fact_with_a_kind_takes_an_earlier_act_date_from_the_recorder() {
    let service = service(LAW);
    let dir = cell_tempdir();
    let mut cell = Cell::in_memory(ACTOR, dir.path()).unwrap();
    let mut supplied = pass();
    supplied.insert("dag_van_uitreiking".into(), json!("2026-02-27"));
    let gram = cell
        .record_executogram(&service, HANDED_OUT, &supplied, day("2026-03-02"))
        .unwrap();
    assert_eq!(gram.fields["dag_van_uitreiking"], json!("2026-02-27"));
    assert_eq!(gram.supplied_dates, ["dag_van_uitreiking"]);
    assert_eq!(gram.outputs["geldig_tot"], json!("2027-02-27"));
}

/// An act is never dated after the day it is recorded.
#[test]
fn a_required_fact_with_a_kind_refuses_a_later_act_date() {
    let service = service(LAW);
    let dir = cell_tempdir();
    let mut cell = Cell::in_memory(ACTOR, dir.path()).unwrap();
    let mut supplied = pass();
    supplied.insert("dag_van_uitreiking".into(), json!("2026-03-03"));
    let e = cell
        .record_executogram(&service, HANDED_OUT, &supplied, day("2026-03-02"))
        .unwrap_err();
    assert!(e.to_string().contains("after 2026-03-02"), "{e}");
}

/// A kind the article declares without an item, such as a hearing or a
/// notice, is recorded by its kind alone, with the fields of the kind and
/// the article as its basis (#2303).
#[test]
fn a_kind_is_recorded_by_its_kind_alone() {
    let service = service(LAW);
    let dir = cell_tempdir();
    let mut cell = Cell::in_memory(ACTOR, dir.path()).unwrap();
    let asked: Vec<String> = shape::fact_fields(&service, ORDERED, day("2026-03-02"), None)
        .unwrap()
        .into_iter()
        .map(|f| f.name)
        .collect();
    assert_eq!(asked, ["pasnummer"]);
    let gram = cell
        .record_executogram(&service, ORDERED, &pass(), day("2026-03-02"))
        .unwrap();
    assert_eq!(gram.kind, "BESTELLING");
    assert_eq!(gram.basis, "wet_pas_fictief#2");
    assert_eq!(gram.fields["pasnummer"], json!("P-1"));
    assert!(gram.outputs.is_empty());
}

/// A field of the kind is never null: a record without it is refused.
#[test]
fn a_kind_field_is_required() {
    let service = service(LAW);
    let dir = cell_tempdir();
    let mut cell = Cell::in_memory(ACTOR, dir.path()).unwrap();
    let e = cell
        .record_executogram(&service, ORDERED, &Map::new(), day("2026-03-02"))
        .unwrap_err();
    assert!(e.to_string().contains("pasnummer"), "{e}");
}

#[test]
fn a_fact_with_a_kind_below_v0_10_0_stays_an_executogram() {
    // Below v0.10.0 a requirement names no kind of act; a `kind` the
    // regelwerk carries anyway does not make the fact an act.
    let older = LAW.replacen("schema/v0.10.0/", "schema/v0.9.0/", 1).replacen(
        "      act_kinds:\n        - kind: BESTELLING\n          fields:\n            - {name: pasnummer, type: string}\n      execution:\n        acts:\n          - kind: UITREIKING\n            parameters: [pasnummer]\n",
        "      requires:\n        - {fact: pas_uitgereikt, kind: UITREIKING, parameters: [pasnummer]}\n      execution:\n",
        1,
    );
    assert_ne!(older, LAW, "the fixture must change");
    let service = service(&older);
    let dir = cell_tempdir();
    let mut cell = Cell::in_memory(ACTOR, dir.path()).unwrap();
    let gram = cell
        .record_executogram(
            &service,
            "wet_pas_fictief#2#pas_uitgereikt",
            &pass(),
            day("2026-03-02"),
        )
        .unwrap();
    assert_eq!(gram.kind, EXECUTOGRAM);
}

/// Article 4, for the tests of findings at the act: the college decides
/// per case at the hand-out whether the pass holds two years.
const PER_CASE: &str = r#"
  - number: '4'
    text: Het college kan bij de uitreiking bepalen dat de pas twee jaar geldt.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {kind: UITREIKING}
      open_terms:
        - id: twee_jaar_geldig
          type: boolean
          required: true
          decided_per_case_by: het college
          description: Of de pas twee jaar geldt.
      execution:
        output:
          - {name: twee_jaar, type: boolean}
        actions:
          - output: twee_jaar
            value: $twee_jaar_geldig
"#;

/// A hook on the act asks a finding of the deciding authority
/// (`decided_per_case_by`): whoever records the act gives it, as for a
/// decision, and the record holds it with its fields.
#[test]
fn a_required_fact_with_a_kind_takes_findings_from_the_recorder() {
    let service = service(&format!("{LAW}{PER_CASE}"));
    let dir = cell_tempdir();
    let mut cell = Cell::in_memory(ACTOR, dir.path()).unwrap();
    let mut supplied = pass();
    supplied.insert("twee_jaar_geldig".into(), json!(true));
    let gram = cell
        .record_executogram(&service, HANDED_OUT, &supplied, day("2026-03-02"))
        .unwrap();
    assert_eq!(gram.outputs["twee_jaar"], json!(true));
    assert_eq!(gram.fields["twee_jaar_geldig"], json!(true));
}

/// A value that is no field of the fact and no finding a hook asks is
/// refused, as for a decision.
#[test]
fn a_required_fact_with_a_kind_refuses_a_finding_no_hook_asks() {
    let service = service(LAW);
    let dir = cell_tempdir();
    let mut cell = Cell::in_memory(ACTOR, dir.path()).unwrap();
    let mut supplied = pass();
    supplied.insert("twee_jaar_geldig".into(), json!(true));
    let e = cell
        .record_executogram(&service, HANDED_OUT, &supplied, day("2026-03-02"))
        .unwrap_err();
    assert!(e.to_string().contains("asks [\"twee_jaar_geldig\"]"), "{e}");
}

/// The findings a hook on the act asks of the cell's authority, so the
/// form that records the act can ask them; none without such a hook.
#[test]
fn the_findings_a_hook_on_the_act_asks_are_known_before_it_is_recorded() {
    let names = |law: &str| -> Vec<String> {
        let service = service(law);
        let dir = cell_tempdir();
        let cell = Cell::in_memory(ACTOR, dir.path()).unwrap();
        cell.act_findings(&service, HANDED_OUT, None, day("2026-03-02"))
            .unwrap()
            .into_iter()
            .map(|f| f.name)
            .collect()
    };
    assert_eq!(names(&format!("{LAW}{PER_CASE}")), ["twee_jaar_geldig"]);
    assert!(names(LAW).is_empty());
}

/// A hook on the act from a regelwerk with no version in force on the day
/// does not fire, so it asks nothing, and the other forms are not lost.
#[test]
fn a_hook_on_the_act_not_yet_in_force_asks_no_finding() {
    let later = format!(
        r#"
$schema: https://regelrecht.rijks.app/schema/v0.10.0/schema.json
$id: beleid_pas_fictief
regulatory_layer: UITVOERINGSBELEID
publication_date: '2026-06-01'
valid_from: '2027-01-01'
articles:{}"#,
        // The kind is the act of wet_pas_fictief, so the policy names it
        // in full.
        PER_CASE.replace("{kind: UITREIKING}", "{kind: wet_pas_fictief#UITREIKING}")
    );
    let mut service = LawExecutionService::new();
    service.load_law(LAW).unwrap();
    service.load_law(&later).unwrap();
    let dir = cell_tempdir();
    let cell = Cell::in_memory(ACTOR, dir.path()).unwrap();
    let asked = cell
        .act_findings(&service, HANDED_OUT, None, day("2026-03-02"))
        .unwrap();
    assert!(asked.is_empty(), "{asked:?}");
}

/// A kind another regelwerk lists as an act it computes, such as a
/// decision, takes the path of that act, with its outputs and variant: the
/// cell does not record it as a fact on its kind alone.
#[test]
fn a_kind_another_regelwerk_computes_is_not_recorded_by_its_kind_alone() {
    let mut service = service(LAW);
    service
        .load_law(
            r#"
$schema: https://regelrecht.rijks.app/schema/v0.10.0/schema.json
$id: regeling_bestelling_fictief
regulatory_layer: MINISTERIELE_REGELING
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: De bestelling wordt aangenomen als het pasnummer bekend is.
    machine_readable:
      execution:
        acts:
          - kind: wet_pas_fictief#BESTELLING
            outputs: [aangenomen]
        parameters:
          - {name: pasnummer, type: string}
        output:
          - {name: aangenomen, type: boolean}
        actions:
          - output: aangenomen
            value: true
"#,
        )
        .unwrap();
    let dir = cell_tempdir();
    let mut cell = Cell::in_memory(ACTOR, dir.path()).unwrap();
    let e = cell
        .record_executogram(&service, ORDERED, &pass(), day("2026-03-02"))
        .unwrap_err()
        .to_string();
    assert!(e.contains("performs as a decision or a submission"), "{e}");
}

/// An act computes exactly the outputs it lists (schema v0.10.0, RFC-062).
/// An item that lists none fills a node all the same and records what is
/// given, also where its article has an output of its own: recording it
/// computes nothing, and the hooks on its kind still fire.
#[test]
fn an_act_without_outputs_in_an_article_with_outputs_is_recorded_not_computed() {
    let with_output = LAW.replace(
        "        parameters:\n          - {name: pasnummer, type: string}\n  - number: '3'",
        "        parameters:\n          - {name: pasnummer, type: string}\n        output:\n          - {name: pas_bekend, type: boolean}\n        actions:\n          - {output: pas_bekend, value: true}\n  - number: '3'",
    );
    assert_ne!(with_output, LAW);
    let service = service(&with_output);
    let law = service
        .resolver()
        .get_law_for_date("wet_pas_fictief", None)
        .unwrap();
    let article = law.find_article_by_number("2").unwrap();
    let roles = service
        .article_roles("wet_pas_fictief", article, None)
        .unwrap();
    let item = article.get_produced()[0];
    assert_eq!(roles.role(item), Some(regelrecht_law_model::Role::Node));
    assert!(roles.outputs_of(item).is_empty());

    let dir = cell_tempdir();
    let mut cell = Cell::in_memory(ACTOR, dir.path()).unwrap();
    let gram = cell
        .record_executogram(&service, HANDED_OUT, &pass(), day("2026-03-02"))
        .unwrap();
    assert_eq!(gram.kind, "UITREIKING");
    assert!(
        !gram.outputs.contains_key("pas_bekend"),
        "{:?}",
        gram.outputs
    );
    assert_eq!(gram.outputs["geldig_tot"], json!("2027-03-02"));
}
