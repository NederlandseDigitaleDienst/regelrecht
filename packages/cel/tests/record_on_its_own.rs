//! An item that stands on its own in its procedure (RFC-062), such as the
//! withdrawal of an application, is recorded as a record of its own kind.
//! It may refer to any record of the chronicle, not only to a decision, and
//! it is no decision on the record it refers to.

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
/// the application, article 3 decides on it, and article 4 lets the
/// applicant withdraw it: an INTREKKING, to and from which no transition
/// leads, so it stands on its own. The withdrawal lists no `outputs`, so
/// recording it computes nothing (schema v0.10.0): the article's output
/// `ingetrokken` is computed only when asked for.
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
        - kind: INTREKKING
        - kind: AANVRAAG
          fields:
            - {name: datum_ontvangst, type: date, act_date: true}
      procedure_transitions:
        - {from: {kind: AANVRAAG}, to: {kind: BESLUIT}}
  - number: '2'
    text: Een vergunning wordt aangevraagd.
    machine_readable:
      execution:
        acts:
          - {kind: AANVRAAG, procedure: vergunning, parameters: [adres]}
        parameters:
          - {name: adres, type: string}
  - number: '3'
    text: Het college verleent de vergunning.
    machine_readable:
      execution:
        acts:
          - {kind: BESLUIT, legal_character: BESCHIKKING, procedure: vergunning, outputs: [verleend]}
        output:
          - {name: verleend, type: boolean}
        actions:
          - {output: verleend, value: true}
  - number: '4'
    text: De aanvrager kan de aanvraag intrekken.
    machine_readable:
      execution:
        acts:
          - {kind: INTREKKING, procedure: vergunning, parameters: [reden]}
        parameters:
          - {name: reden, type: string}
        output:
          - {name: ingetrokken, type: boolean}
        actions:
          - {output: ingetrokken, value: true}
"#;

const LAW_ID: &str = "wet_vergunning_fictief";

fn service() -> LawExecutionService {
    service_of(&[LAW])
}

#[test]
fn a_record_on_its_own_may_refer_to_an_application_and_decides_nothing() {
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
        .record_submission(
            &service,
            &[],
            LAW_ID,
            "4",
            Some(regelrecht_cel::Reference::Local(&application.id)),
            &object_map(json!({"reden": "verhuisd"})),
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
