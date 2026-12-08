//! A hook on a recorded fact (`applies_to.fact`, schema v0.8.27, RFC-061),
//! under two small fictional regelwerken: the policy of a municipality and
//! the protocol of an examining body that keeps a cell of its own.
//!
//! In the municipality's own chronicle a fact follows on a fact: the card
//! ordered for a decision is received from the printer. Across the cell
//! boundary the request for advice goes to the examining body as a copy,
//! which records its receipt; on that receipt the advice is pending there,
//! and the advice comes back as a copy whose receipt refers to the request.

// Test helpers outside a `#[test]` fn may unwrap and panic too; that is how
// a failing fixture reports itself.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{assert_refused, cell_tempdir, object_map, service_of, write_identity};

use chrono::NaiveDate;
use regelrecht_cel::{Cell, Disk, EXECUTOGRAM, Executor, Gram, Received, Simulated};
use regelrecht_engine::LawExecutionService;
use serde_json::{Map, json};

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
articles: []
"#;

/// Article 1 establishes an application for a card and decides on it;
/// article 2 revokes a decision that granted one.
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
  - number: '2'
    text: Het college kan een verstrekte kaart intrekken.
    machine_readable:
      execution:
        produces:
          - type: BESCHIKKING
            effects:
              - revokes: ingetrokken_besluit
        parameters:
          - {name: ingetrokken_besluit, type: string}
        output:
          - {name: ingetrokken, type: boolean}
        actions:
          - {output: ingetrokken, value: true}
"#;

/// The municipality's policy. Article 7 orders the card when a decision
/// grants it; article 8 hooks on that order and requires the receipt of the
/// printed card, article 10 on that receipt and requires handing it out.
/// Article 9 asks the examining body for advice on an application;
/// article 11 hooks on the advice the examining body gives and requires its
/// receipt. Article 12 declares the withdrawal of a request.
const POLICY: &str = r#"
$id: beleid_kaart_fictief
regulatory_layer: UITVOERINGSBELEID
publication_date: '2026-01-01'
valid_from: '2026-01-01'
url: https://example.org/beleid
articles:
  - number: '7'
    text: Verstrekt het college een kaart, dan bestelt het haar bij de drukker.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to:
            legal_character: BESCHIKKING
            stage: BESLUIT
            basis: 'wet_kaart_fictief#1'
      requires:
        - fact: kaart_besteld
          parameters: [besluit_datum]
          competent_authority: {name: college, type: CATEGORY}
          when: $kaart_bestellen
      execution:
        parameters:
          - {name: besluit_datum, type: date}
          - {name: kaart_verstrekt, type: boolean}
        output:
          - {name: kaart_bestellen, type: boolean}
        actions:
          - {output: kaart_bestellen, value: $kaart_verstrekt}
  - number: '8'
    text: >-
      Heeft de drukker een bestelde kaart geleverd, dan legt het college de
      ontvangst vast en bevestigt de drukker de levering.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to:
            fact: beleid_kaart_fictief#7#kaart_besteld
      requires:
        - fact: kaart_ontvangen
          parameters: [besluit_datum]
          competent_authority: {name: college, type: CATEGORY}
          when: $ontvangst_vastleggen
        - fact: levering_bevestigd
          parameters: [besluit_datum]
          competent_authority: {name: drukkerij, type: CATEGORY}
          when: $ontvangst_vastleggen
      execution:
        parameters:
          - {name: besluit_datum, type: date}
        output:
          - {name: ontvangst_vastleggen, type: boolean}
        actions:
          - {output: ontvangst_vastleggen, value: true}
  - number: '10'
    text: Is de gedrukte kaart ontvangen, dan reikt het college haar uit.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to:
            fact: beleid_kaart_fictief#8#kaart_ontvangen
      requires:
        - fact: kaart_uitgereikt
          parameters: [besluit_datum]
          competent_authority: {name: college, type: CATEGORY}
          when: $uitreiken
      execution:
        parameters:
          - {name: besluit_datum, type: date}
        output:
          - {name: uitreiken, type: boolean}
        actions:
          - {output: uitreiken, value: true}
  - number: '9'
    text: Komt een aanvraag binnen, dan vraagt het college de onderzoeksdienst om advies.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {submission: AANVRAAG, established_by: 'wet_kaart_fictief#1'}
      requires:
        - fact: advies_gevraagd
          parameters: [bsn, aanvraag_datum]
          competent_authority: {name: college, type: CATEGORY}
          when: $advies_vragen
      execution:
        parameters:
          - {name: bsn, type: string}
          - {name: aanvraag_datum, type: date}
        output:
          - {name: advies_vragen, type: boolean}
        actions:
          - {output: advies_vragen, value: true}
  - number: '11'
    text: Het college legt vast dat het het advies van de onderzoeksdienst heeft ontvangen.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to:
            fact: protocol_onderzoek_fictief#2#advies_uitgebracht
      requires:
        - fact: advies_ontvangen
          parameters: [bsn, advies_positief]
          competent_authority: {name: college, type: CATEGORY}
          when: $advies_aannemen
      execution:
        parameters:
          - {name: bsn, type: string}
          - {name: advies_positief, type: boolean}
        output:
          - {name: advies_aannemen, type: boolean}
        actions:
          - {output: advies_aannemen, value: true}
  - number: '13'
    text: Het college legt vast dat de onderzoeksdienst een verzoek heeft teruggestuurd.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to:
            fact: protocol_onderzoek_fictief#4#verzoek_teruggestuurd
      requires:
        - fact: verzoek_terug_ontvangen
          parameters: [bsn]
          competent_authority: {name: college, type: CATEGORY}
          when: $terug_vastleggen
      execution:
        parameters:
          - {name: bsn, type: string}
        output:
          - {name: terug_vastleggen, type: boolean}
        actions:
          - {output: terug_vastleggen, value: true}
  - number: '12'
    text: Het college kan een verzoek om advies intrekken.
    machine_readable:
      requires:
        - fact: verzoek_ingetrokken
          parameters: [bsn]
          competent_authority: {name: college, type: CATEGORY}
      execution:
        parameters:
          - {name: bsn, type: string}
