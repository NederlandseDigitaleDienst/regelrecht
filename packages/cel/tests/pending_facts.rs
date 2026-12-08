//! An article that fires as a hook requires a fact `when` a boolean output
//! is true (`requires[].when`, schema v0.8.26, RFC-060): something must now
//! be done, and the fact is recorded once it is. The cell derives the
//! pending facts from its chronicle; whoever does the work records the fact,
//! referring to the record the hook fired on. A pending fact lapses when that
//! record, or the record it rests on, is revoked.
//!
//! The fixture is a small fictional rulework: an application for a card, a
//! revocation of the card, and a policy that asks an examining body for
//! advice when an application comes in and sends the card to the printer
//! once a decision grants it.

// Test helpers outside a `#[test]` fn may unwrap and panic too; that is how
// a failing fixture reports itself.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{assert_refused, cell_tempdir, object_map, service_of, write_identity};

use chrono::NaiveDate;
use regelrecht_cel::{
    Cell, EXECUTOGRAM, Executor, Gram, PendingFact, RecordedBy, Reference, Simulated, System,
};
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

/// Article 9 asks the examining body for advice when an application comes
/// in, unless the applicant was examined before; article 7 sends the card to
/// the printer when a decision of article 1 grants it, and article 8 informs the printer
/// when a decision of article 2 withdraws one.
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
    text: Trekt het college een kaart in, dan licht het de drukker in.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to:
            legal_character: BESCHIKKING
            stage: BESLUIT
            basis: 'wet_kaart_fictief#2'
      requires:
        - fact: drukker_ingelicht
          parameters: [besluit_datum]
          competent_authority: {name: college, type: CATEGORY}
          when: $drukker_inlichten
      execution:
        parameters:
          - {name: besluit_datum, type: date}
          - {name: ingetrokken, type: boolean}
        output:
          - {name: drukker_inlichten, type: boolean}
        actions:
          - {output: drukker_inlichten, value: $ingetrokken}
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
          when: $advies_vragen
        - fact: advies_ontvangen
          parameters: [bsn, advies_positief]
          competent_authority: {name: college, type: CATEGORY}
      execution:
        parameters:
          - {name: bsn, type: string}
          - {name: aanvraag_datum, type: date}
          - {name: eerder_onderzocht, type: boolean}
          - {name: advies_positief, type: boolean}
        output:
          - {name: advies_vragen, type: boolean}
        actions:
          - output: advies_vragen
            value: {operation: NOT, value: $eerder_onderzocht}
"#;

const LAW: &str = "wet_kaart_fictief";
const ASK: &str = "beleid_kaart_fictief#9#advies_gevraagd";
const PRINT_CARD: &str = "beleid_kaart_fictief#7#kaart_besteld";
const INFORM: &str = "beleid_kaart_fictief#8#drukker_ingelicht";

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

/// The municipality, which gives asking for advice and sending the card to
/// the printer to a system.
fn municipality() -> (Cell, tempfile::TempDir) {
    cell(
        "gemeente_fictief",
        "college",
        &format!("executors:\n  '{ASK}': system\n  '{PRINT_CARD}': system\n"),
    )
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

/// A system that says no to all work.
struct Refusing;

impl System for Refusing {
    fn do_work(&mut self, _pending: &PendingFact) -> Result<Map<String, Value>, String> {
        Err("the coupling is down".to_string())
    }
}

#[test]
fn a_fact_is_pending_while_its_condition_holds() {
    let service = service();
    let (mut gemeente, _dir) = municipality();
    let app = apply(&service, &mut gemeente, false);
    let found = gemeente.pending_facts(&service, &[]).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    let pending = &found[0];
    assert_eq!(pending.fact, ASK);
    assert_eq!(pending.refers_to, app.id);
    assert_eq!(pending.recorded_by, RecordedBy::Here(Executor::System));
    // The day of the record reaches the hook through the date its stage
    // requires; the application does not hold it as a field.
    assert_eq!(pending.fields["aanvraag_datum"], json!("2026-03-02"));
    assert_eq!(pending.fields["bsn"], json!("999990019"));
    assert!(!app.fields.contains_key("aanvraag_datum"), "{app:?}");

    let (mut other, _dir) = municipality();
    apply(&service, &mut other, true);
    assert!(other.pending_facts(&service, &[]).unwrap().is_empty());
}

#[test]
fn a_pending_fact_is_recorded_once_per_record() {
    let service = service();
    let (mut gemeente, _dir) = municipality();
    let app = apply(&service, &mut gemeente, false);
    let run = gemeente
        .record_system_facts(&service, &[], &mut Simulated, day("2026-03-02"))
        .unwrap();
    assert_eq!(run.recorded.len(), 1);
    assert!(run.failed.is_empty());
    let asked = &run.recorded[0];
    assert_eq!(asked.kind, EXECUTOGRAM);
    assert_eq!(asked.fact.as_deref(), Some("advies_gevraagd"));
    assert_eq!(asked.refers_to.as_deref(), Some(app.id.as_str()));
    assert!(gemeente.pending_facts(&service, &[]).unwrap().is_empty());

    // The record's id keeps the fact from being recorded again.
    let again = gemeente
        .record_system_facts(&service, &[], &mut Simulated, day("2026-03-03"))
        .unwrap();
    assert!(again.recorded.is_empty());
    let done = PendingFact {
        fact: ASK.to_string(),
        refers_to: app.id.clone(),
        since: app.recorded_on,
        fields: Map::new(),
        recorded_by: RecordedBy::Here(Executor::System),
    };
    let e = gemeente
        .record_pending_fact(&service, &[], &done, &Map::new(), day("2026-03-03"))
        .unwrap_err();
    assert_refused(&e, "is recorded already");

    // A second application is a second record, with a pending fact of its own.
    let second = apply(&service, &mut gemeente, false);
    let found = gemeente.pending_facts(&service, &[]).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].refers_to, second.id);
}

