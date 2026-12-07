//! An article that fills an open term and has other outputs as well: the
//! filling computes the term, not the rest of the article.
//!
//! A decision article of a special law often sets its own decision period:
//! it produces the decision, and it fills the period a general law leaves
//! open in a hook on that decision. The hook then reads one output of an
//! article that has many. Reading it must compute that output and what it
//! reads, and fire only a hook that produces it: the other outputs and the
//! hooks on the decision are computed where the decision itself runs. These
//! tests pin that on fictional rulework.

// Allowed crate-wide: test helpers outside a `#[test]` fn may unwrap, expect and
// panic too, because that is how a failing fixture reports itself.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use regelrecht_engine::{LawExecutionService, PathNode, PathNodeType, Value};
use std::collections::BTreeMap;

/// A general law with two hooks on every BESCHIKKING: a decision period that
/// statutory provision sets, else eight weeks, and a statement of the amount.
const GENERAL_LAW: &str = r#"
$id: algemene_wet_voorbeeld
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: |-
      Een beschikking wordt gegeven binnen de bij wettelijk voorschrift
      bepaalde termijn, of anders binnen acht weken na ontvangst.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {legal_character: BESCHIKKING, stage: BESLUIT}
      open_terms:
        - id: wettelijke_beslistermijn
          type: date
          required: false
          default:
            actions:
              - output: wettelijke_beslistermijn
                value: {operation: DATE_ADD, date: $datum_ontvangst, weeks: 8}
      execution:
        parameters:
          - {name: datum_ontvangst, type: date, required: true}
        output:
          - {name: uiterste_beslisdag, type: date}
        actions:
          - {output: uiterste_beslisdag, value: $wettelijke_beslistermijn}
  - number: '2'
    text: De beschikking vermeldt het bedrag.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {legal_character: BESCHIKKING, stage: BESLUIT}
      execution:
        parameters:
          - {name: subsidiebedrag, type: number, required: true}
        output:
          - {name: vermeld_bedrag, type: number}
        actions:
          - {output: vermeld_bedrag, value: $subsidiebedrag}
"#;

/// A special law whose one article decides on the subsidy, computes its
/// amount, and sets its own decision period.
const SPECIAL_LAW: &str = r#"
$id: subsidiewet_voorbeeld
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: |-
      Onze Minister verleent op aanvraag een subsidie van honderd euro per
      project, en beslist binnen dertien weken na ontvangst.
    machine_readable:
      implements:
        - law: algemene_wet_voorbeeld
          article: '1'
          open_term: wettelijke_beslistermijn
          host: {law: subsidiewet_voorbeeld, article: '1'}
      execution:
        produces: {legal_character: BESCHIKKING}
        parameters:
          - {name: aantal_projecten, type: number, required: true}
          - {name: datum_ontvangst, type: date, required: true}
        output:
          - {name: subsidiebedrag, type: number}
          - {name: subsidie_verleend, type: boolean}
          - {name: wettelijke_beslistermijn, type: date}
        actions:
          - output: subsidiebedrag
            value: {operation: MULTIPLY, values: [100, $aantal_projecten]}
          - output: subsidie_verleend
            value: {operation: GREATER_THAN, subject: $subsidiebedrag, value: 0}
          - output: wettelijke_beslistermijn
            value: {operation: DATE_ADD, date: $datum_ontvangst, weeks: 13}
"#;

fn service() -> LawExecutionService {
    let mut service = LawExecutionService::new();
    service.load_law(GENERAL_LAW).unwrap();
    service.load_law(SPECIAL_LAW).unwrap();
    service
}

fn parameters() -> BTreeMap<String, Value> {
    BTreeMap::from([
        ("aantal_projecten".to_string(), Value::Int(3)),
        (
            "datum_ontvangst".to_string(),
            Value::String("2026-01-05".to_string()),
        ),
    ])
}

/// Every node at or below `node` of `node_type` named `name`.
fn nodes<'n>(node: &'n PathNode, node_type: &PathNodeType, name: &str) -> Vec<&'n PathNode> {
    let own = (node.node_type == *node_type && node.name == name).then_some(node);
    own.into_iter()
        .chain(node.children.iter().flat_map(|c| nodes(c, node_type, name)))
        .collect()
}