"#;

/// The examining body's protocol. Article 1 records the receipt of a
/// request, article 2 requires the advice on a received request, and
/// article 3 records the receipt of a withdrawal, which revokes the receipt
/// of the request it concerns.
const PROTOCOL: &str = r#"
$id: protocol_onderzoek_fictief
regulatory_layer: UITVOERINGSBELEID
publication_date: '2026-01-01'
valid_from: '2026-01-01'
url: https://example.org/protocol
articles:
  - number: '1'
    text: De onderzoeksdienst legt vast dat zij een verzoek om advies heeft ontvangen.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to:
            fact: beleid_kaart_fictief#9#advies_gevraagd
      requires:
        - fact: verzoek_ontvangen
          parameters: [bsn, aanvraag_datum]
          competent_authority: {name: onderzoeksdienst, type: CATEGORY}
          when: $in_behandeling
      execution:
        parameters:
          - {name: bsn, type: string}
          - {name: aanvraag_datum, type: date}
        output:
          - {name: in_behandeling, type: boolean}
        actions:
          - {output: in_behandeling, value: true}
  - number: '2'
    text: Op een ontvangen verzoek brengt de onderzoeksdienst advies uit.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to:
            fact: protocol_onderzoek_fictief#1#verzoek_ontvangen
      requires:
        - fact: advies_uitgebracht
          parameters: [bsn, advies_positief]
          competent_authority: {name: onderzoeksdienst, type: CATEGORY}
          when: $advies_uitbrengen
      execution:
        parameters:
          - {name: bsn, type: string}
          - {name: advies_positief, type: boolean}
        output:
          - {name: advies_uitbrengen, type: boolean}
        actions:
          - {output: advies_uitbrengen, value: true}
  - number: '3'
    text: Trekt het college een verzoek in, dan vervalt de behandeling ervan.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to:
            fact: beleid_kaart_fictief#12#verzoek_ingetrokken
      requires:
        - fact: intrekking_ontvangen
          parameters: [bsn]
          competent_authority: {name: onderzoeksdienst, type: CATEGORY}
          when: $intrekking_vastleggen
          effects:
            - revokes: refers_to
      execution:
        parameters:
          - {name: bsn, type: string}
        output:
          - {name: intrekking_vastleggen, type: boolean}
        actions:
          - {output: intrekking_vastleggen, value: true}
  - number: '4'
    text: De onderzoeksdienst kan een ontvangen verzoek terugsturen, waarmee de behandeling vervalt.
    machine_readable:
      requires:
        - fact: verzoek_teruggestuurd
          parameters: [bsn]
          competent_authority: {name: onderzoeksdienst, type: CATEGORY}
          effects:
            - revokes: refers_to
      execution:
        parameters:
          - {name: bsn, type: string}
