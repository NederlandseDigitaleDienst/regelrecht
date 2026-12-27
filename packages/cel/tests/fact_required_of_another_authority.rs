//! A fact another authority establishes, required by an article that fires
//! as a hook (`requires[].when`, RFC-060), is pending at the cell of that
//! authority, not at the cell whose record requires it (RFC-061). The
//! requiring cell waits; the competent cell finds the fact among its
//! requests and records it, holding the record it answers as `received`.
//! The requiring cell reads that executogram in the competent cell's
//! chronicle, so the fact is no longer pending there either. The fact may be
//! declared elsewhere and required by reference
//! (`<regulation>#<article>#<fact>`), and a fact may wait for another fact of
//! its article (`after`).
//!
//! The fixture is a small fictional rulework: an application for a card and
//! its revocation, a regulation that declares an examination carried out by
//! an examining body, and a policy that asks for that examination when an
//! application comes in, has the card printed by a printing house once a
//! decision grants it, orders it and hands it out after the order.

// Test helpers outside a `#[test]` fn may unwrap and panic too; that is how
// a failing fixture reports itself.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{assert_refused, cell_tempdir, object_map, service_of, write_identity};

use chrono::NaiveDate;
use regelrecht_cel::{
    Awaited, Cell, Executor, Gram, PendingFact, Received, RecordedBy, Simulated, System,
};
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

/// Article 3 declares the examination: what it holds and who carries it
/// out. It says nothing about when it is needed.
const EXAMINATION_LAW: &str = r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.8.27/schema/v0.8.27/schema.json
$id: regeling_onderzoek_fictief
regulatory_layer: MINISTERIELE_REGELING
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '3'
    text: Het onderzoek wordt verricht door de onderzoeksdienst.
    machine_readable:
      requires:
        - fact: onderzoek_verricht
          parameters: [bsn, datum_onderzoek, verricht_door]
          competent_authority: {name: onderzoeksdienst, type: CATEGORY}
      execution:
        parameters:
          - {name: bsn, type: string}
          - {name: datum_onderzoek, type: date}
          - {name: verricht_door, type: string}
"#;

/// Article 9 asks for the examination of article 3 of the regulation when an
/// application comes in, unless the applicant was examined before, and
/// processes the outcome once the examination is recorded. Article
/// 6 has a granted card printed by the printing house; article 7 orders it
/// and hands it out after the order, both by the college itself.
const POLICY: &str = r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.8.27/schema/v0.8.27/schema.json
$id: beleid_kaart_fictief
regulatory_layer: UITVOERINGSBELEID
publication_date: '2026-01-01'
valid_from: '2026-01-01'
url: https://example.org/beleid
articles:
  - number: '6'
    text: Verstrekt het college een kaart, dan drukt de drukkerij haar.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to:
            legal_character: BESCHIKKING
            stage: BESLUIT
            basis: 'wet_kaart_fictief#1'
      requires:
        - fact: kaart_gedrukt
          parameters: [besluit_datum]
          competent_authority: {name: drukkerij, type: CATEGORY}
          when: $kaart_drukken
      execution:
        parameters:
          - {name: besluit_datum, type: date}
          - {name: kaart_verstrekt, type: boolean}
        output:
          - {name: kaart_drukken, type: boolean}
        actions:
          - {output: kaart_drukken, value: $kaart_verstrekt}
  - number: '7'
    text: >-
      Verstrekt het college een kaart, dan bestelt het haar en reikt het haar
      daarna uit.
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
          when: $kaart_verstrekt_op
        - fact: kaart_uitgereikt
          parameters: [besluit_datum]
          competent_authority: {name: college, type: CATEGORY}
          when: $kaart_verstrekt_op
          after: kaart_besteld
      execution:
        parameters:
          - {name: besluit_datum, type: date}
          - {name: kaart_verstrekt, type: boolean}
        output:
          - {name: kaart_verstrekt_op, type: boolean}
        actions:
          - {output: kaart_verstrekt_op, value: $kaart_verstrekt}
  - number: '9'
    text: >-
      Komt een aanvraag binnen, dan vraagt het college om een onderzoek,
      tenzij de aanvrager eerder is onderzocht.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {submission: AANVRAAG, established_by: 'wet_kaart_fictief#1'}
      requires:
        - fact: 'regeling_onderzoek_fictief#3#onderzoek_verricht'
          when: $onderzoek_vragen
        - fact: uitslag_verwerkt
          parameters: [bsn]
          competent_authority: {name: college, type: CATEGORY}
          when: $onderzoek_vragen
          after: 'regeling_onderzoek_fictief#3#onderzoek_verricht'
      execution:
        parameters:
          - {name: bsn, type: string}
          - {name: eerder_onderzocht, type: boolean}
        output:
          - {name: onderzoek_vragen, type: boolean}
        actions:
          - output: onderzoek_vragen
            value: {operation: NOT, value: $eerder_onderzocht}
