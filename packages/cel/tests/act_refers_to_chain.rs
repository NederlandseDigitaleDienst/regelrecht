//! A hook reads down the chain of records an act refers to, one explicit
//! step at a time (schema v0.10.0, RFC-062): `$act.refers_to` is the record
//! the act refers to, and `$act.refers_to.refers_to` the record that one
//! refers to in turn. The cell builds each step from what its chronicle
//! holds; it does not search the chain for a name.

// Test helpers outside a `#[test]` fn may unwrap and panic too; that is how
// a failing fixture reports itself.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use regelrecht_cel::Cell;
use regelrecht_engine::LawExecutionService;
use serde_json::{Map, json};

mod common;
use common::{cell_tempdir, day, object_map};

const ACTOR: &str = "gemeente_fictief";

/// A fictional pass: the municipality designates a holder, orders a pass
/// for that designation and hands the pass out for that order. The hook on
/// the hand-out reads the holder two records back.
const LAW: &str = r#"
$schema: https://regelrecht.rijks.app/schema/v0.10.0/schema.json
$id: wet_pas_keten_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Het college wijst een houder aan, bestelt een pas en reikt die uit.
    machine_readable:
      act_kinds:
        - kind: AANWIJZING
          fields:
            - {name: houder, type: string}
        - kind: BESTELLING
          fields:
            - {name: dag_van_bestelling, type: date, act_date: true}
        - kind: UITREIKING
          fields:
            - {name: dag_van_uitreiking, type: date, act_date: true}
  - number: '2'
    text: De pas staat op naam van de aangewezen houder.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {kind: UITREIKING}
      execution:
        output:
          - {name: pas_op_naam_van, type: string}
          - {name: houder_van_de_bestelling, type: string}
          - {name: houder_voorbij_de_aanwijzing, type: string}
        actions:
          - {output: pas_op_naam_van, value: $act.refers_to.refers_to.houder}
          - {output: houder_van_de_bestelling, value: $act.refers_to.houder}
          - output: houder_voorbij_de_aanwijzing
            value: $act.refers_to.refers_to.refers_to.houder
"#;

fn service() -> LawExecutionService {
    let mut service = LawExecutionService::new();
    service.load_law(LAW).unwrap();
    service
}

#[test]
fn a_hook_on_an_act_reads_a_record_two_steps_down_the_chain() {
    let service = service();
    let dir = cell_tempdir();
    let mut cell = Cell::in_memory(ACTOR, dir.path()).unwrap();
    let on = day("2026-03-02");
    let designated = cell
        .record_executogram(
            &service,
            "wet_pas_keten_fictief#1#AANWIJZING",
            &object_map(json!({"houder": "H-7"})),
            on,
        )
        .unwrap();
    let ordered = cell
        .record_executogram_referring(
            &service,
            "wet_pas_keten_fictief#1#BESTELLING",
            &Map::new(),
            Some(&designated.id),
            on,
        )
        .unwrap();
    let handed_out = cell
        .record_executogram_referring(
            &service,
            "wet_pas_keten_fictief#1#UITREIKING",
            &Map::new(),
            Some(&ordered.id),
            on,
        )
        .unwrap();
    // The hand-out holds no holder of its own: the hook reads it from the
    // designation the order refers to.
    assert!(
        !handed_out.fields.contains_key("houder"),
        "{:?}",
        handed_out.fields
    );
    assert_eq!(handed_out.outputs["pas_op_naam_van"], json!("H-7"));
    // Each step is explicit: the order the hand-out refers to holds no
    // holder, and the engine does not look further down the chain for one.
    assert_eq!(
        handed_out.outputs["houder_van_de_bestelling"]["__unknown"],
        json!(true),
        "{:?}",
        handed_out.outputs
    );
    // The designation refers to no record, so a step past it reads nothing.
    assert_eq!(
        handed_out.outputs["houder_voorbij_de_aanwijzing"]["__unknown"],
        json!(true),
        "{:?}",
        handed_out.outputs
    );
}