"#;

const LAW: &str = "wet_kaart_fictief";
const ORDER: &str = "beleid_kaart_fictief#7#kaart_besteld";
const CARD_RECEIVED: &str = "beleid_kaart_fictief#8#kaart_ontvangen";
const HAND_OUT: &str = "beleid_kaart_fictief#10#kaart_uitgereikt";
const ASK: &str = "beleid_kaart_fictief#9#advies_gevraagd";
const ADVICE_RECEIVED: &str = "beleid_kaart_fictief#11#advies_ontvangen";
const WITHDRAW: &str = "beleid_kaart_fictief#12#verzoek_ingetrokken";
const REQUEST_RECEIVED: &str = "protocol_onderzoek_fictief#1#verzoek_ontvangen";
const ADVICE: &str = "protocol_onderzoek_fictief#2#advies_uitgebracht";
const SEND_BACK: &str = "protocol_onderzoek_fictief#4#verzoek_teruggestuurd";

fn day(on: &str) -> NaiveDate {
    common::day(on)
}

fn service() -> LawExecutionService {
    service_of(&[GENERAL_LAW, CARD_LAW, POLICY, PROTOCOL])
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

/// The municipality, which gives ordering the card and asking for advice to
/// a system.
fn municipality() -> (Cell, tempfile::TempDir) {
    cell(
        "gemeente_fictief",
        "college",
        &format!("executors:\n  '{ORDER}': system\n  '{ASK}': system\n"),
    )
}

fn examining_body(actor: &str) -> (Cell, tempfile::TempDir) {
    cell(actor, "onderzoeksdienst", "")
}

fn apply(service: &LawExecutionService, cell: &mut Cell) -> Gram {
    cell.record_submission(
        service,
        &[],
        LAW,
        "1",
        None,
        &object_map(json!({"bsn": "999990019", "ernstig_beperkt": true})),
        day("2026-03-02"),
    )
    .unwrap()
}

fn grant(service: &LawExecutionService, cell: &mut Cell, app: &Gram) -> Gram {
    cell.decide(
        service,
        &[],
        LAW,
        "1",
        &app.id,
        &Map::new(),
        &Map::new(),
        day("2026-03-16"),
    )
    .unwrap()
    .remove(0)
}

/// The pending facts of `cell`, as `(fact, refers_to)`.
fn pending(service: &LawExecutionService, cell: &Cell, sphere: &[&Cell]) -> Vec<(String, String)> {
    cell.pending_facts(service, sphere)
        .unwrap()
        .into_iter()
        .map(|p| (p.fact, p.refers_to))
        .collect()
}

/// Record every pending fact of `cell` by hand, as a person would, with
/// `supplied` for what the facts cannot derive.
fn record_all(
    service: &LawExecutionService,
    cell: &mut Cell,
    supplied: &Map<String, serde_json::Value>,
    on: &str,
) -> Vec<Gram> {
    let found = cell.pending_facts(service, &[]).unwrap();
    found
        .iter()
        .map(|p| {
            cell.record_pending_fact(service, &[], p, supplied, day(on))
                .unwrap()
        })
        .collect()
}

/// A fact follows on a fact in one chronicle: the order of the card makes
/// its receipt pending, and the receipt makes handing it out pending, each
/// referring to the fact before it and taking its values by name. The
/// printer's confirmation, which the same article requires of another
/// authority, is not pending here.
#[test]
fn a_hook_on_a_fact_of_the_own_cell_makes_the_next_fact_pending() {
    let service = service();
    let (mut gemeente, _dir) = municipality();
    let app = apply(&service, &mut gemeente);
    gemeente
        .record_system_facts(&service, &[], &mut Simulated, day("2026-03-02"))
        .unwrap();
    let granted = grant(&service, &mut gemeente, &app);
    let run = gemeente
        .record_system_facts(&service, &[], &mut Simulated, day("2026-03-16"))
        .unwrap();
    let ordered = run
        .recorded
        .iter()
        .find(|g| g.fact.as_deref() == Some("kaart_besteld"))
        .unwrap()
        .clone();
    assert_eq!(ordered.refers_to.as_deref(), Some(granted.id.as_str()));

    let found = gemeente.pending_facts(&service, &[]).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].fact, CARD_RECEIVED);
    assert_eq!(found[0].refers_to, ordered.id);
    assert_eq!(found[0].executor, Executor::Person);
    assert_eq!(found[0].fields["besluit_datum"], json!("2026-03-16"));

    let received = record_all(&service, &mut gemeente, &Map::new(), "2026-03-20");
    assert_eq!(
        pending(&service, &gemeente, &[]),
        [(HAND_OUT.to_string(), received[0].id.clone())]
    );
    record_all(&service, &mut gemeente, &Map::new(), "2026-03-23");
    assert!(pending(&service, &gemeente, &[]).is_empty());
}