#[test]
fn the_decision_still_has_every_output_and_every_hook() {
    let result = service()
        .evaluate_law(
            "subsidiewet_voorbeeld",
            &["subsidie_verleend"],
            parameters(),
            "2026-01-05",
        )
        .unwrap();
    assert_eq!(
        result.outputs.get("subsidie_verleend"),
        Some(&Value::Bool(true))
    );
    // Thirteen weeks from the special law, not the eight of the default.
    assert_eq!(
        result.outputs.get("uiterste_beslisdag"),
        Some(&Value::Date("2026-04-06".parse().expect("a date")))
    );
    assert_eq!(result.outputs.get("vermeld_bedrag"), Some(&Value::Int(300)));
}

#[test]
fn filling_the_term_computes_the_term_and_fires_no_hook() {
    let result = service()
        .evaluate_law_with_trace(
            "subsidiewet_voorbeeld",
            &["subsidie_verleend"],
            parameters(),
            "2026-01-05",
        )
        .unwrap();
    let root = result.trace.as_ref().unwrap();
    let filling = nodes(
        root,
        &PathNodeType::OpenTermResolution,
        "wettelijke_beslistermijn",
    );
    assert_eq!(filling.len(), 1, "the term is filled once");
    let filling = filling[0];
    assert_eq!(
        nodes(filling, &PathNodeType::Action, "wettelijke_beslistermijn").len(),
        1,
        "the filling computes the term"
    );
    for other in ["subsidiebedrag", "subsidie_verleend"] {
        assert!(
            nodes(filling, &PathNodeType::Action, other).is_empty(),
            "the filling does not compute '{other}'"
        );
    }
    for hook in ["algemene_wet_voorbeeld:1", "algemene_wet_voorbeeld:2"] {
        assert!(
            nodes(filling, &PathNodeType::HookResolution, hook).is_empty(),
            "no hook fires on the filling: '{hook}'"
        );
        assert_eq!(
            nodes(root, &PathNodeType::HookResolution, hook).len(),
            1,
            "the hook '{hook}' fires once, on the decision"
        );
    }
}

/// A general law that sets when the period starts in a `pre_actions` hook on
/// every BESCHIKKING, and a special law whose decision article reads that
/// start for the decision period it fills.
const PRE_HOOK_LAW: &str = r#"
$id: aanvangswet_voorbeeld
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: Een termijn vangt aan op de dag na ontvangst.
    machine_readable:
      hooks:
        - hook_point: pre_actions
          applies_to: {legal_character: BESCHIKKING, stage: BESLUIT}
      execution:
        parameters:
          - {name: datum_ontvangst, type: date, required: true}
        output:
          - {name: aanvang_termijn, type: date}
        actions:
          - output: aanvang_termijn
            value: {operation: DATE_ADD, date: $datum_ontvangst, days: 1}
"#;

/// The decision article of [`SPECIAL_LAW`], with a decision period of
/// thirteen weeks from the start the `pre_actions` hook sets.
fn special_law_reading_the_start() -> String {
    SPECIAL_LAW.replace(
        "value: {operation: DATE_ADD, date: $datum_ontvangst, weeks: 13}",
        "value: {operation: DATE_ADD, date: $aanvang_termijn, weeks: 13}",
    )
}

#[test]
fn a_pre_actions_hook_the_term_reads_still_fires() {
    let mut service = LawExecutionService::new();
    service.load_law(GENERAL_LAW).unwrap();
    service.load_law(PRE_HOOK_LAW).unwrap();
    service.load_law(&special_law_reading_the_start()).unwrap();
    let result = service
        .evaluate_law(
            "subsidiewet_voorbeeld",
            &["subsidie_verleend"],
            parameters(),
            "2026-01-05",
        )
        .unwrap();
    // Thirteen weeks from the day after receipt.
    assert_eq!(
        result.outputs.get("uiterste_beslisdag"),
        Some(&Value::Date("2026-04-07".parse().expect("a date")))
    );
}