#[test]
fn a_pending_fact_whose_system_fails_stays_pending() {
    let service = service();
    let (mut gemeente, _dir) = municipality();
    apply(&service, &mut gemeente, false);
    let run = gemeente
        .record_system_facts(&service, &[], &mut Refusing, day("2026-03-02"))
        .unwrap();
    assert!(run.recorded.is_empty());
    assert_eq!(run.failed.len(), 1);
    assert_eq!(run.failed[0].1, "the coupling is down");
    assert_eq!(gemeente.pending_facts(&service, &[]).unwrap().len(), 1);
}

#[test]
fn a_pending_fact_for_a_person_waits_for_that_person() {
    let service = service();
    let (mut gemeente, _dir) = cell("gemeente_fictief", "college", "");
    apply(&service, &mut gemeente, false);
    let run = gemeente
        .record_system_facts(&service, &[], &mut Simulated, day("2026-03-02"))
        .unwrap();
    assert!(run.recorded.is_empty());
    let found = gemeente.pending_facts(&service, &[]).unwrap();
    assert_eq!(found[0].recorded_by, RecordedBy::Here(Executor::Person));
    gemeente
        .record_pending_fact(&service, &[], &found[0], &Map::new(), day("2026-03-04"))
        .unwrap();
    assert!(gemeente.pending_facts(&service, &[]).unwrap().is_empty());
}

/// A fact that refers to the application is no decision on it; the decision
/// that grants the card requires a fact of its own, on the decision.
#[test]
fn a_decision_ignores_the_facts_on_its_application_and_requires_its_own() {
    let service = service();
    let (mut gemeente, _dir) = municipality();
    let app = apply(&service, &mut gemeente, false);
    gemeente
        .record_system_facts(&service, &[], &mut Simulated, day("2026-03-02"))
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
    let found = gemeente.pending_facts(&service, &[]).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].fact, PRINT_CARD);
    assert_eq!(found[0].refers_to, decision.id);
    assert_eq!(found[0].fields["besluit_datum"], json!("2026-03-16"));
    let run = gemeente
        .record_system_facts(&service, &[], &mut Simulated, day("2026-03-16"))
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

/// Only a pending fact can be recorded this way, and what it derives comes
/// from its record.
#[test]
fn only_a_pending_fact_is_recorded() {
    let service = service();
    let (mut gemeente, _dir) = municipality();
    apply(&service, &mut gemeente, false);
    let examined = apply(&service, &mut gemeente, true);
    let not_required = PendingFact {
        fact: ASK.to_string(),
        refers_to: examined.id.clone(),
        since: examined.recorded_on,
        fields: Map::new(),
        recorded_by: RecordedBy::Here(Executor::Person),
    };
    let e = gemeente
        .record_pending_fact(&service, &[], &not_required, &Map::new(), day("2026-03-02"))
        .unwrap_err();
    assert_refused(&e, "does not require");

    let found = gemeente.pending_facts(&service, &[]).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    let e = gemeente
        .record_pending_fact(
            &service,
            &[],
            &found[0],
            &object_map(json!({"bsn": "999990027"})),
            day("2026-03-02"),
        )
        .unwrap_err();
    assert_refused(&e, "comes from the record it refers to");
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
fn a_decision_taken_ex_officio_requires_its_fact() {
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
    let found = gemeente.pending_facts(&service, &[]).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].fact, PRINT_CARD);
    assert_eq!(found[0].refers_to, decided[0].id);
}