"#;

const LAW: &str = "wet_kaart_fictief";
const EXAMINATION: &str = "regeling_onderzoek_fictief#3#onderzoek_verricht";
const PRINTED: &str = "beleid_kaart_fictief#6#kaart_gedrukt";
const ORDERED: &str = "beleid_kaart_fictief#7#kaart_besteld";
const HANDED_OUT: &str = "beleid_kaart_fictief#7#kaart_uitgereikt";
const PROCESSED: &str = "beleid_kaart_fictief#9#uitslag_verwerkt";
const MUNICIPALITY: &str = "gemeente_fictief";
const EXAMINERS: &str = "onderzoeksdienst_fictief";

fn day(on: &str) -> NaiveDate {
    common::day(on)
}

fn service() -> LawExecutionService {
    service_of(&[GENERAL_LAW, CARD_LAW, EXAMINATION_LAW, POLICY])
}

/// A cell `actor` of `category`, with `extra` in its identity, and the
/// directory that must outlive it.
fn cell(actor: &str, category: &str, extra: &str) -> (Cell, tempfile::TempDir) {
    let dir = cell_tempdir();
    write_identity(
        dir.path(),
        &format!("name: {actor}\ncategory: {category}\n{extra}"),
    );
    (Cell::in_memory(actor, dir.path()).unwrap(), dir)
}

/// The municipality, which gives the examination to a system: that the
/// examination is not its work, the law says, so the system never gets it.
fn municipality() -> (Cell, tempfile::TempDir) {
    cell(
        MUNICIPALITY,
        "college",
        &format!("executors:\n  '{EXAMINATION}': system\n"),
    )
}

fn examiners(actor: &str) -> (Cell, tempfile::TempDir) {
    cell(actor, "onderzoeksdienst", "")
}