/// A special law whose decision article fills the decision period without
/// computing it: a `post_actions` hook on its decision does.
const FILLED_BY_A_HOOK: &str = r#"
$id: subsidiewet_voorbeeld
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: Onze Minister verleent op aanvraag een subsidie van honderd euro per project.
    machine_readable:
      implements:
        - law: algemene_wet_voorbeeld
          article: '1'
          open_term: wettelijke_beslistermijn
          host: {law: subsidiewet_voorbeeld, article: '1'}
      execution:
        produces: {legal_character: BESCHIKKING}
        parameters:
          - {name: aantal_projecten, type: number, required: true}
          - {name: datum_ontvangst, type: date, required: true}
        output:
          - {name: subsidiebedrag, type: number}
          - {name: subsidie_verleend, type: boolean}
        actions:
          - output: subsidiebedrag
            value: {operation: MULTIPLY, values: [100, $aantal_projecten]}
          - output: subsidie_verleend
            value: {operation: GREATER_THAN, subject: $subsidiebedrag, value: 0}
"#;

/// A law with a `post_actions` hook on every BESCHIKKING that sets a decision
/// period of ten weeks.
const PERIOD_HOOK_LAW: &str = r#"
$id: termijnwet_voorbeeld
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: Op een aanvraag wordt binnen tien weken na ontvangst beslist.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {legal_character: BESCHIKKING, stage: BESLUIT}
      execution:
        parameters:
          - {name: datum_ontvangst, type: date, required: true}
        output:
          - {name: wettelijke_beslistermijn, type: date}
        actions:
          - output: wettelijke_beslistermijn
            value: {operation: DATE_ADD, date: $datum_ontvangst, weeks: 10}
"#;

#[test]
fn a_hook_that_produces_the_term_still_fires_on_the_filling() {
    let mut service = LawExecutionService::new();
    service.load_law(GENERAL_LAW).unwrap();
    service.load_law(PERIOD_HOOK_LAW).unwrap();
    service.load_law(FILLED_BY_A_HOOK).unwrap();
    let result = service
        .evaluate_law_with_trace(
            "subsidiewet_voorbeeld",
            &["subsidie_verleend"],
            parameters(),
            "2026-01-05",
        )
        .unwrap();
    // Ten weeks, from the hook, not the eight of the default.
    assert_eq!(
        result.outputs.get("uiterste_beslisdag"),
        Some(&Value::Date("2026-03-16".parse().expect("a date")))
    );
    let root = result.trace.as_ref().unwrap();
    let filling = nodes(
        root,
        &PathNodeType::OpenTermResolution,
        "wettelijke_beslistermijn",
    );
    let [filling] = filling.as_slice() else {
        panic!("the term is filled once: {filling:?}");
    };
    assert_eq!(
        nodes(
            filling,
            &PathNodeType::HookResolution,
            "termijnwet_voorbeeld:1"
        )
        .len(),
        1,
        "the hook producing the term fires on the filling"
    );
    assert!(
        nodes(
            filling,
            &PathNodeType::HookResolution,
            "algemene_wet_voorbeeld:2"
        )
        .is_empty(),
        "the hook stating the amount does not"
    );
}

/// A law whose `post_actions` hook on every BESCHIKKING sets when the period
/// starts, postponed by a number of weeks its open term leaves to the law of
/// the decision. It produces no decision period, so it does not fire on the
/// filling of one.
const START_HOOK_LAW: &str = r#"
$id: aanvangswet_voorbeeld
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: Een termijn vangt aan op de dag van ontvangst, uitgesteld met de bij de beschikking bepaalde weken.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {legal_character: BESCHIKKING, stage: BESLUIT}
      open_terms:
        - id: uitstel_weken
          type: number
          required: false
          default:
            actions:
              - {output: uitstel_weken, value: 0}
      execution:
        parameters:
          - {name: datum_ontvangst, type: date, required: true}
        output:
          - {name: aanvang_termijn, type: date}
        actions:
          - output: aanvang_termijn
            value: {operation: DATE_ADD, date: $datum_ontvangst, weeks: $uitstel_weken}
"#;

/// A law whose `post_actions` hook on every BESCHIKKING sets a decision
/// period of ten weeks from the start the other hook sets.
const PERIOD_FROM_START_LAW: &str = r#"
$id: termijnwet_voorbeeld
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: Op een aanvraag wordt binnen tien weken na de aanvang van de termijn beslist.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {legal_character: BESCHIKKING, stage: BESLUIT}
      execution:
        parameters:
          - {name: datum_ontvangst, type: date, required: true}
        input:
          - name: aanvang_termijn
            type: date
            source:
              regulation: aanvangswet_voorbeeld
              output: aanvang_termijn
              parameters: {datum_ontvangst: $datum_ontvangst}
        output:
          - {name: wettelijke_beslistermijn, type: date}
        actions:
          - output: wettelijke_beslistermijn
            value: {operation: DATE_ADD, date: $aanvang_termijn, weeks: 10}
