//! An article that fires as a hook gives an order (`orders`, schema v0.8.26,
//! RFC-060): it says that something must now be done and names the fact that
//! follows once it is. The cell derives the open orders from its chronicle;
//! whoever carries one out records the fact, referring to the record the
//! hook fired on. A fact another cell must receive reaches it as a receipt
//! that keeps the link, so an answer finds the request it answers.
//!
//! The fixture is a small fictional regelwerk: an application for a card, a
//! policy that asks an examining body for advice when an application comes
//! in, and orders the card once a decision grants it.

// Test helpers outside a `#[test]` fn may unwrap and panic too; that is how
// a failing fixture reports itself.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{assert_refused, cell_tempdir, object_map, service_of, write_identity};

use chrono::NaiveDate;
use regelrecht_cel::{Cell, EXECUTOGRAM, Executor, Gram, Order, Simulated, System};
use regelrecht_engine::LawExecutionService;
use serde_json::{Map, Value, json};

/// A procedure for a beschikking: the day of the application and the day of
/// the decision are filled by the cell.
const GENERAL_LAW: &str = r#"
$id: wet_algemeen_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
procedure:
  - id: beschikking
    default: true
    applies_to: {legal_character: BESCHIKKING}
    stages:
      - name: AANVRAAG
        requires: [{name: aanvraag_datum, type: date}]
      - name: BESLUIT
        requires: [{name: besluit_datum, type: date}]
      - name: BEKENDMAKING
articles:
  - number: '1'
    text: Een besluit wordt gemotiveerd.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {legal_character: BESCHIKKING, stage: BESLUIT}
      execution:
        output:
          - {name: motivering_vereist, type: boolean}
        actions:
          - {output: motivering_vereist, value: true}
"#;

/// Article 1 establishes an application for a card and decides on it.
const CARD_LAW: &str = r#"
$id: wet_kaart_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Het college verstrekt op aanvraag een kaart aan wie ernstig beperkt is.
    machine_readable:
      execution:
        produces:
          - type: AANVRAAG
            requests: wet_kaart_fictief#1
            parameters: [bsn, ernstig_beperkt]
          - type: BESCHIKKING
            outputs: [kaart_verstrekt]
        parameters:
          - {name: bsn, type: string}
          - {name: ernstig_beperkt, type: boolean}
        output:
          - {name: kaart_verstrekt, type: boolean}
        actions:
          - {output: kaart_verstrekt, value: $ernstig_beperkt}
"#;

/// Article 9 asks the examining body for advice when an application comes
/// in, unless the applicant was examined before; article 5 is the advice;
/// article 7 orders the card when a decision grants it.
const POLICY: &str = r#"
$id: beleid_kaart_fictief
regulatory_layer: UITVOERINGSBELEID
publication_date: '2026-01-01'
valid_from: '2026-01-01'
url: https://example.org/beleid
articles:
  - number: '5'
    text: Wie onderzoekt, brengt het college advies uit.
    machine_readable:
      requires:
        - fact: advies_uitgebracht
          parameters: [bsn, advies_positief]
          competent_authority: {name: onderzoeksdienst, type: CATEGORY}
        - fact: advies_ontvangen
          parameters: [bsn, advies_positief]
          competent_authority: {name: college, type: CATEGORY}
      execution:
        parameters:
          - {name: bsn, type: string}
          - {name: advies_positief, type: boolean}
  - number: '7'
    text: Verstrekt het college een kaart, dan bestelt het haar bij de drukker.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {legal_character: BESCHIKKING, stage: BESLUIT}
      requires:
        - fact: kaart_besteld
          parameters: [besluit_datum]
          competent_authority: {name: college, type: CATEGORY}
      orders:
        - fact: kaart_besteld
          when: $kaart_bestellen
      execution:
        parameters:
          - {name: besluit_datum, type: date}
          - {name: kaart_verstrekt, type: boolean}
        output:
          - {name: kaart_bestellen, type: boolean}
        actions:
          - {output: kaart_bestellen, value: $kaart_verstrekt}
  - number: '9'
    text: >-
      Komt een aanvraag binnen, dan vraagt het college de onderzoeksdienst om
      advies, tenzij de aanvrager eerder is onderzocht.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {submission: AANVRAAG, established_by: 'wet_kaart_fictief#1'}
      requires:
        - fact: advies_gevraagd
          parameters: [bsn, aanvraag_datum]
          competent_authority: {name: college, type: CATEGORY}
        - fact: adviesvraag_ontvangen
          parameters: [bsn, aanvraag_datum]
          competent_authority: {name: onderzoeksdienst, type: CATEGORY}
      orders:
        - fact: advies_gevraagd
          when: $advies_vragen
          description: De onderzoeksdienst om advies vragen.
      execution:
        parameters:
          - {name: bsn, type: string}
          - {name: aanvraag_datum, type: date}
          - {name: eerder_onderzocht, type: boolean}
        output:
          - {name: advies_vragen, type: boolean}
        actions:
          - output: advies_vragen
            value: {operation: NOT, value: $eerder_onderzocht}