/// A system that succeeds and returns a value the fact does not hold.
struct Unexpected;

impl System for Unexpected {
    fn do_work(&mut self, _pending: &PendingFact) -> Result<Map<String, Value>, String> {
        Ok(object_map(json!({"afdruknummer": "A-1"})))
    }
}

/// A fact the cell cannot record with what the system returned stays
/// pending, and the run goes on.
#[test]
fn a_pending_fact_the_cell_cannot_record_stays_pending() {
    let service = service();
    let (mut gemeente, _dir) = municipality();
    apply(&service, &mut gemeente, false);
    let run = gemeente
        .record_system_facts(&service, &[], &mut Unexpected, day("2026-03-02"))
        .unwrap();
    assert!(run.recorded.is_empty());
    assert!(run.failed.is_empty(), "{:?}", run.failed);
    assert_eq!(run.unrecorded.len(), 1, "{:?}", run.unrecorded);
    let (pending, supplied, why) = &run.unrecorded[0];
    assert_eq!(pending.fact, ASK);
    assert_eq!(supplied["afdruknummer"], json!("A-1"));
    assert!(why.contains("afdruknummer"), "{why}");
    assert_eq!(gemeente.pending_facts(&service, &[]).unwrap().len(), 1);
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
    assert_refused(&e, "the law does not ask 'aanvraag_datum' in the AANVRAAG");
}

/// Decide on `app` under article 1 on `on`: the decision.
fn grant(service: &LawExecutionService, cell: &mut Cell, app: &Gram, on: &str) -> Gram {
    cell.decide(
        service,
        &[],
        LAW,
        "1",
        &app.id,
        &Map::new(),
        &Map::new(),
        day(on),
    )
    .unwrap()
    .remove(0)
}

/// A pending fact lapses when the record it is on is revoked, and when the
/// record that record rests on is: the card is not sent to the printer for a
/// decision that was revoked, and no advice is asked on an application about
/// it. The withdrawal rests on the decision it revokes itself, and keeps its
/// own pending fact.
#[test]
fn a_pending_fact_lapses_when_its_record_is_revoked() {
    let service = service();
    let (mut gemeente, _dir) = municipality();
    let app = apply(&service, &mut gemeente, true);
    let granted = grant(&service, &mut gemeente, &app, "2026-03-16");
    // A second application about the card, such as for a duplicate.
    let about = gemeente
        .record_submission(
            &service,
            &[],
            LAW,
            "1",
            Some(Reference::Local(&granted.id)),
            &object_map(json!({
                "bsn": "999990019",
                "ernstig_beperkt": true,
                "eerder_onderzocht": false,
            })),
            day("2026-03-18"),
        )
        .unwrap();
    let found = |cell: &Cell| -> Vec<(String, String)> {
        cell.pending_facts(&service, &[])
            .unwrap()
            .into_iter()
            .map(|p| (p.fact, p.refers_to))
            .collect()
    };
    assert_eq!(
        found(&gemeente),
        [
            (PRINT_CARD.to_string(), granted.id.clone()),
            (ASK.to_string(), about.id),
        ]
    );

    let withdrawn = gemeente
        .decide_ex_officio(
            &service,
            &[],
            LAW,
            "2",
            Some(&granted.id),
            &object_map(json!({"ingetrokken_besluit": granted.id})),
            &Map::new(),
            day("2026-03-20"),
        )
        .unwrap()
        .remove(0);
    assert_eq!(
        found(&gemeente),
        [(INFORM.to_string(), withdrawn.id.clone())]
    );

    // A second withdrawal of the same decision keeps the first one's pending
    // fact.
    let again = gemeente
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
        .unwrap()
        .remove(0);
    assert_eq!(
        found(&gemeente),
        [
            (INFORM.to_string(), withdrawn.id),
            (INFORM.to_string(), again.id),
        ]
    );
}

/// The hook runs again under the corpus as it is now, not under the version
/// the record was taken under: a corrected version in force on the day of
/// the record changes which facts are pending. RFC-060 keeps this as an open
/// point; this test pins the current behaviour.
#[test]
fn a_pending_fact_follows_the_version_in_force_now() {
    let service = service();
    let (mut gemeente, _dir) = municipality();
    apply(&service, &mut gemeente, false);
    assert_eq!(gemeente.pending_facts(&service, &[]).unwrap().len(), 1);

    let corrected = POLICY.replace(
        "value: {operation: NOT, value: $eerder_onderzocht}",
        "value: false",
    );
    assert_ne!(corrected, POLICY);
    let now = service_of(&[GENERAL_LAW, CARD_LAW, &corrected]);
    assert!(gemeente.pending_facts(&now, &[]).unwrap().is_empty());
}