"#;

/// [`FILLED_BY_A_HOOK`], with a second article that postpones the start by a
/// week per project, for its own decision only.
fn special_law_postponing_the_start() -> String {
    format!(
        "{FILLED_BY_A_HOOK}  - number: '2'
    text: De termijn vangt een week per project later aan.
    machine_readable:
      implements:
        - law: aanvangswet_voorbeeld
          article: '1'
          open_term: uitstel_weken
          host: {{law: subsidiewet_voorbeeld, article: '1'}}
      execution:
        parameters:
          - {{name: aantal_projecten, type: number, required: true}}
        output:
          - {{name: uitstel_weken, type: number}}
        actions:
          - {{output: uitstel_weken, value: $aantal_projecten}}
"
    )
}

/// The hook that produces the term fires on the filling, and reads the
/// output of a hook that does not fire there. It reads it as the decision's
/// all the same (RFC-058): with the postponement the decision's law sets
/// for its own decision, in the decision's scope.
#[test]
fn a_hook_on_the_filling_reads_another_hook_on_the_decision_as_the_decisions() {
    let mut service = LawExecutionService::new();
    service.load_law(GENERAL_LAW).unwrap();
    service.load_law(START_HOOK_LAW).unwrap();
    service.load_law(PERIOD_FROM_START_LAW).unwrap();
    service
        .load_law(&special_law_postponing_the_start())
        .unwrap();
    let result = service
        .evaluate_law(
            "subsidiewet_voorbeeld",
            &["subsidie_verleend"],
            parameters(),
            "2026-01-05",
        )
        .unwrap();
    // Three projects postpone the start three weeks; ten weeks from there.
    assert_eq!(
        result.outputs.get("uiterste_beslisdag"),
        Some(&Value::Date("2026-04-06".parse().expect("a date")))
    );
}

/// [`PERIOD_HOOK_LAW`], with a decision period of a day per euro of the
/// subsidy: the hook reads an output of the article it fires on.
const PERIOD_FROM_AMOUNT_LAW: &str = r#"
$id: termijnwet_voorbeeld
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: Op een aanvraag wordt beslist binnen een dag per euro subsidie na ontvangst.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {legal_character: BESCHIKKING, stage: BESLUIT}
      execution:
        parameters:
          - {name: datum_ontvangst, type: date, required: true}
          - {name: subsidiebedrag, type: number, required: true}
        output:
          - {name: wettelijke_beslistermijn, type: date}
        actions:
          - output: wettelijke_beslistermijn
            value: {operation: DATE_ADD, date: $datum_ontvangst, days: $subsidiebedrag}
"#;

#[test]
fn the_filling_computes_what_a_hook_producing_the_term_reads() {
    let mut service = LawExecutionService::new();
    service.load_law(GENERAL_LAW).unwrap();
    service.load_law(PERIOD_FROM_AMOUNT_LAW).unwrap();
    service.load_law(FILLED_BY_A_HOOK).unwrap();
    let result = service
        .evaluate_law_with_trace(
            "subsidiewet_voorbeeld",
            &["subsidie_verleend"],
            parameters(),
            "2026-01-05",
        )
        .unwrap();
    // Three hundred days from receipt, for three projects of a hundred euro.
    assert_eq!(
        result.outputs.get("uiterste_beslisdag"),
        Some(&Value::Date("2026-11-01".parse().expect("a date")))
    );
    let root = result.trace.as_ref().unwrap();
    let filling = nodes(
        root,
        &PathNodeType::OpenTermResolution,
        "wettelijke_beslistermijn",
    );
    let [filling] = filling.as_slice() else {
        panic!("the term is filled once: {filling:?}");
    };
    assert_eq!(
        nodes(filling, &PathNodeType::Action, "subsidiebedrag").len(),
        1,
        "the filling computes the amount the hook reads"
    );
    assert!(
        nodes(filling, &PathNodeType::Action, "subsidie_verleend").is_empty(),
        "the filling does not compute what nothing on it reads"
    );
}