/// Each fact follows once per record: recording the receipt twice for one
/// order is refused, as for any pending fact.
#[test]
fn a_fact_on_a_fact_is_recorded_once_per_record() {
    let service = service();
    let (mut gemeente, _dir) = municipality();
    let app = apply(&service, &mut gemeente);
    grant(&service, &mut gemeente, &app);
    gemeente
        .record_system_facts(&service, &[], &mut Simulated, day("2026-03-16"))
        .unwrap();
    let found = gemeente.pending_facts(&service, &[]).unwrap();
    let receipt = found.iter().find(|p| p.fact == CARD_RECEIVED).unwrap();
    gemeente
        .record_pending_fact(&service, &[], receipt, &Map::new(), day("2026-03-20"))
        .unwrap();
    let e = gemeente
        .record_pending_fact(&service, &[], receipt, &Map::new(), day("2026-03-21"))
        .unwrap_err();
    assert_refused(&e, "is recorded already");
}

/// Revoking the decision makes every fact that rests on it lapse, at any
/// depth of the `refers_to` chain: the card is not handed out for a
/// decision that was withdrawn.
#[test]
fn a_fact_on_a_fact_lapses_with_the_decision_it_rests_on() {
    let service = service();
    let (mut gemeente, _dir) = municipality();
    let app = apply(&service, &mut gemeente);
    let granted = grant(&service, &mut gemeente, &app);
    gemeente
        .record_system_facts(&service, &[], &mut Simulated, day("2026-03-16"))
        .unwrap();
    record_all(&service, &mut gemeente, &Map::new(), "2026-03-20");
    assert!(
        pending(&service, &gemeente, &[])
            .iter()
            .any(|(fact, _)| fact == HAND_OUT)
    );

    gemeente
        .decide_ex_officio(
            &service,
            &[],
            LAW,
            "2",
            Some(&granted.id),
            &object_map(json!({"ingetrokken_besluit": granted.id})),
            &Map::new(),
            day("2026-03-21"),
        )
        .unwrap();
    assert!(
        !pending(&service, &gemeente, &[])
            .iter()
            .any(|(fact, _)| fact == HAND_OUT || fact == CARD_RECEIVED),
        "{:?}",
        pending(&service, &gemeente, &[])
    );
    // A revoked record is copied to no one either.
    let (ggd, _dir) = examining_body("onderzoeksdienst_fictief");
    let due = gemeente.copies_due(&service, &[&ggd]).unwrap();
    assert!(
        due.copies
            .iter()
            .all(|c| c.copy.gram.basis != "beleid_kaart_fictief#7")
    );
}

