//! An act of a declared kind that no item performs (RFC-062), such as the
//! withdrawal of an application, is recorded by its kind as a record on its
//! own. It may refer to any record of the chronicle, not only to a
//! decision, and it is no decision on the record it refers to.

// Test helpers outside a `#[test]` fn may unwrap and panic too; that is how
// a failing fixture reports itself.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use regelrecht_cel::Cell;
use regelrecht_engine::LawExecutionService;
use serde_json::{Map, json};

mod common;
use common::{cell_tempdir, day, object_map, service_of};

const ACTOR: &str = "gemeente_fictief";

/// A fictional permit. Article 1 declares the kinds, article 2 establishes
/// the application, article 3 decides on it, and a transition in article 1
/// that names both articles joins the two in one procedure. Article 4 lets
/// the applicant withdraw the application: it declares the kind INTREKKING
/// with what a withdrawal states, and no item performs it, so the cell
/// records it by its kind (`wet_vergunning_fictief#4#INTREKKING`) and
/// computes nothing.
const LAW: &str = r#"
$schema: https://regelrecht.rijks.app/schema/v0.10.0/schema.json
$id: wet_vergunning_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: De soorten handeling.
    machine_readable:
      act_kinds:
        - kind: BESLUIT
        - kind: AANVRAAG
          fields:
            - {name: datum_ontvangst, type: date, act_date: true}
      procedure_transitions:
        - {from: {kind: AANVRAAG, article: '2'}, to: {kind: BESLUIT, article: '3'}}
  - number: '2'
    text: Een vergunning wordt aangevraagd.
    machine_readable:
      execution:
        acts:
          - {kind: AANVRAAG, parameters: [adres]}
        parameters:
          - {name: adres, type: string}
  - number: '3'
    text: Het college verleent de vergunning.
    machine_readable:
      execution:
        acts:
          - {kind: BESLUIT, legal_character: BESCHIKKING, outputs: [verleend]}
        output:
          - {name: verleend, type: boolean}
        actions:
          - {output: verleend, value: true}
  - number: '4'
    text: De aanvrager kan de aanvraag intrekken.
    machine_readable:
      act_kinds:
        - kind: INTREKKING
          fields:
            - {name: reden, type: string}
"#;

const LAW_ID: &str = "wet_vergunning_fictief";

fn service() -> LawExecutionService {
    service_of(&[LAW])
}

#[test]
fn an_act_of_a_declared_kind_may_refer_to_an_application_and_decides_nothing() {
    let service = service();
    let dir = cell_tempdir();
    let mut cell = Cell::in_memory(ACTOR, dir.path()).unwrap();
    let application = cell
        .record_submission(
            &service,
            &[],
            LAW_ID,
            "2",
            None,
            &object_map(json!({"adres": "Dorpsstraat 1"})),
            day("2026-03-02"),
        )
        .unwrap();
    let withdrawal = cell
        .record_fact_referring(
            &service,
            &[],
            &format!("{LAW_ID}#4#INTREKKING"),
            &object_map(json!({"reden": "verhuisd"})),
            Some(&application.id),
            day("2026-03-03"),
        )
        .unwrap();
    assert_eq!(withdrawal.kind, "INTREKKING");
    assert!(withdrawal.outputs.is_empty(), "{:?}", withdrawal.outputs);
    assert_eq!(withdrawal.fields["reden"], json!("verhuisd"));
    assert_eq!(
        withdrawal.refers_to.as_deref(),
        Some(application.id.as_str())
    );
    // The withdrawal is no decision on the application: deciding on it is
    // still for the regelwerk to allow or not, not refused as decided.
    let decided = cell
        .decide(
            &service,
            &[],
            LAW_ID,
            "3",
            &application.id,
            &Map::new(),
            &Map::new(),
            day("2026-03-04"),
        )
        .unwrap();
    assert_eq!(decided[0].kind, "BESLUIT");
}
