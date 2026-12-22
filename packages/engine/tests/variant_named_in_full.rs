//! A variant of another regelwerk is named in full (RFC-062).
//!
//! A regelwerk on schema v0.10.0 writes a variant it does not declare as
//! `<$id>#<VARIANT>`, also where an output gives the variant. The general
//! law declares AFWIJZING and hooks on it by its short name. A decision of
//! another regelwerk whose output gives `wet_procedure#AFWIJZING` is that
//! variant, and the hook fires on it. A third regelwerk that declares an
//! AFWIJZING of its own has another variant, and the hook does not fire.

// Allowed crate-wide: test helpers outside a `#[test]` fn may unwrap, expect and
// panic too, because that is how a failing fixture reports itself.
// `allow-*-in-tests` in clippy.toml only reaches `#[test]` fns.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use regelrecht_engine::{ArticleResult, Call, LawExecutionService, Value};
use std::collections::BTreeMap;

const DATE: &str = "2026-06-01";

const V0_10_0: &str = "$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json";

/// The general law: it declares an application that leads to a BESLUIT,
/// and the variant AFWIJZING of the decision; article 2 hooks on an AFWIJZING by the short name.
fn general_law() -> String {
    format!(
        r#"{V0_10_0}
$id: wet_procedure
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Op een aanvraag volgt een besluit, dat een afwijzing kan zijn.
    machine_readable:
      act_kinds:
        - kind: AANVRAAG
        - kind: BESLUIT
      procedure_transitions:
        - {{from: AANVRAAG, to: BESLUIT}}
      act_variants:
        - kind: BESLUIT
          variant: AFWIJZING
  - number: '2'
    text: Een eis bij een afwijzing.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to:
            kind: BESLUIT
            variant: AFWIJZING
      execution:
        output:
          - {{name: op_afwijzing, type: boolean}}
        actions:
          - {{output: op_afwijzing, value: true}}
"#
    )
}

/// A special law `id` whose article 6 takes an application and grants or
/// refuses it: its output gives
/// TOEKENNING, which the law declares, or `refusal`.
fn special_law(id: &str, own_refusal: bool, refusal: &str) -> String {
    let own = if own_refusal {
        "        - kind: wet_procedure#BESLUIT\n          variant: AFWIJZING\n"
    } else {
        ""
    };
    format!(
        r#"{V0_10_0}
$id: {id}
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '6'
    text: De vergunning wordt verleend of geweigerd.
    machine_readable:
      act_variants:
        - kind: wet_procedure#BESLUIT
          variant: TOEKENNING
{own}      execution:
        acts:
          - kind: wet_procedure#AANVRAAG
          - kind: wet_procedure#BESLUIT
            variant: $soort
        parameters:
          - {{name: verleend, type: boolean, required: true}}
        output:
          - {{name: soort, type: string}}
        actions:
          - output: soort
            value:
              operation: IF
              cases:
                - when: $verleend
                  then: TOEKENNING
              default: {refusal}
"#
    )
}

fn decide(service: &LawExecutionService, law: &str, verleend: bool) -> ArticleResult {
    let parameters = BTreeMap::from([("verleend".to_string(), Value::Bool(verleend))]);
    service
        .execute_stage_in(law, "6", "BESLUIT", None, parameters, Call::default(), DATE)
        .unwrap_or_else(|e| panic!("{law}#6: {e}"))
}

fn fired(result: &ArticleResult) -> bool {
    result.outputs.get("op_afwijzing") == Some(&Value::Bool(true))
}

fn service(laws: &[String]) -> LawExecutionService {
    let mut service = LawExecutionService::new();
    for law in laws {
        service.load_law(law).unwrap();
    }
    service
}

/// A hook of the general law on its AFWIJZING, by the short name, fires on a
/// decision of another regelwerk whose output gives `wet_procedure#AFWIJZING`,
/// and not on its TOEKENNING.
#[test]
fn a_hook_on_a_short_variant_fires_on_the_full_name_an_output_gives() {
    let service = service(&[
        general_law(),
        special_law("wet_vergunning", false, "wet_procedure#AFWIJZING"),
    ]);
    assert!(fired(&decide(&service, "wet_vergunning", false)));
    assert!(!fired(&decide(&service, "wet_vergunning", true)));
}

/// A regelwerk that declares an AFWIJZING of its own gives another variant
/// than the general law's, and the hook on the general law's does not fire.
#[test]
fn a_variant_of_the_same_name_another_regelwerk_declares_is_another_variant() {
    let service = service(&[
        general_law(),
        special_law("wet_eigen_afwijzing", true, "AFWIJZING"),
    ]);
    assert!(!fired(&decide(&service, "wet_eigen_afwijzing", false)));
}

/// A short name the regelwerk does not declare is refused at load, also as
/// a literal an output gives a variant, with the full name to write.
#[test]
fn a_short_variant_literal_of_another_regelwerk_is_refused() {
    let mut service = service(&[general_law()]);
    let error = service
        .load_law(&special_law("wet_vergunning", false, "AFWIJZING"))
        .unwrap_err()
        .to_string();
    assert!(error.contains("AFWIJZING"), "{error}");
    assert!(error.contains("`wet_procedure#AFWIJZING`"), "{error}");
}
