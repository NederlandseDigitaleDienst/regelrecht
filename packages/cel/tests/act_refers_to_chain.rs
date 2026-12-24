//! A hook reads the one record an act refers to and no further (schema
//! v0.10.0, RFC-062): `$act.refers_to` is what is established about that
//! record. A regelwerk that reads down `refers_to` again does not load, and
//! the cell does not search the records behind the one an act refers to for
//! a name.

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
/// the hand-out reads the holder from the order it refers to.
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
          - {name: houder_van_de_bestelling, type: string}
        actions:
          - {output: houder_van_de_bestelling, value: $act.refers_to.houder}
"#;

fn service() -> LawExecutionService {
    let mut service = LawExecutionService::new();
    service.load_law(LAW).unwrap();
    service
}

/// The same regelwerk, with the hook reading the holder two records back.
fn chained() -> String {
    LAW.replace(
        "value: $act.refers_to.houder}",
        "value: $act.refers_to.refers_to.houder}",
    )
}

#[test]
fn a_regelwerk_that_reads_down_refers_to_twice_does_not_load() {
    let law = chained();
    assert!(law.contains("$act.refers_to.refers_to.houder"), "{law}");
    let mut service = LawExecutionService::new();
    let refused = service.load_law(&law).unwrap_err().to_string();
    assert!(
        refused.contains("reads `$act.refers_to.refers_to.houder`")
            && refused.contains("the one record the act refers to"),
        "{refused}"
    );
}

#[test]
fn a_hook_reads_only_the_record_an_act_refers_to() {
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
    // The order the hand-out refers to holds no holder, and the cell does
    // not look behind it, in the designation the order refers to.
    assert_eq!(
        handed_out.outputs["houder_van_de_bestelling"]["__unknown"],
        json!(true),
        "{:?}",
        handed_out.outputs
    );
}