fn apply(service: &LawExecutionService, cell: &mut Cell, examined_before: bool) -> Gram {
    cell.record_submission(
        service,
        &[],
        LAW,
        "1",
        None,
        &object_map(json!({
            "bsn": "999990019",
            "ernstig_beperkt": true,
            "eerder_onderzocht": examined_before,
        })),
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

/// What the examining body supplies: what the record of the municipality
/// does not hold.
fn report() -> Map<String, serde_json::Value> {
    object_map(json!({"datum_onderzoek": "2026-03-05", "verricht_door": "arts"}))
}

/// The fact of a reference is the declared one: its fields are those of the
/// declaration, its competent authority is the examining body, and at the
/// municipality it waits for that body's cell.
#[test]
fn fact_required_of_another_authority_waits_at_the_requiring_cell() {
    let service = service();
    let (mut gemeente, _g) = municipality();
    let (ggd, _o) = examiners(EXAMINERS);
    let app = apply(&service, &mut gemeente, false);

    let found = gemeente.pending_facts(&service, &[&ggd]).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    let pending = &found[0];
    assert_eq!(pending.fact, EXAMINATION);
    assert_eq!(pending.refers_to, app.id);
    assert_eq!(pending.fields, object_map(json!({"bsn": "999990019"})));
    assert_eq!(
        pending.recorded_by,
        RecordedBy::Elsewhere(Awaited {
            authority: "'onderzoeksdienst'".to_string(),
            cell: Some(EXAMINERS.to_string()),
        })
    );

    // The executor the municipality names does no work for it, and a
    // person there cannot record it.
    let run = gemeente
        .record_system_facts(&service, &[&ggd], &mut Simulated, day("2026-03-02"))
        .unwrap();
    assert!(run.recorded.is_empty(), "{:?}", run.recorded);
    let e = gemeente
        .record_pending_fact(&service, &[&ggd], pending, &report(), day("2026-03-02"))
        .unwrap_err();
    assert_refused(&e, "waits for it");

    // Without the examining body in the sphere the fact still waits, for a
    // cell nobody runs.
    let alone = gemeente.pending_facts(&service, &[]).unwrap();
    assert_eq!(
        alone[0].recorded_by,
        RecordedBy::Elsewhere(Awaited {
            authority: "'onderzoeksdienst'".to_string(),
            cell: None,
        })
    );
}

/// The competent cell finds the request among its work, records the fact
/// once, holding the record it answers, and the requiring cell no longer
/// waits for it.
#[test]
fn fact_required_of_another_authority_is_recorded_by_that_authority() {
    let service = service();
    let (mut gemeente, _g) = municipality();
    let (mut ggd, dir) = examiners(EXAMINERS);
    let app = apply(&service, &mut gemeente, false);
    // An applicant examined before asks for nothing.
    apply(&service, &mut gemeente, true);

    let due = ggd.requests_due(&service, &[&gemeente]).unwrap();
    assert_eq!(due.len(), 1, "{due:?}");
    let request = &due[0];
    assert_eq!(request.from, MUNICIPALITY);
    assert_eq!(request.pending.refers_to, app.id);

    let e = ggd
        .record_requested_fact(
            &service,
            &[&gemeente],
            request,
            &object_map(json!({"bsn": "999990027"})),
            day("2026-03-05"),
        )
        .unwrap_err();
    assert_refused(&e, "comes from the record it refers to");

    let recorded = ggd
        .record_requested_fact(
            &service,
            &[&gemeente],
            request,
            &report(),
            day("2026-03-05"),
        )
        .unwrap();
    assert_eq!(recorded.basis, "regeling_onderzoek_fictief#3");
    assert_eq!(recorded.fact.as_deref(), Some("onderzoek_verricht"));
    assert_eq!(recorded.refers_to, None);
    assert_eq!(
        recorded.received,
        Some(Received {
            from: MUNICIPALITY.to_string(),
            id: app.id.clone(),
            announced: None,
            decision: None,
        })
    );
    assert_eq!(recorded.fields["bsn"], json!("999990019"));
    assert_eq!(recorded.fields["verricht_door"], json!("arts"));

    // Fulfilled: no longer pending at the municipality, no longer due. The
    // fact that waits for it (`after`) is pending now, for the same record.
    let pending: Vec<(String, String)> = gemeente
        .pending_facts(&service, &[&ggd])
        .unwrap()
        .into_iter()
        .map(|p| (p.fact, p.refers_to))
        .collect();
    assert_eq!(pending, [(PROCESSED.to_string(), app.id)]);
    assert!(ggd.requests_due(&service, &[&gemeente]).unwrap().is_empty());

    // A fact recorded stays recorded when a second cell of the authority
    // joins the sphere.
    let (other, _x) = examiners("onderzoeksdienst_fictief_twee");
    let pending = gemeente.pending_facts(&service, &[&ggd, &other]).unwrap();
    assert_eq!(pending.len(), 1, "{pending:?}");
    assert_eq!(pending[0].fact, PROCESSED);

    // The same request is answered once.
    let e = ggd
        .record_requested_fact(
            &service,
            &[&gemeente],
            request,
            &report(),
            day("2026-03-06"),
        )
        .unwrap_err();
    assert_refused(&e, "is recorded already");
    assert_eq!(ggd.grams().len(), 1);

    // The chronicle opens again with an executogram that holds what it
    // received and refers to nothing of its own.
    let reopened = Cell::restore(
        &regelrecht_cel::Disk,
        EXAMINERS,
        dir.path(),
        ggd.grams().to_vec(),
    )
    .unwrap();
    assert_eq!(reopened.grams(), ggd.grams());
}

/// Only the cell the request is for records it, and only for a record that
/// requests it.
#[test]
fn fact_required_of_another_authority_is_due_only_where_requested() {
    let service = service();
    let (mut gemeente, _g) = municipality();
    let (mut ggd, _o) = examiners(EXAMINERS);
    let (mut printer, _p) = cell("drukkerij_fictief", "drukkerij", "");
    apply(&service, &mut gemeente, false);
    assert!(
        printer
            .requests_due(&service, &[&gemeente])
            .unwrap()
            .is_empty()
    );

    let request = ggd.requests_due(&service, &[&gemeente]).unwrap().remove(0);
    let e = printer
        .record_requested_fact(
            &service,
            &[&gemeente],
            &request,
            &report(),
            day("2026-03-05"),
        )
        .unwrap_err();
    assert_refused(&e, "does not request");

    let mut elsewhere = request.clone();
    elsewhere.pending.refers_to = "0190a5a0-0000-7000-8000-000000000000".to_string();
    let e = ggd
        .record_requested_fact(
            &service,
            &[&gemeente],
            &elsewhere,
            &report(),
            day("2026-03-05"),
        )
        .unwrap_err();
    assert_refused(&e, "does not request");
    assert!(ggd.grams().is_empty());
}

/// One cell records a fact: two cells of the authority it names make the
/// derivation fail, at both sides.
#[test]
fn fact_required_of_another_authority_names_one_competent_cell() {
    let service = service();
    let (mut gemeente, _g) = municipality();
    let (ggd, _o) = examiners(EXAMINERS);
    let (other, _x) = examiners("onderzoeksdienst_fictief_twee");
    apply(&service, &mut gemeente, false);

    let e = gemeente
        .pending_facts(&service, &[&ggd, &other])
        .unwrap_err();
    assert!(e.to_string().contains("one cell records it"), "{e}");
    let e = ggd
        .requests_due(&service, &[&gemeente, &other])
        .unwrap_err();
    assert!(e.to_string().contains("one cell records it"), "{e}");
}

/// A fact a decision requires of another authority lapses at both cells
/// when the decision is revoked before the fact is recorded; one recorded
/// before stays.
#[test]
fn fact_required_of_another_authority_lapses_with_its_record() {
    let service = service();
    let (mut gemeente, _g) = municipality();
    let (printer, _p) = cell("drukkerij_fictief", "drukkerij", "");
    let app = apply(&service, &mut gemeente, true);
    let granted = grant(&service, &mut gemeente, &app);

    let due = printer.requests_due(&service, &[&gemeente]).unwrap();
    assert_eq!(due.len(), 1, "{due:?}");
    assert_eq!(due[0].pending.fact, PRINTED);
    assert_eq!(due[0].pending.refers_to, granted.id);

    gemeente
        .decide_ex_officio(
            &service,
            &[],
            LAW,
            "2",
            Some(&granted.id),
            &object_map(json!({"ingetrokken_besluit": granted.id})),
            &Map::new(),
            day("2026-03-17"),
        )
        .unwrap();
    assert!(
        printer
            .requests_due(&service, &[&gemeente])
            .unwrap()
            .is_empty()
    );
    let left: Vec<String> = gemeente
        .pending_facts(&service, &[&printer])
        .unwrap()
        .into_iter()
        .map(|p| p.fact)
        .collect();
    assert!(!left.contains(&PRINTED.to_string()), "{left:?}");

    // A fact recorded before the revocation stays in the chronicle.
    let (mut gemeente, _g) = municipality();
    let (mut printer, _p) = cell("drukkerij_fictief", "drukkerij", "");
    let app = apply(&service, &mut gemeente, true);
    let granted = grant(&service, &mut gemeente, &app);
    let request = printer
        .requests_due(&service, &[&gemeente])
        .unwrap()
        .remove(0);
    let printed = printer
        .record_requested_fact(
            &service,
            &[&gemeente],
            &request,
            &Map::new(),
            day("2026-03-16"),
        )
        .unwrap();
    gemeente
        .decide_ex_officio(
            &service,
            &[],
            LAW,
            "2",
            Some(&granted.id),
            &object_map(json!({"ingetrokken_besluit": granted.id})),
            &Map::new(),
            day("2026-03-17"),
        )
        .unwrap();
    // The revocation does not bring the request back, and the printing
    // house's chronicle keeps what it recorded.
    assert!(
        printer
            .requests_due(&service, &[&gemeente])
            .unwrap()
            .is_empty()
    );
    assert!(printer.grams().iter().any(|g| g.id == printed.id));
}

/// A request is answered on or after the day of the record that requests
/// it, not before.
#[test]
fn fact_required_of_another_authority_is_not_recorded_before_its_record() {
    let service = service();
    let (mut gemeente, _g) = municipality();
    let (mut ggd, _o) = examiners(EXAMINERS);
    apply(&service, &mut gemeente, false);
    let request = ggd.requests_due(&service, &[&gemeente]).unwrap().remove(0);
    let e = ggd
        .record_requested_fact(
            &service,
            &[&gemeente],
            &request,
            &report(),
            day("2026-03-01"),
        )
        .unwrap_err();
    assert_refused(&e, "before it is required");
    assert!(ggd.grams().is_empty());
}

/// A chronicle that answers one request twice, or that answers its own
/// record as a request of another cell, does not open.
#[test]
fn fact_required_of_another_authority_is_answered_once_in_the_chronicle() {
    let service = service();
    let (mut gemeente, _g) = municipality();
    let (mut ggd, dir) = examiners(EXAMINERS);
    apply(&service, &mut gemeente, false);
    let request = ggd.requests_due(&service, &[&gemeente]).unwrap().remove(0);
    let answer = ggd
        .record_requested_fact(
            &service,
            &[&gemeente],
            &request,
            &report(),
            day("2026-03-05"),
        )
        .unwrap();
    // The copies take their place by position: their numbers are cleared,
    // as in a chronicle kept before records were numbered.
    let opens = |mut grams: Vec<Gram>| {
        grams.iter_mut().for_each(|g| g.sequence = 0);
        Cell::restore(&regelrecht_cel::Disk, EXAMINERS, dir.path(), grams)
    };

    let mut again = answer.clone();
    again.id = "0190a5a0-0000-7000-8000-00000000000a".to_string();
    let e = opens(vec![answer.clone(), again]).unwrap_err();
    assert!(e.to_string().contains("again"), "{e}");

    // Another fact for the same record is another answer, whether the
    // same article requires it or another article requires a fact of the
    // same name.
    let mut other_fact = answer.clone();
    other_fact.id = "0190a5a0-0000-7000-8000-00000000000c".to_string();
    other_fact.fact = Some("ander_feit".to_string());
    assert!(opens(vec![answer.clone(), other_fact]).is_ok());
    let mut other_article = answer.clone();
    other_article.id = "0190a5a0-0000-7000-8000-00000000000d".to_string();
    other_article.basis = "regeling_onderzoek_fictief#4".to_string();
    assert!(opens(vec![answer.clone(), other_article]).is_ok());

    let mut own = answer;
    own.received = Some(Received {
        from: EXAMINERS.to_string(),
        id: "0190a5a0-0000-7000-8000-00000000000b".to_string(),
        announced: None,
        decision: None,
    });
    let e = opens(vec![own]).unwrap_err();
    assert!(e.to_string().contains("its own record"), "{e}");
}

/// A fact recorded for one record does not let a fact with `after` go
/// ahead for another.
#[test]
fn fact_after_another_waits_for_it_on_the_same_record() {
    let service = service();
    let (mut gemeente, _g) = municipality();
    let (mut ggd, _o) = examiners(EXAMINERS);
    let first = apply(&service, &mut gemeente, false);
    let second = apply(&service, &mut gemeente, false);
    let request = ggd
        .requests_due(&service, &[&gemeente])
        .unwrap()
        .into_iter()
        .find(|r| r.pending.refers_to == first.id)
        .unwrap();
    ggd.record_requested_fact(
        &service,
        &[&gemeente],
        &request,
        &report(),
        day("2026-03-05"),
    )
    .unwrap();
    let pending: Vec<(String, String)> = gemeente
        .pending_facts(&service, &[&ggd])
        .unwrap()
        .into_iter()
        .map(|p| (p.fact, p.refers_to))
        .collect();
    assert_eq!(
        pending,
        [
            (PROCESSED.to_string(), first.id),
            (EXAMINATION.to_string(), second.id),
        ]
    );
}

/// A fact with `after` is required from the day the fact it names was
/// recorded, also when another cell recorded that fact after the record.
#[test]
fn fact_after_another_is_not_recorded_before_it() {
    let service = service();
    let (mut gemeente, _g) = municipality();
    let (mut ggd, _o) = examiners(EXAMINERS);
    apply(&service, &mut gemeente, false);
    let request = ggd.requests_due(&service, &[&gemeente]).unwrap().remove(0);
    ggd.record_requested_fact(
        &service,
        &[&gemeente],
        &request,
        &report(),
        day("2026-03-05"),
    )
    .unwrap();
    let processed = gemeente
        .pending_facts(&service, &[&ggd])
        .unwrap()
        .into_iter()
        .find(|p| p.fact == PROCESSED)
        .unwrap();
    assert_eq!(processed.since, day("2026-03-05"));
    let e = gemeente
        .record_pending_fact(
            &service,
            &[&ggd],
            &processed,
            &Map::new(),
            day("2026-03-03"),
        )
        .unwrap_err();
    assert_refused(&e, "before it is required");
    gemeente
        .record_pending_fact(
            &service,
            &[&ggd],
            &processed,
            &Map::new(),
            day("2026-03-05"),
        )
        .unwrap();
}

/// A system that counts the work it is given, and lets it succeed.
#[derive(Default)]
struct Counting(usize);

impl System for Counting {
    fn do_work(
        &mut self,
        _pending: &PendingFact,
    ) -> Result<Map<String, serde_json::Value>, String> {
        self.0 += 1;
        Ok(Map::new())
    }
}

/// A system is not given a fact with `after` before the day the fact it
/// names was recorded: it would do the work, and the cell could not record
/// it.
#[test]
fn fact_after_another_is_not_given_to_a_system_before_it() {
    let service = service();
    let (mut gemeente, _g) = cell(
        MUNICIPALITY,
        "college",
        &format!("executors:\n  '{EXAMINATION}': system\n  '{PROCESSED}': system\n"),
    );
    let (mut ggd, _o) = examiners(EXAMINERS);
    apply(&service, &mut gemeente, false);
    let request = ggd.requests_due(&service, &[&gemeente]).unwrap().remove(0);
    ggd.record_requested_fact(
        &service,
        &[&gemeente],
        &request,
        &report(),
        day("2026-03-05"),
    )
    .unwrap();
    let mut system = Counting::default();
    let early = gemeente
        .record_system_facts(&service, &[&ggd], &mut system, day("2026-03-03"))
        .unwrap();
    assert_eq!(system.0, 0);
    assert!(early.recorded.is_empty() && early.unrecorded.is_empty());
    let due = gemeente
        .record_system_facts(&service, &[&ggd], &mut system, day("2026-03-05"))
        .unwrap();
    assert_eq!(system.0, 1);
    assert_eq!(due.recorded.len(), 1);
}

/// A fact with `after` is pending only once the fact it names is recorded
/// for the same record: the card is handed out after it was ordered.
#[test]
fn fact_after_another_waits_for_it() {
    let service = service();
    let (mut gemeente, _g) = municipality();
    let (printer, _p) = cell("drukkerij_fictief", "drukkerij", "");
    let app = apply(&service, &mut gemeente, true);
    let granted = grant(&service, &mut gemeente, &app);
    let facts = |cell: &Cell| -> Vec<String> {
        cell.pending_facts(&service, &[&printer])
            .unwrap()
            .into_iter()
            .filter(|p| p.recorded_by == RecordedBy::Here(Executor::Person))
            .map(|p| p.fact)
            .collect()
    };
    assert_eq!(facts(&gemeente), [ORDERED]);

    let ordered = gemeente
        .pending_facts(&service, &[&printer])
        .unwrap()
        .into_iter()
        .find(|p| p.fact == ORDERED)
        .unwrap();
    gemeente
        .record_pending_fact(
            &service,
            &[&printer],
            &ordered,
            &Map::new(),
            day("2026-03-16"),
        )
        .unwrap();
    let handed_out = gemeente
        .pending_facts(&service, &[&printer])
        .unwrap()
        .into_iter()
        .find(|p| p.fact == HANDED_OUT)
        .unwrap();
    assert_eq!(handed_out.refers_to, granted.id);
    gemeente
        .record_pending_fact(
            &service,
            &[&printer],
            &handed_out,
            &Map::new(),
            day("2026-03-20"),
        )
        .unwrap();
    assert!(facts(&gemeente).is_empty());
}

/// From schema v0.10.0 the examination is a kind of act, and its regulation
/// says once who performs it (`by` on the kind, RFC-062).
const EXAMINATION_KIND_LAW: &str = r#"
$schema: https://regelrecht.rijks.app/schema/v0.10.0/schema.json
$id: regeling_onderzoekssoort_fictief
regulatory_layer: MINISTERIELE_REGELING
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '3'
    text: Het onderzoek wordt verricht door de onderzoeksdienst.
    machine_readable:
      act_kinds:
        - kind: ONDERZOEK
          competent_authority: {name: onderzoeksdienst, type: CATEGORY}
          fields:
            - {name: datum_onderzoek, type: date, act_date: true}
"#;

/// A policy on v0.10.0 that requires that kind of act when an application
/// comes in, with an item that names only the kind and when it is required.
/// The card law, below v0.10.0, declares no kind of act, so the policy
/// declares the application it hooks on itself: a short name it does not
/// declare would not load (RFC-062).
const KIND_POLICY: &str = r#"
$schema: https://regelrecht.rijks.app/schema/v0.10.0/schema.json
$id: beleid_onderzoekssoort_fictief
regulatory_layer: UITVOERINGSBELEID
publication_date: '2026-01-01'
valid_from: '2026-01-01'
url: https://example.org/beleid
articles:
  - number: '9'
    text: Komt een aanvraag binnen, dan vraagt het college om een onderzoek.
    machine_readable:
      act_kinds:
        - kind: AANVRAAG
      hooks:
        - hook_point: post_actions
          applies_to: {kind: AANVRAAG, article: 'wet_kaart_fictief#1'}
      execution:
        acts:
          - kind: regeling_onderzoekssoort_fictief#ONDERZOEK
            required_when: $onderzoek_vragen
        parameters:
          - {name: eerder_onderzocht, type: boolean}
        output:
          - {name: onderzoek_vragen, type: boolean}
        actions:
          - output: onderzoek_vragen
            value: {operation: NOT, value: $eerder_onderzocht}
"#;

/// A required act of a kind another regelwerk declares is performed by whom
/// that kind names: it waits at the requiring cell for the cell of that
/// authority, as a fact whose declaration names it did.
#[test]
fn required_act_of_a_kind_declared_elsewhere_waits_for_who_the_kind_names() {
    let service = service_of(&[GENERAL_LAW, CARD_LAW, EXAMINATION_KIND_LAW, KIND_POLICY]);
    let (mut gemeente, _g) = cell(MUNICIPALITY, "college", "");
    let (ggd, _o) = examiners(EXAMINERS);
    let app = apply(&service, &mut gemeente, false);

    let found = gemeente.pending_facts(&service, &[&ggd]).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].fact, "beleid_onderzoekssoort_fictief#9#ONDERZOEK");
    assert_eq!(found[0].refers_to, app.id);
    assert_eq!(
        found[0].recorded_by,
        RecordedBy::Elsewhere(Awaited {
            authority: "'onderzoeksdienst'".to_string(),
            cell: Some(EXAMINERS.to_string()),
        })
    );
}