/// The request for advice goes as a copy to the examining body, which
/// records its receipt at once, with `received`. On that receipt the advice
/// is pending there; the advice comes back as a copy, and its receipt in
/// the municipality refers to the request it answers.
#[test]
fn a_hook_on_a_fact_of_another_cell_goes_there_as_a_copy() {
    let service = service();
    let (mut gemeente, _gdir) = municipality();
    let (mut ggd, _odir) = examining_body("onderzoeksdienst_fictief");
    let app = apply(&service, &mut gemeente);
    let run = gemeente
        .record_system_facts(&service, &[], &mut Simulated, day("2026-03-02"))
        .unwrap();
    let asked = run.recorded[0].clone();
    assert_eq!(asked.fact.as_deref(), Some("advies_gevraagd"));
    assert_eq!(asked.refers_to.as_deref(), Some(app.id.as_str()));
    // The receipt is the examining body's to record, not pending here.
    assert!(pending(&service, &gemeente, &[&ggd]).is_empty());

    let due = gemeente.copies_due(&service, &[&ggd]).unwrap();
    assert_eq!(due.copies.len(), 1, "{due:?}");
    assert!(due.without_cell.is_empty());
    let copy = &due.copies[0];
    assert_eq!(copy.to, "onderzoeksdienst_fictief");
    assert_eq!(copy.copy.gram.id, asked.id);
    assert_eq!(
        copy.copy.about,
        Some(Received {
            from: "gemeente_fictief".to_string(),
            id: app.id
        })
    );

    let received = ggd
        .receive(&service, &[], &copy.copy, day("2026-03-03"))
        .unwrap();
    assert_eq!(received.len(), 1);
    let receipt = &received[0];
    assert_eq!(receipt.kind, EXECUTOGRAM);
    assert_eq!(
        format!("{}#{}", receipt.basis, receipt.fact.as_deref().unwrap()),
        REQUEST_RECEIVED
    );
    assert_eq!(
        receipt.refers_to, None,
        "the first request answers nothing of its own"
    );
    assert_eq!(
        receipt.received,
        Some(Received {
            from: "gemeente_fictief".to_string(),
            id: asked.id.clone()
        })
    );
    assert_eq!(receipt.fields["bsn"], json!("999990019"));
    assert_eq!(receipt.fields["aanvraag_datum"], json!("2026-03-02"));

    // On the receipt, the advice is pending in the examining body's own
    // chronicle.
    assert_eq!(
        pending(&service, &ggd, &[]),
        [(ADVICE.to_string(), receipt.id.clone())]
    );
    let advice = record_all(
        &service,
        &mut ggd,
        &object_map(json!({"advies_positief": true})),
        "2026-03-09",
    )
    .remove(0);
    assert_eq!(advice.refers_to.as_deref(), Some(receipt.id.as_str()));

    let back = ggd.copies_due(&service, &[&gemeente]).unwrap();
    // The request's receipt has no hook of the municipality on it; only the
    // advice goes back.
    assert_eq!(back.copies.len(), 1, "{back:?}");
    assert_eq!(back.copies[0].to, "gemeente_fictief");
    assert_eq!(
        back.copies[0].copy.about,
        Some(Received {
            from: "gemeente_fictief".to_string(),
            id: asked.id.clone()
        })
    );
    let answered = gemeente
        .receive(&service, &[], &back.copies[0].copy, day("2026-03-10"))
        .unwrap()
        .remove(0);
    assert_eq!(
        format!("{}#{}", answered.basis, answered.fact.as_deref().unwrap()),
        ADVICE_RECEIVED
    );
    assert_eq!(answered.refers_to.as_deref(), Some(asked.id.as_str()));
    assert_eq!(answered.fields["advies_positief"], json!(true));

    // Both chronicles open again as written: a receipt may hold what it
    // received without referring to anything, and may refer to a fact.
    for (cell, dir) in [(&gemeente, _gdir.path()), (&ggd, _odir.path())] {
        let restored = Cell::restore(&Disk, cell.recording_actor(), dir, cell.grams().to_vec());
        assert!(restored.is_ok(), "{restored:?}");
    }
}

/// A copy is received once; a cell does not receive its own record; and a
/// decision does not come in this way.
#[test]
fn a_copy_of_a_fact_is_received_once() {
    let service = service();
    let (mut gemeente, _gdir) = municipality();
    let (mut ggd, _odir) = examining_body("onderzoeksdienst_fictief");
    apply(&service, &mut gemeente);
    gemeente
        .record_system_facts(&service, &[], &mut Simulated, day("2026-03-02"))
        .unwrap();
    let copy = gemeente
        .copies_due(&service, &[&ggd])
        .unwrap()
        .copies
        .remove(0)
        .copy;
    // Received on the day the fact was recorded.
    ggd.receive(&service, &[], &copy, day("2026-03-02"))
        .unwrap();
    assert!(ggd.has_received("gemeente_fictief", &copy.gram.id));
    // What a cell received is no longer due to it.
    let due = gemeente.copies_due(&service, &[&ggd]).unwrap();
    assert!(due.copies.is_empty(), "{due:?}");
    let e = ggd
        .receive(&service, &[], &copy, day("2026-03-04"))
        .unwrap_err();
    assert_refused(&e, "already received");

    let e = gemeente
        .receive(&service, &[], &copy, day("2026-03-04"))
        .unwrap_err();
    assert_refused(&e, "receives a fact another cell recorded");

    let (mut other, _dir) = examining_body("onderzoeksdienst_ander");
    let e = other
        .receive(&service, &[], &copy, day("2026-03-01"))
        .unwrap_err();
    assert_refused(&e, "cannot be received on");
}