"#;

const LAW: &str = "wet_kaart_fictief";
const ASK: &str = "beleid_kaart_fictief#9#advies_gevraagd";
const ORDER_CARD: &str = "beleid_kaart_fictief#7#kaart_besteld";
const ADVICE: &str = "beleid_kaart_fictief#5#advies_uitgebracht";

fn day(on: &str) -> NaiveDate {
    common::day(on)
}

fn service() -> LawExecutionService {
    service_of(&[GENERAL_LAW, CARD_LAW, POLICY])
}

/// A cell of `category` with `executors` in its identity, and the directory
/// that must outlive it.
fn cell(actor: &str, category: &str, executors: &str) -> (Cell, tempfile::TempDir) {
    let dir = cell_tempdir();
    write_identity(
        dir.path(),
        &format!("name: {actor}\ncategory: {category}\n{executors}"),
    );
    (Cell::in_memory(actor, dir.path()).unwrap(), dir)
}

/// The municipality, which gives asking for advice and ordering the card to
/// a system.
fn municipality() -> (Cell, tempfile::TempDir) {
    cell(
        "gemeente_fictief",
        "college",
        &format!("executors:\n  '{ASK}': system\n  '{ORDER_CARD}': system\n"),
    )
}

fn examiner() -> (Cell, tempfile::TempDir) {
    cell("onderzoeksdienst_fictief", "onderzoeksdienst", "")
}

fn apply(service: &LawExecutionService, cell: &mut Cell, eerder_onderzocht: bool) -> Gram {
    cell.record_submission(
        service,
        &[],
        LAW,
        "1",
        None,
        &object_map(json!({
            "bsn": "999990019",
            "ernstig_beperkt": true,
            "eerder_onderzocht": eerder_onderzocht,
        })),
        day("2026-03-02"),
    )
    .unwrap()
}

/// A system that says no to every order.
struct Refusing;

impl System for Refusing {
    fn carry_out(&mut self, _order: &Order) -> Result<Map<String, Value>, String> {
        Err("the coupling is down".to_string())
    }
}

#[test]
fn an_order_stands_while_its_condition_holds() {
    let service = service();
    let (mut gemeente, _dir) = municipality();
    let app = apply(&service, &mut gemeente, false);
    let open = gemeente.open_orders(&service, &[]).unwrap();
    assert_eq!(open.len(), 1, "{open:?}");
    let order = &open[0];
    assert_eq!(order.fact, ASK);
    assert_eq!(order.refers_to, app.id);
    assert_eq!(order.executor, Executor::System);
    // The day of the record reaches the hook through the date its stage
    // requires; the application does not hold it as a field.
    assert_eq!(order.fields["aanvraag_datum"], json!("2026-03-02"));
    assert_eq!(order.fields["bsn"], json!("999990019"));
    assert!(!app.fields.contains_key("aanvraag_datum"), "{app:?}");

    let (mut other, _dir) = municipality();
    apply(&service, &mut other, true);
    assert!(other.open_orders(&service, &[]).unwrap().is_empty());
}