/// An item with `outputs` is computed, also when it has `required_when`;
/// that it is due stays pending work all the same, as it was before an
/// item with `outputs` was computed. Pending work comes from the facts an
/// article requires, and a computed item is none: deriving it from
/// `required_when` whatever the route needs the cell to perform a computed
/// act as pending work, which is more than a change to `pending.rs`.
#[test]
#[ignore = "pending work from `required_when` on a computed item comes with issue #2303"]
fn required_act_that_computes_is_still_pending_work() {
    let computed = KIND_POLICY.replace(
        "            required_when: $onderzoek_vragen\n",
        "            required_when: $onderzoek_vragen\n            outputs: [onderzoek_vragen]\n",
    );
    assert_ne!(computed, KIND_POLICY);
    let service = service_of(&[GENERAL_LAW, CARD_LAW, EXAMINATION_KIND_LAW, &computed]);
    let (mut gemeente, _g) = cell(MUNICIPALITY, "college", "");
    let (ggd, _o) = examiners(EXAMINERS);
    let app = apply(&service, &mut gemeente, false);

    let found = gemeente.pending_facts(&service, &[&ggd]).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].fact, "beleid_onderzoekssoort_fictief#9#ONDERZOEK");
    assert_eq!(found[0].refers_to, app.id);
}