/// One record goes to one cell: two cells of the authority that records the
/// receipt is an error, and none leaves the record for a person.
#[test]
fn a_copy_goes_to_exactly_one_competent_cell() {
    let service = service();
    let (mut gemeente, _gdir) = municipality();
    apply(&service, &mut gemeente);
    let asked = gemeente
        .record_system_facts(&service, &[], &mut Simulated, day("2026-03-02"))
        .unwrap()
        .recorded
        .remove(0);

    let due = gemeente.copies_due(&service, &[]).unwrap();
    assert!(due.copies.is_empty());
    assert_eq!(due.without_cell.len(), 1);
    assert_eq!(due.without_cell[0].record, asked.id);
    assert_eq!(due.without_cell[0].fact, REQUEST_RECEIVED);

    let (one, _odir) = examining_body("onderzoeksdienst_noord");
    let (two, _tdir) = examining_body("onderzoeksdienst_zuid");
    let e = gemeente.copies_due(&service, &[&one, &two]).unwrap_err();
    assert_refused(&e, "one record goes to one cell");
}

/// Nothing lapses across cells by itself. A withdrawal of the request is a
/// fact of the municipality; its copy reaches the examining body, whose
/// receipt refers to the receipt of the request and revokes it, so the
/// advice no longer pending there.
#[test]
fn a_withdrawal_across_cells_is_a_fact_of_its_own() {
    let service = service();
    let (mut gemeente, _gdir) = municipality();
    let (mut ggd, _odir) = examining_body("onderzoeksdienst_fictief");
    apply(&service, &mut gemeente);
    let asked = gemeente
        .record_system_facts(&service, &[], &mut Simulated, day("2026-03-02"))
        .unwrap()
        .recorded
        .remove(0);
    let copy = gemeente
        .copies_due(&service, &[&ggd])
        .unwrap()
        .copies
        .remove(0)
        .copy;
    let receipt = ggd
        .receive(&service, &[], &copy, day("2026-03-03"))
        .unwrap()
        .remove(0);
    assert_eq!(pending(&service, &ggd, &[]).len(), 1);

    let withdrawn = gemeente
        .record_executogram_referring(
            &service,
            WITHDRAW,
            &object_map(json!({"bsn": "999990019"})),
            Some(&asked.id),
            day("2026-03-05"),
        )
        .unwrap();
    let copies = gemeente.copies_due(&service, &[&ggd]).unwrap().copies;
    let copy = copies
        .iter()
        .find(|c| c.copy.gram.id == withdrawn.id)
        .unwrap();
    let lapse = ggd
        .receive(&service, &[], &copy.copy, day("2026-03-06"))
        .unwrap()
        .remove(0);
    assert_eq!(lapse.refers_to.as_deref(), Some(receipt.id.as_str()));
    assert!(pending(&service, &ggd, &[]).is_empty());
}

/// A copy of a fact is what `Cell::afschrift` gives for that fact, and a
/// copy of a decision does not come in through `receive`.
#[test]
fn a_copy_of_a_fact_is_an_afschrift_and_a_decision_is_not_received_this_way() {
    let service = service();
    let (mut gemeente, _gdir) = municipality();
    let (mut ggd, _odir) = examining_body("onderzoeksdienst_fictief");
    let app = apply(&service, &mut gemeente);
    let asked = gemeente
        .record_system_facts(&service, &[], &mut Simulated, day("2026-03-02"))
        .unwrap()
        .recorded
        .remove(0);
    let due = gemeente
        .copies_due(&service, &[&ggd])
        .unwrap()
        .copies
        .remove(0)
        .copy;
    let copy = gemeente.afschrift(&service, &[], &asked.id).unwrap();
    assert_eq!(copy, due);
    assert_eq!(copy.value["fields"]["bsn"], json!("999990019"));

    let granted = grant(&service, &mut gemeente, &app);
    let decision = gemeente.afschrift(&service, &[], &granted.id).unwrap();
    let e = ggd
        .receive(&service, &[], &decision, day("2026-03-17"))
        .unwrap_err();
    assert_refused(&e, "a cell receives a fact of another cell this way");
}

