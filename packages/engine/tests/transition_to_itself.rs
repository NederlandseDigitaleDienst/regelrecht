//! A transition from an item to that same item (schema v0.10.0, RFC-062).
//!
//! A node has any number of records, so an edge from a node to itself
//! orders nothing. A broad `to`, one without an article, may also match
//! the item of `from`: the procedure drops that edge and keeps the rest of
//! the transition. A transition that names the same item on both sides, by
//! kind and article, says nothing else, and the loader refuses it.
//!
//! The regelwerk here is fictional and written for the engine.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;

use regelrecht_engine::{Call, LawExecutionService, Value};

const V0_10_0: &str = "$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json";

/// A regelwerk whose article 1 takes a decision on an application, and
/// whose article 2 holds the transition `transition` beside the one from
/// the application to the decision.
fn regelwerk(transition: &str) -> String {
    format!(
        r#"{V0_10_0}
$id: wet_herhaling_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: soorten
    text: Op een aanvraag volgt een besluit.
    machine_readable:
      act_kinds:
        - kind: AANVRAAG
        - kind: BESLUIT
      procedure_transitions:
        - {{from: {{kind: AANVRAAG}}, to: {{kind: BESLUIT}}}}
  - number: '1'
    text: Het college beslist op de aanvraag.
    machine_readable:
      execution:
        acts:
          - kind: AANVRAAG
          - {{kind: BESLUIT, outputs: [verleend]}}
        output:
          - {{name: verleend, type: boolean}}
        actions:
          - {{output: verleend, value: true}}
  - number: '2'
    text: Na het besluit kan een besluit volgen.
    machine_readable:
      procedure_transitions:
        - {transition}
"#
    )
}

/// A `to` without an article matches every BESLUIT, also the item of
/// `from`: the edge from that item to itself is dropped, and the decision
/// is taken as before.
#[test]
fn a_broad_transition_that_matches_its_own_item_is_dropped() {
    let mut service = LawExecutionService::new();
    service
        .load_law(&regelwerk(
            "{from: {kind: BESLUIT, article: '1'}, to: {kind: BESLUIT}}",
        ))
        .unwrap();
    let result = service
        .execute_stage_in(
            "wet_herhaling_fictief",
            "1",
            "BESLUIT",
            None,
            BTreeMap::new(),
            Call::default(),
            "2026-06-01",
        )
        .unwrap();
    assert_eq!(result.outputs.get("verleend"), Some(&Value::Bool(true)));
}

/// `from` and `to` name the same item by kind and article, once written
/// short and once in full: the loader refuses the transition.
#[test]
fn a_transition_that_names_its_own_item_on_both_sides_is_refused() {
    for to in [
        "{kind: BESLUIT, article: '1'}",
        "{kind: BESLUIT, article: 'wet_herhaling_fictief#1'}",
    ] {
        let error = LawExecutionService::new()
            .load_law(&regelwerk(&format!(
                "{{from: {{kind: BESLUIT, article: '1'}}, to: {to}}}"
            )))
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(
                "article 2: has a transition from the item wet_herhaling_fictief#BESLUIT under \
                 wet_herhaling_fictief#1 to that same item"
            ),
            "{error}"
        );
    }
}
