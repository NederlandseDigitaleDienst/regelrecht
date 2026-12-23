//! An act computes exactly the outputs it lists (schema v0.10.0, RFC-062).
//!
//! An item under `execution.acts` with `outputs` computes those. An item
//! without them computes nothing and records what is given. An output of
//! the article that no item lists is an ordinary output: a call to it
//! computes it, and no act does. A call to the decision of an article as a
//! whole, whose concluding act lists no `outputs`, would give an empty
//! decision, and is refused.
//!
//! The regelwerk here is fictional and written for the engine.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;

use regelrecht_engine::{LawExecutionService, Value};

const DATE: &str = "2026-06-01";

/// Article 1 declares the kinds. Article 2 decides, listing `verleend`, and
/// has `toelichting`, which no item lists. Article 3 records an examination
/// that lists no outputs, beside its output `onderzocht`. Article 4 calls
/// both unlisted outputs. `extra` is added to article 4's inputs.
fn law(extra: &str) -> String {
    format!(
        r#"$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json
$id: wet_uitkomst_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: De soorten handeling.
    machine_readable:
      act_kinds:
        - kind: BESLUIT
        - kind: ONDERZOEK
  - number: '2'
    text: Het college verleent de vergunning en licht dat toe.
    machine_readable:
      execution:
        acts:
          - {{kind: BESLUIT, outputs: [verleend]}}
        output:
          - {{name: verleend, type: boolean}}
          - {{name: toelichting, type: string}}
        actions:
          - {{output: verleend, value: true}}
          - {{output: toelichting, value: ruim voldaan}}
  - number: '3'
    text: Een onderzoek vindt plaats.
    machine_readable:
      execution:
        acts:
          - {{kind: ONDERZOEK, parameters: [bsn]}}
        parameters:
          - {{name: bsn, type: string}}
        output:
          - {{name: onderzocht, type: boolean}}
        actions:
          - {{output: onderzocht, value: true}}
  - number: '4'
    text: Wat uit de artikelen 2 en 3 volgt.
    machine_readable:
      execution:
        input:
          - name: toelichting
            type: string
            source:
              article: wet_uitkomst_fictief#2
              output: toelichting
          - name: onderzocht
            type: boolean
            source:
              article: wet_uitkomst_fictief#3
              output: onderzocht
              parameters:
                bsn: '999990001'
{extra}        output:
          - {{name: samen, type: string}}
          - {{name: ook_onderzocht, type: boolean}}
        actions:
          - {{output: samen, value: $toelichting}}
          - {{output: ook_onderzocht, value: $onderzocht}}
"#
    )
}

fn service(source: &str) -> LawExecutionService {
    let mut service = LawExecutionService::new();
    service.load_law(source).unwrap();
    service
}

#[test]
fn an_act_computes_only_the_outputs_it_lists() {
    let service = service(&law(""));
    let law = service
        .resolver()
        .get_law_for_date("wet_uitkomst_fictief", None)
        .unwrap();
    for (number, expected) in [("2", vec!["verleend"]), ("3", vec![])] {
        let article = law.find_article_by_number(number).unwrap();
        let roles = service
            .article_roles("wet_uitkomst_fictief", article, None)
            .unwrap();
        let item = article.get_produced()[0];
        assert_eq!(roles.outputs_of(item), expected, "article {number}");
    }
}

/// An item without `outputs` that fills a node records what is given: its
/// article names it as a fact by its kind, also where the article has an
/// output of its own.
#[test]
fn an_act_without_outputs_is_recorded_by_its_kind() {
    let service = service(&law(""));
    let law = service
        .resolver()
        .get_law_for_date("wet_uitkomst_fictief", None)
        .unwrap();
    let article = law.find_article_by_number("3").unwrap();
    let facts: Vec<&str> = article
        .get_facts()
        .iter()
        .filter_map(|f| f.fact.as_deref())
        .collect();
    assert_eq!(facts, ["ONDERZOEK"]);
    let roles = service
        .article_roles("wet_uitkomst_fictief", article, None)
        .unwrap();
    assert!(roles.records_fact(&article.get_facts()[0]));
    let deciding = law.find_article_by_number("2").unwrap();
    assert!(deciding.get_facts().is_empty());
}

/// An output no item lists is computed when a call asks for it: beside a
/// decision that lists other outputs, and beside an act that lists none.
#[test]
fn a_call_computes_an_output_no_act_lists() {
    let service = service(&law(""));
    let result = service
        .evaluate_law(
            "wet_uitkomst_fictief",
            &["samen", "ook_onderzocht"],
            BTreeMap::new(),
            DATE,
        )
        .unwrap();
    assert_eq!(
        result.outputs["samen"],
        Value::String("ruim voldaan".into())
    );
    assert_eq!(result.outputs["ook_onderzocht"], Value::Bool(true));
}

/// A call to the decision of article 3 as a whole names no output, and no
/// act of article 3 lists any: the decision would be empty, so the loader
/// refuses the call (T5), naming the article.
#[test]
fn a_call_to_a_decision_whose_act_lists_no_outputs_is_refused() {
    let extra = "          - name: besluit
            type: decision
            source:
              article: wet_uitkomst_fictief#3
              parameters:
                bsn: '999990001'
";
    let error = LawExecutionService::new()
        .load_law(&law(extra))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains(
            "calls the decision of wet_uitkomst_fictief#3, but no act of it lists `outputs`"
        ),
        "{error}"
    );
}