#[test]
fn an_order_is_carried_out_once_per_record() {
    let service = service();
    let (mut gemeente, _dir) = municipality();
    let app = apply(&service, &mut gemeente, false);
    let run = gemeente
        .run_system_orders(&service, &[], &mut Simulated, day("2026-03-02"))
        .unwrap();
    assert_eq!(run.recorded.len(), 1);
    assert!(run.failed.is_empty());
    let asked = &run.recorded[0];
    assert_eq!(asked.kind, EXECUTOGRAM);
    assert_eq!(asked.fact.as_deref(), Some("advies_gevraagd"));
    assert_eq!(asked.refers_to.as_deref(), Some(app.id.as_str()));
    assert!(gemeente.open_orders(&service, &[]).unwrap().is_empty());

    // The record's id keeps the order from being carried out again.
    let again = gemeente
        .run_system_orders(&service, &[], &mut Simulated, day("2026-03-03"))
        .unwrap();
    assert!(again.recorded.is_empty());
    let order = Order {
        fact: ASK.to_string(),
        refers_to: app.id.clone(),
        since: app.recorded_on,
        fields: Map::new(),
        executor: Executor::System,
    };
    let e = gemeente
        .carry_out(&service, &[], &order, &Map::new(), day("2026-03-03"))
        .unwrap_err();
    assert_refused(&e, "carried out already");

    // A second application is a second record, with an order of its own.
    let second = apply(&service, &mut gemeente, false);
    let open = gemeente.open_orders(&service, &[]).unwrap();
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].refers_to, second.id);
}

#[test]
fn an_order_whose_system_fails_stays_open() {
    let service = service();
    let (mut gemeente, _dir) = municipality();
    apply(&service, &mut gemeente, false);
    let run = gemeente
        .run_system_orders(&service, &[], &mut Refusing, day("2026-03-02"))
        .unwrap();
    assert!(run.recorded.is_empty());
    assert_eq!(run.failed.len(), 1);
    assert_eq!(run.failed[0].1, "the coupling is down");
    assert_eq!(gemeente.open_orders(&service, &[]).unwrap().len(), 1);
}

#[test]
fn an_order_for_a_person_waits_for_that_person() {
    let service = service();
    let (mut gemeente, _dir) = cell("gemeente_fictief", "college", "");
    apply(&service, &mut gemeente, false);
    let run = gemeente
        .run_system_orders(&service, &[], &mut Simulated, day("2026-03-02"))
        .unwrap();
    assert!(run.recorded.is_empty());
    let open = gemeente.open_orders(&service, &[]).unwrap();
    assert_eq!(open[0].executor, Executor::Person);
    gemeente
        .carry_out(&service, &[], &open[0], &Map::new(), day("2026-03-04"))
        .unwrap();
    assert!(gemeente.open_orders(&service, &[]).unwrap().is_empty());
}

/// The municipality asks for advice; the examining body receives the
/// request, answers it, and the municipality receives the advice as the
/// answer to its own request.
#[test]
fn a_fact_reaches_the_other_cell_and_its_answer_finds_the_request() {
    let service = service();
    let (mut gemeente, _g) = municipality();
    let (mut ggd, _o) = examiner();
    apply(&service, &mut gemeente, false);
    let run = gemeente
        .run_system_orders(&service, &[], &mut Simulated, day("2026-03-02"))
        .unwrap();
    let asked = run.recorded[0].clone();

    let request = ggd
        .receive_fact(&service, &asked, gemeente.grams(), day("2026-03-02"))
        .unwrap()
        .unwrap();
    assert_eq!(request.fact.as_deref(), Some("adviesvraag_ontvangen"));
    assert_eq!(request.refers_to, None);
    let received = request.received.as_ref().unwrap();
    assert_eq!(
        (received.from.as_str(), received.id.as_str()),
        ("gemeente_fictief", asked.id.as_str())
    );
    assert_eq!(request.fields, asked.fields);
    let e = ggd
        .receive_fact(&service, &asked, gemeente.grams(), day("2026-03-02"))
        .unwrap_err();
    assert_refused(&e, "received once");

    let advice = ggd
        .record_executogram_referring(
            &service,
            ADVICE,
            &object_map(json!({"bsn": "999990019", "advies_positief": true})),
            Some(&request.id),
            day("2026-03-09"),
        )
        .unwrap();
    let answer = gemeente
        .receive_fact(&service, &advice, ggd.grams(), day("2026-03-09"))
        .unwrap()
        .unwrap();
    assert_eq!(answer.fact.as_deref(), Some("advies_ontvangen"));
    assert_eq!(answer.refers_to.as_deref(), Some(asked.id.as_str()));

    // A chronicle of the same cell that does not hold the request receives
    // the advice as an answer to nothing.
    let (mut elsewhere, _e) = municipality();
    apply(&service, &mut elsewhere, true);
    let unanswered = elsewhere
        .receive_fact(&service, &advice, ggd.grams(), day("2026-03-09"))
        .unwrap()
        .unwrap();
    assert_eq!(unanswered.refers_to, None);

    // A receipt that refers to a fact is a chronicle the cell opens again.
    let dir = cell_tempdir();
    write_identity(dir.path(), "name: gemeente_fictief\ncategory: college\n");
    Cell::restore(
        &regelrecht_cel::Disk,
        "gemeente_fictief",
        dir.path(),
        gemeente.grams().to_vec(),
    )
    .unwrap();
}