/// A withdrawal that arrives before the request it withdraws would revoke
/// nothing; it is refused, and received once the request is.
#[test]
fn a_receipt_with_effects_waits_for_the_record_it_answers() {
    let service = service();
    let (mut gemeente, _gdir) = municipality();
    let (mut ggd, _odir) = examining_body("onderzoeksdienst_fictief");
    apply(&service, &mut gemeente);
    let asked = gemeente
        .record_system_facts(&service, &[], &mut Simulated, day("2026-03-02"))
        .unwrap()
        .recorded
        .remove(0);
    let withdrawn = gemeente
        .record_executogram_referring(
            &service,
            WITHDRAW,
            &object_map(json!({"bsn": "999990019"})),
            Some(&asked.id),
            day("2026-03-05"),
        )
        .unwrap();
    // Not offered while the request has not reached the examining body, and
    // refused when delivered anyway.
    let copies = gemeente.copies_due(&service, &[&ggd]).unwrap().copies;
    assert_eq!(copies.len(), 1, "{copies:?}");
    assert_eq!(copies[0].copy.gram.id, asked.id);
    let early = gemeente.afschrift(&service, &[], &withdrawn.id).unwrap();
    let e = ggd
        .receive(&service, &[], &early, day("2026-03-06"))
        .unwrap_err();
    assert_refused(&e, "receive the copy of that record first");
    assert!(ggd.grams().is_empty());

    let receipt = ggd
        .receive(&service, &[], &copies[0].copy, day("2026-03-06"))
        .unwrap()
        .remove(0);
    let copies = gemeente.copies_due(&service, &[&ggd]).unwrap().copies;
    let late = copies
        .iter()
        .find(|c| c.copy.gram.id == withdrawn.id)
        .unwrap();
    let lapse = ggd
        .receive(&service, &[], &late.copy, day("2026-03-06"))
        .unwrap()
        .remove(0);
    assert_eq!(lapse.refers_to.as_deref(), Some(receipt.id.as_str()));
    assert!(pending(&service, &ggd, &[]).is_empty());
}

/// A withdrawal that revokes the request at the source goes only to a cell
/// that received the request: a cell that never got it has nothing to
/// withdraw, and the request's own copy lapsed with it.
#[test]
fn a_withdrawal_that_revokes_at_the_source_goes_only_where_the_request_went() {
    let policy = POLICY.replace(
        "        - fact: verzoek_ingetrokken\n          parameters: [bsn]\n          competent_authority: {name: college, type: CATEGORY}\n",
        "        - fact: verzoek_ingetrokken\n          parameters: [bsn]\n          competent_authority: {name: college, type: CATEGORY}\n          effects:\n            - revokes: refers_to\n",
    );
    assert_ne!(policy, POLICY);
    let service = service_of(&[GENERAL_LAW, CARD_LAW, &policy, PROTOCOL]);
    let withdraw = |gemeente: &mut Cell, asked: &Gram| {
        gemeente
            .record_executogram_referring(
                &service,
                WITHDRAW,
                &object_map(json!({"bsn": "999990019"})),
                Some(&asked.id),
                day("2026-03-05"),
            )
            .unwrap()
    };
    let ask = |gemeente: &mut Cell| {
        apply(&service, gemeente);
        gemeente
            .record_system_facts(&service, &[], &mut Simulated, day("2026-03-02"))
            .unwrap()
            .recorded
            .remove(0)
    };

    // Never sent: nothing goes out.
    let (mut gemeente, _gdir) = municipality();
    let (ggd, _odir) = examining_body("onderzoeksdienst_fictief");
    let asked = ask(&mut gemeente);
    withdraw(&mut gemeente, &asked);
    let due = gemeente.copies_due(&service, &[&ggd]).unwrap();
    assert!(due.copies.is_empty(), "{due:?}");

    // Sent and received: the withdrawal follows, and revokes the receipt.
    let (mut gemeente, _gdir) = municipality();
    let (mut ggd, _odir) = examining_body("onderzoeksdienst_fictief");
    let asked = ask(&mut gemeente);
    let copy = gemeente
        .copies_due(&service, &[&ggd])
        .unwrap()
        .copies
        .remove(0)
        .copy;
    ggd.receive(&service, &[], &copy, day("2026-03-03"))
        .unwrap();
    let withdrawn = withdraw(&mut gemeente, &asked);
    let due = gemeente.copies_due(&service, &[&ggd]).unwrap();
    assert_eq!(due.copies.len(), 1, "{due:?}");
    assert_eq!(due.copies[0].copy.gram.id, withdrawn.id);
    ggd.receive(&service, &[], &due.copies[0].copy, day("2026-03-06"))
        .unwrap();
    assert!(pending(&service, &ggd, &[]).is_empty());
}

/// A fact that revokes a receipt goes back to the cell the receipt came
/// from: that cell knows the record through its own request.
#[test]
fn a_fact_that_revokes_a_receipt_goes_to_the_cell_it_came_from() {
    let service = service();
    let (mut gemeente, _gdir) = municipality();
    let (mut ggd, _odir) = examining_body("onderzoeksdienst_fictief");
    apply(&service, &mut gemeente);
    let asked = gemeente
        .record_system_facts(&service, &[], &mut Simulated, day("2026-03-02"))
        .unwrap()
        .recorded
        .remove(0);
    let copy = gemeente
        .copies_due(&service, &[&ggd])
        .unwrap()
        .copies
        .remove(0)
        .copy;
    let receipt = ggd
        .receive(&service, &[], &copy, day("2026-03-03"))
        .unwrap()
        .remove(0);
    ggd.record_executogram_referring(
        &service,
        SEND_BACK,
        &object_map(json!({"bsn": "999990019"})),
        Some(&receipt.id),
        day("2026-03-04"),
    )
    .unwrap();
    assert!(pending(&service, &ggd, &[]).is_empty());
    let back = ggd.copies_due(&service, &[&gemeente]).unwrap();
    assert_eq!(back.copies.len(), 1, "{back:?}");
    let returned = gemeente
        .receive(&service, &[], &back.copies[0].copy, day("2026-03-05"))
        .unwrap()
        .remove(0);
    assert_eq!(returned.refers_to.as_deref(), Some(asked.id.as_str()));
}

/// A receipt that revokes what it refers to cannot be recorded for a copied
/// fact that refers to nothing: there is nothing to revoke. `copies_due`
/// does not offer it, and `receive` refuses it.
#[test]
fn a_receipt_with_effects_on_a_fact_about_nothing_is_refused() {
    let service = service();
    let (mut gemeente, _gdir) = municipality();
    let (mut ggd, _odir) = examining_body("onderzoeksdienst_fictief");
    let withdrawn = gemeente
        .record_executogram_referring(
            &service,
            WITHDRAW,
            &object_map(json!({"bsn": "999990019"})),
            None,
            day("2026-03-05"),
        )
        .unwrap();
    let due = gemeente.copies_due(&service, &[&ggd]).unwrap();
    assert!(due.copies.is_empty(), "{due:?}");
    let copy = gemeente.afschrift(&service, &[], &withdrawn.id).unwrap();
    assert_eq!(copy.about, None);
    let e = ggd
        .receive(&service, &[], &copy, day("2026-03-06"))
        .unwrap_err();
    assert_refused(&e, "the copied fact refers to no record");
}

/// The receiving cell runs its articles as in force on the day the fact was
/// recorded, as `copies_due` chose them, not on the day it receives it.
#[test]
fn a_copy_is_received_under_the_law_of_the_day_the_fact_was_recorded() {
    let later = PROTOCOL
        .replace("valid_from: '2026-01-01'", "valid_from: '2026-03-04'")
        .replace(
            "          - {output: in_behandeling, value: true}",
            "          - {output: in_behandeling, value: false}",
        );
    assert_ne!(later, PROTOCOL);
    let service = service_of(&[GENERAL_LAW, CARD_LAW, POLICY, PROTOCOL, &later]);
    let (mut gemeente, _gdir) = municipality();
    let (mut ggd, _odir) = examining_body("onderzoeksdienst_fictief");
    apply(&service, &mut gemeente);
    gemeente
        .record_system_facts(&service, &[], &mut Simulated, day("2026-03-02"))
        .unwrap();
    let copy = gemeente
        .copies_due(&service, &[&ggd])
        .unwrap()
        .copies
        .remove(0)
        .copy;
    let received = ggd
        .receive(&service, &[], &copy, day("2026-03-05"))
        .unwrap();
    assert_eq!(received.len(), 1, "{received:?}");
}