/// A fact that refers to the application is no decision on it; the decision
/// that grants the card gives an order of its own, on the decision.
#[test]
fn a_decision_ignores_the_facts_on_its_application_and_gives_its_own_order() {
    let service = service();
    let (mut gemeente, _dir) = municipality();
    let app = apply(&service, &mut gemeente, false);
    gemeente
        .run_system_orders(&service, &[], &mut Simulated, day("2026-03-02"))
        .unwrap();
    let decided = gemeente
        .decide(
            &service,
            &[],
            LAW,
            "1",
            &app.id,
            &Map::new(),
            &Map::new(),
            day("2026-03-16"),
        )
        .unwrap();
    let decision = &decided[0];
    assert_eq!(decision.refers_to.as_deref(), Some(app.id.as_str()));
    let open = gemeente.open_orders(&service, &[]).unwrap();
    assert_eq!(open.len(), 1, "{open:?}");
    assert_eq!(open[0].fact, ORDER_CARD);
    assert_eq!(open[0].refers_to, decision.id);
    assert_eq!(open[0].fields["besluit_datum"], json!("2026-03-16"));
    let run = gemeente
        .run_system_orders(&service, &[], &mut Simulated, day("2026-03-16"))
        .unwrap();
    assert_eq!(run.recorded.len(), 1);
    // The application stays decided once, by the decision alone.
    let e = gemeente
        .decide(
            &service,
            &[],
            LAW,
            "1",
            &app.id,
            &Map::new(),
            &Map::new(),
            day("2026-03-17"),
        )
        .unwrap_err();
    assert_refused(
        &e,
        &format!("already decided on, by chronolexogram '{}'", decision.id),
    );
}

/// Only an order that stands can be carried out, and what it derives comes
/// from its record.
#[test]
fn only_an_order_that_stands_is_carried_out() {
    let service = service();
    let (mut gemeente, _dir) = municipality();
    apply(&service, &mut gemeente, false);
    let examined = apply(&service, &mut gemeente, true);
    let order = Order {
        fact: ASK.to_string(),
        refers_to: examined.id.clone(),
        since: examined.recorded_on,
        fields: Map::new(),
        executor: Executor::Person,
    };
    let e = gemeente
        .carry_out(&service, &[], &order, &Map::new(), day("2026-03-02"))
        .unwrap_err();
    assert_refused(&e, "no order of");

    let open = gemeente.open_orders(&service, &[]).unwrap();
    assert_eq!(open.len(), 1, "{open:?}");
    let e = gemeente
        .carry_out(
            &service,
            &[],
            &open[0],
            &object_map(json!({"bsn": "999990027"})),
            day("2026-03-02"),
        )
        .unwrap_err();
    assert_refused(&e, "comes from the record the order is on");
}

#[test]
fn a_cell_receives_only_a_fact_of_another_cell_on_or_after_its_day() {
    let service = service();
    let (mut gemeente, _g) = municipality();
    let (mut ggd, _o) = examiner();
    let app = apply(&service, &mut gemeente, false);
    let asked = gemeente
        .run_system_orders(&service, &[], &mut Simulated, day("2026-03-02"))
        .unwrap()
        .recorded
        .remove(0);
    let e = ggd
        .receive_fact(&service, &app, gemeente.grams(), day("2026-03-02"))
        .unwrap_err();
    assert_refused(&e, "records no fact");
    let e = ggd
        .receive_fact(&service, &asked, &[], day("2026-03-02"))
        .unwrap_err();
    assert_refused(&e, "not found, as given, in the chronicle it came from");
    let mut altered = asked.clone();
    altered.fields.insert("bsn".to_string(), json!("999990020"));
    let e = ggd
        .receive_fact(&service, &altered, gemeente.grams(), day("2026-03-02"))
        .unwrap_err();
    assert_refused(&e, "not found, as given, in the chronicle it came from");
    let e = ggd
        .receive_fact(&service, &asked, gemeente.grams(), day("2026-03-01"))
        .unwrap_err();
    assert_refused(&e, "cannot be received on 2026-03-01");
    // The article requires no receipt of the request of another college.
    let (mut other, _d) = cell("gemeente_ander_fictief", "college", "");
    assert!(
        other
            .receive_fact(&service, &asked, gemeente.grams(), day("2026-03-02"))
            .unwrap()
            .is_none()
    );
}

#[test]
fn an_executor_names_a_fact() {
    let dir = cell_tempdir();
    std::fs::write(
        dir.path().join("cel.yaml"),
        "name: gemeente_fictief\nexecutors:\n  kaart_besteld: system\n",
    )
    .unwrap();
    let e = Cell::in_memory("gemeente_fictief", dir.path()).unwrap_err();
    assert!(e.to_string().contains("names no fact"), "{e}");
}

/// A hook on decisions of a legal character fires on a decision taken ex
/// officio too, which no application asks for.
#[test]
fn a_decision_taken_ex_officio_gives_its_order() {
    let service = service();
    let (mut gemeente, _dir) = municipality();
    let decided = gemeente
        .decide_ex_officio(
            &service,
            &[],
            LAW,
            "1",
            None,
            &object_map(json!({"bsn": "999990019", "ernstig_beperkt": true})),
            &Map::new(),
            day("2026-04-01"),
        )
        .unwrap();
    let open = gemeente.open_orders(&service, &[]).unwrap();
    assert_eq!(open.len(), 1, "{open:?}");
    assert_eq!(open[0].fact, ORDER_CARD);
    assert_eq!(open[0].refers_to, decided[0].id);
}

/// A system that succeeds and returns a value the fact does not hold.
struct Unexpected;

impl System for Unexpected {
    fn carry_out(&mut self, _order: &Order) -> Result<Map<String, Value>, String> {
        Ok(object_map(json!({"ordernummer": "A-1"})))
    }
}

/// A fact the cell cannot record with what the system returned leaves its
/// order open, and the run goes on.
#[test]
fn an_order_whose_fact_cannot_be_recorded_stays_open() {
    let service = service();
    let (mut gemeente, _dir) = municipality();
    apply(&service, &mut gemeente, false);
    let run = gemeente
        .run_system_orders(&service, &[], &mut Unexpected, day("2026-03-02"))
        .unwrap();
    assert!(run.recorded.is_empty());
    assert!(run.failed.is_empty(), "{:?}", run.failed);
    assert_eq!(run.unrecorded.len(), 1, "{:?}", run.unrecorded);
    let (order, supplied, why) = &run.unrecorded[0];
    assert_eq!(order.fact, ASK);
    assert_eq!(supplied["ordernummer"], json!("A-1"));
    assert!(why.contains("ordernummer"), "{why}");
    assert_eq!(gemeente.open_orders(&service, &[]).unwrap().len(), 1);
}

/// Each fact of a cell is received once, and two facts of one cell are two
/// receipts.
#[test]
fn a_cell_receives_each_fact_of_another_cell() {
    let service = service();
    let (mut gemeente, _g) = municipality();
    let (mut ggd, _o) = examiner();
    apply(&service, &mut gemeente, false);
    apply(&service, &mut gemeente, false);
    let run = gemeente
        .run_system_orders(&service, &[], &mut Simulated, day("2026-03-02"))
        .unwrap();
    assert_eq!(run.recorded.len(), 2);
    for asked in &run.recorded {
        ggd.receive_fact(&service, asked, gemeente.grams(), day("2026-03-02"))
            .unwrap()
            .unwrap();
    }
    assert_eq!(ggd.grams().len(), 2);
}

/// The day the stage of an application requires is the day the cell
/// records it; the applicant does not supply it.
#[test]
fn an_application_does_not_supply_the_day_its_stage_requires() {
    let service = service();
    let (mut gemeente, _dir) = municipality();
    let e = gemeente
        .record_submission(
            &service,
            &[],
            LAW,
            "1",
            None,
            &object_map(json!({
                "bsn": "999990019",
                "ernstig_beperkt": true,
                "eerder_onderzocht": false,
                "aanvraag_datum": "2026-01-01",
            })),
            day("2026-03-02"),
        )
        .unwrap_err();
    assert!(e.to_string().contains("aanvraag_datum"), "{e}");
}
