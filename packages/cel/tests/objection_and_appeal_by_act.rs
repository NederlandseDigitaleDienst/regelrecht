//! An objection and an appeal in the cell, on ruleworks of schema v0.10.0
//! (RFC-062): the acts BEZWAAR, BESLUIT, BEKENDMAKING, BEROEP, UITSPRAAK and
//! TOEZENDING follow from `act_kinds` and `procedure_transitions`, with no
//! stage list. The tests read what the cell records, what the hooks give on
//! each act, and what counts and can be done afterwards; not how the cell or
//! the engine walks a procedure.
//!
//! `submission_lifecycle` and `appeal_across_cells` do the same on ruleworks
//! of schema v0.8, which reach the cell through the translation of older
//! versions.

// Test helpers outside a `#[test]` fn may unwrap and panic too; that is how
// a failing fixture reports itself.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::collections::BTreeMap;

use common::{assert_refused, bare_cell, day, object_map};
use regelrecht_cel::reading::chronicle_records;
use regelrecht_cel::{Afschrift, Cell, Error, Gram, Received, Reference};
use regelrecht_engine::{LawExecutionService, Value as EngineValue};
use serde_json::{Map, Value, json};

const GENERAL: &str = "test_general_act_with_procedures";
const LEAVE: &str = "test_leave_act_with_procedures";
/// The articles that decide on an objection and on an appeal.
const OBJECTION: &str = "7:11";
const APPEAL: &str = "8:70";
/// The receipt of a copy of a judgment.
const JUDGMENT_SENT: &str = "test_general_act_with_procedures#8:79#TOEZENDING";

/// The fictional authority that decides on leave, and the fictional court.
const SCHOOL: &str = "fictieve_school";
const COURT: &str = "fictieve_rechtbank";

/// How many grants of leave count: a reduction over the chronicle, which
/// skips a decision that a later record revokes.
const GRANTED_LEAVE: &str = r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json
$id: reductie_verleend_verlof_fictief
regulatory_layer: REDUCTIE
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: besluit
    text: Per besluit over verlof of het verlof verleent. Geen regelgeving.
    machine_readable:
      projection:
        per:
          kind: test_general_act_with_procedures#BESLUIT
          article: test_leave_act_with_procedures#1
        state:
          - {name: verleend, type: boolean}
        steps:
          - record:
              kind: test_general_act_with_procedures#BESLUIT
              article: test_leave_act_with_procedures#1
            actions:
              - {output: verleend, value: $record.verlof_verleend}
  - number: aantal
    text: Het aantal besluiten dat verlof verleent en meetelt. Geen regelgeving.
    machine_readable:
      execution:
        input:
          - name: besluiten
            type: array
            source: {projections: reductie_verleend_verlof_fictief#besluit}
        output:
          - {name: verleend_verlof, type: number}
        actions:
          - output: verleend_verlof
            value:
              operation: FOREACH
              collection: $besluiten
              as: b
              filter: {operation: EQUALS, subject: $b.verleend, value: true}
              body: 1
              combine: ADD
"#;

fn service() -> LawExecutionService {
    let mut service = common::service_of(&[]);
    common::load(
        &mut service,
        [GENERAL, LEAVE].map(|id| format!("regulation/nl/wet/{id}")),
    );
    service.load_law(GRANTED_LEAVE).unwrap();
    service
}

/// How many grants of leave in the chronicle of `cell` count.
fn leave_that_counts(service: &LawExecutionService, cell: &Cell) -> EngineValue {
    let records = chronicle_records(cell.grams()).unwrap();
    service
        .evaluate_projection(
            "reductie_verleend_verlof_fictief",
            &["verleend_verlof"],
            &records,
            BTreeMap::new(),
            "2027-06-01",
            false,
        )
        .unwrap()
        .result
        .outputs["verleend_verlof"]
        .clone()
}

/// What the head finds on the reason for the leave.
fn reason(special: bool) -> Map<String, Value> {
    object_map(json!({ "bijzondere_reden": special }))
}

/// The decision on an application for five days of leave, taken on
/// 13 October 2026: a grant when the head finds a special reason.
fn decided(service: &LawExecutionService, cell: &mut Cell, special: bool) -> Gram {
    let application = cell
        .record_submission(
            service,
            &[],
            LEAVE,
            "1",
            None,
            &object_map(json!({ "dagen": 5 })),
            day("2026-10-12"),
        )
        .unwrap();
    let mut grams = cell
        .decide(
            service,
            &[],
            LEAVE,
            "1",
            &application.id,
            &Map::new(),
            &reason(special),
            day("2026-10-13"),
        )
        .unwrap();
    assert_eq!(grams.len(), 1);
    grams.remove(0)
}

fn announced(service: &LawExecutionService, cell: &mut Cell, decision: &Gram, on: &str) -> Gram {
    cell.announce(service, &[], &decision.id, &Map::new(), day(on))
        .unwrap()
}

/// [`decided`], announced on 15 October 2026: the period for an objection
/// ends on 26 November.
fn decided_and_announced(service: &LawExecutionService, cell: &mut Cell, special: bool) -> Gram {
    let decision = decided(service, cell, special);
    announced(service, cell, &decision, "2026-10-15");
    decision
}

fn objection(service: &LawExecutionService, cell: &mut Cell, against: &Gram, on: &str) -> Gram {
    cell.record_submission(
        service,
        &[],
        GENERAL,
        OBJECTION,
        Some(Reference::Local(&against.id)),
        &Map::new(),
        day(on),
    )
    .unwrap()
}

/// The decision on `objection`, with the head's `findings` anew, and the
/// decision it took in turn, if any.
fn decided_on(
    service: &LawExecutionService,
    cell: &mut Cell,
    objection: &Gram,
    findings: &Map<String, Value>,
    on: &str,
) -> Vec<Gram> {
    cell.decide(
        service,
        &[],
        GENERAL,
        OBJECTION,
        &objection.id,
        &Map::new(),
        findings,
        day(on),
    )
    .unwrap()
}

/// What the hooks on the submission `gram` gave.
fn given(service: &LawExecutionService, cell: &Cell, gram: &Gram) -> BTreeMap<String, Value> {
    cell.submission_outputs(service, &[], &gram.id).unwrap()
}

fn kinds(cell: &Cell) -> Vec<&str> {
    cell.grams().iter().map(|g| g.kind.as_str()).collect()
}

// ----- the objection -----

#[test]
fn an_announcement_opens_the_period_the_objection_is_measured_by() {
    let service = service();
    let mut school = bare_cell(SCHOOL);
    let refusal = decided(&service, &mut school, false);
    assert_eq!(refusal.outputs["verlof_verleend"], json!(false));
    assert_eq!(refusal.outputs["motivering_vereist"], json!(true));
    // The period comes with the announcement, not with the decision.
    assert!(!refusal.outputs.contains_key("termijn_einddatum"));

    let announcement = announced(&service, &mut school, &refusal, "2026-10-15");
    assert_eq!(announcement.kind, "BEKENDMAKING");
    assert_eq!(announcement.refers_to.as_deref(), Some(refusal.id.as_str()));
    assert_eq!(
        announcement.fields["bekendmaking_datum"],
        json!("2026-10-15")
    );
    assert_eq!(
        announcement.outputs["termijn_einddatum"],
        json!("2026-11-26")
    );
    assert_eq!(announcement.outputs["rechtsmiddel"], json!("BEZWAAR"));

    for (on, in_time) in [("2026-11-26", true), ("2026-11-27", false)] {
        let objection = objection(&service, &mut school, &refusal, on);
        assert_eq!(objection.kind, "BEZWAAR");
        assert_eq!(objection.basis, format!("{GENERAL}#{OBJECTION}"));
        assert_eq!(objection.refers_to.as_deref(), Some(refusal.id.as_str()));
        assert_eq!(objection.fields["bestreden_besluit"], json!(refusal.id));
        assert_eq!(objection.fields["datum_ontvangst"], json!(on));
        let outputs = given(&service, &school, &objection);
        assert_eq!(outputs["tijdig_ingediend"], json!(in_time), "{on}");
        // A hook on a decision does not fire on the objection.
        assert!(!outputs.contains_key("motivering_vereist"), "{outputs:?}");
    }
}

#[test]
fn an_objection_that_changes_nothing_leaves_the_decision_standing() {
    let service = service();
    let mut school = bare_cell(SCHOOL);
    let grant = decided_and_announced(&service, &mut school, true);
    let objection = objection(&service, &mut school, &grant, "2026-11-01");
    let decided = decided_on(
        &service,
        &mut school,
        &objection,
        &reason(true),
        "2026-11-20",
    );

    assert_eq!(decided.len(), 1);
    let on_objection = &decided[0];
    assert_eq!(on_objection.kind, "BESLUIT");
    assert_eq!(on_objection.basis, format!("{GENERAL}#{OBJECTION}"));
    assert_eq!(
        on_objection.refers_to.as_deref(),
        Some(objection.id.as_str())
    );
    assert_eq!(on_objection.outputs["bezwaar_ontvankelijk"], json!(true));
    assert_eq!(
        on_objection.outputs["bestreden_besluit_herroepen"],
        json!(false)
    );
    assert_eq!(on_objection.outputs["nieuw_besluit"], Value::Null);
    // It is a decision, so the hook on decisions fires on it too.
    assert_eq!(on_objection.outputs["motivering_vereist"], json!(true));
    assert_eq!(leave_that_counts(&service, &school), EngineValue::Int(1));
    school.explain(&service, &[], &on_objection.id).unwrap();
}

#[test]
fn a_late_objection_is_inadmissible_and_revokes_nothing() {
    let service = service();
    let mut school = bare_cell(SCHOOL);
    let refusal = decided_and_announced(&service, &mut school, false);
    let late = objection(&service, &mut school, &refusal, "2026-11-27");
    // Without a reconsideration the head finds nothing on the reason.
    let decided = decided_on(&service, &mut school, &late, &Map::new(), "2026-12-10");

    assert_eq!(decided.len(), 1);
    assert_eq!(decided[0].outputs["bezwaar_ontvankelijk"], json!(false));
    assert_eq!(
        decided[0].outputs["bestreden_besluit_herroepen"],
        json!(false)
    );
    assert_eq!(leave_that_counts(&service, &school), EngineValue::Int(0));
}

#[test]
fn an_objection_that_succeeds_replaces_the_decision() {
    let service = service();
    let mut school = bare_cell(SCHOOL);
    let refusal = decided_and_announced(&service, &mut school, false);
    let objection = objection(&service, &mut school, &refusal, "2026-11-01");
    let decided = decided_on(
        &service,
        &mut school,
        &objection,
        &reason(true),
        "2026-11-20",
    );

    // The decision on the objection, and the new decision it took as a
    // record of its own.
    let [on_objection, new] = decided.as_slice() else {
        panic!("expected two decisions, got {decided:?}");
    };
    assert_eq!(
        on_objection.outputs["bestreden_besluit_herroepen"],
        json!(true)
    );
    assert_eq!(new.kind, "BESLUIT");
    assert_eq!(new.basis, refusal.basis);
    assert_eq!(new.refers_to.as_deref(), Some(on_objection.id.as_str()));
    // On the facts of the application, with the head's new finding.
    assert_eq!(new.fields["dagen"], json!(5));
    assert_eq!(new.outputs["verlof_verleend"], json!(true));
    assert_eq!(new.outputs, common::in_turn(on_objection).outputs);
    assert_eq!(leave_that_counts(&service, &school), EngineValue::Int(1));
    school.explain(&service, &[], &on_objection.id).unwrap();
    school.explain(&service, &[], &new.id).unwrap();

    // The new decision is announced with the decision that took it.
    let e = school
        .announce(&service, &[], &new.id, &Map::new(), day("2026-11-20"))
        .unwrap_err();
    assert_refused(&e, "is announced with it");
    let announcement = announced(&service, &mut school, on_objection, "2026-11-23");
    assert_eq!(
        announcement.refers_to.as_deref(),
        Some(on_objection.id.as_str())
    );
    assert_eq!(
        announcement.outputs["termijn_einddatum"],
        json!("2027-01-04")
    );
    assert_eq!(
        kinds(&school),
        [
            "AANVRAAG",
            "BESLUIT",
            "BEKENDMAKING",
            "BEZWAAR",
            "BESLUIT",
            "BESLUIT",
            "BEKENDMAKING",
            "BEKENDMAKING"
        ]
    );
    let with_it = school.grams().last().unwrap();
    assert_eq!(with_it.refers_to.as_deref(), Some(new.id.as_str()));
    assert_eq!(with_it.fields["bekendmaking_datum"], json!("2026-11-23"));
}

#[test]
fn a_grant_revoked_on_objection_no_longer_counts() {
    let service = service();
    let mut school = bare_cell(SCHOOL);
    let grant = decided_and_announced(&service, &mut school, true);
    assert_eq!(leave_that_counts(&service, &school), EngineValue::Int(1));
    let objection = objection(&service, &mut school, &grant, "2026-11-01");
    let decided = decided_on(
        &service,
        &mut school,
        &objection,
        &reason(false),
        "2026-11-20",
    );
    assert_eq!(decided.len(), 2);
    assert_eq!(decided[1].outputs["verlof_verleend"], json!(false));
    assert_eq!(leave_that_counts(&service, &school), EngineValue::Int(0));
}

#[test]
fn a_decision_on_an_objection_is_open_to_appeal_and_not_to_an_objection() {
    let service = service();
    let mut school = bare_cell(SCHOOL);
    let refusal = decided_and_announced(&service, &mut school, false);
    let first = objection(&service, &mut school, &refusal, "2026-11-01");
    let on_objection =
        decided_on(&service, &mut school, &first, &reason(false), "2026-11-20").remove(0);
    let announcement = announced(&service, &mut school, &on_objection, "2026-11-23");
    assert_eq!(announcement.outputs["rechtsmiddel"], json!("BEROEP"));

    let second = objection(&service, &mut school, &on_objection, "2026-12-01");
    assert_eq!(
        given(&service, &school, &second)["tijdig_ingediend"],
        json!(true)
    );
    let decided = decided_on(&service, &mut school, &second, &Map::new(), "2026-12-10");
    assert_eq!(decided.len(), 1);
    assert_eq!(decided[0].outputs["bezwaar_ontvankelijk"], json!(false));
    assert_eq!(
        decided[0].outputs["bestreden_besluit_herroepen"],
        json!(false)
    );
}

#[test]
fn an_objection_against_what_is_no_decision_is_refused() {
    let service = service();
    let mut school = bare_cell(SCHOOL);
    let refusal = decided_and_announced(&service, &mut school, false);
    let objection = objection(&service, &mut school, &refusal, "2026-11-01");
    let recorded = school.grams().len();
    let e = school
        .record_submission(
            &service,
            &[],
            GENERAL,
            OBJECTION,
            Some(Reference::Local(&objection.id)),
            &Map::new(),
            day("2026-11-02"),
        )
        .unwrap_err();
    assert_refused(&e, "not a decision");
    assert_eq!(school.grams().len(), recorded);
}

// ----- the appeal -----

/// The refusal, the objection that changed nothing, and the decision on it,
/// announced on 23 November 2026: the period for an appeal ends on
/// 4 January 2027.
struct Contested {
    refusal: Gram,
    objection: Gram,
    on_objection: Gram,
}

fn contested(service: &LawExecutionService, school: &mut Cell) -> Contested {
    let refusal = decided_and_announced(service, school, false);
    let objection = objection(service, school, &refusal, "2026-11-01");
    let on_objection =
        decided_on(service, school, &objection, &reason(false), "2026-11-20").remove(0);
    announced(service, school, &on_objection, "2026-11-23");
    Contested {
        refusal,
        objection,
        on_objection,
    }
}

/// The appeal `court` receives on `on`, with a copy of the decision.
fn appeal(service: &LawExecutionService, court: &mut Cell, copy: &Afschrift, on: &str) -> Gram {
    court
        .record_submission(
            service,
            &[],
            GENERAL,
            APPEAL,
            Some(Reference::Received(copy)),
            &Map::new(),
            day(on),
        )
        .unwrap()
}

/// The judgment on `appeal`, on 1 March 2027.
fn judgment(service: &LawExecutionService, court: &mut Cell, appeal: &Gram, breach: bool) -> Gram {
    let mut grams = court
        .decide(
            service,
            &[],
            GENERAL,
            APPEAL,
            &appeal.id,
            &Map::new(),
            &object_map(json!({ "rechtsregel_geschonden": breach })),
            day("2027-03-01"),
        )
        .unwrap();
    assert_eq!(grams.len(), 1);
    grams.remove(0)
}

/// The receipt by `school`, on 3 March 2027, of a copy of `judgment` on its
/// decision `about`.
fn receipt(
    service: &LawExecutionService,
    school: &mut Cell,
    court: &Cell,
    judgment: &Gram,
    about: &Gram,
) -> Result<Gram, Error> {
    let copy = court.afschrift(service, &[], &judgment.id).unwrap();
    school.record_receipt(service, JUDGMENT_SENT, &copy, &about.id, day("2027-03-03"))
}

#[test]
fn an_appeal_is_measured_by_the_period_of_the_copied_decision() {
    let service = service();
    let mut school = bare_cell(SCHOOL);
    let case = contested(&service, &mut school);
    let copy = school
        .afschrift(&service, &[], &case.on_objection.id)
        .unwrap();

    for (on, in_time, holding) in [
        ("2027-01-04", true, "gegrondverklaring"),
        ("2027-01-05", false, "niet-ontvankelijkverklaring"),
    ] {
        let mut court = bare_cell(COURT);
        let appeal = appeal(&service, &mut court, &copy, on);
        assert_eq!(appeal.kind, "BEROEP");
        assert_eq!(appeal.basis, format!("{GENERAL}#{APPEAL}"));
        // The decision lies in another chronicle, so the appeal names it as
        // received and refers to no record of the court's own.
        assert_eq!(appeal.refers_to, None);
        let received = appeal.received.as_ref().unwrap();
        assert_eq!(received.from, SCHOOL);
        assert_eq!(received.id, case.on_objection.id);
        assert_eq!(appeal.fields["bestreden_besluit"], copy.value);
        assert_eq!(appeal.fields["datum_ontvangst"], json!(on));
        assert_eq!(
            given(&service, &court, &appeal)["tijdig_ingediend"],
            json!(in_time),
            "{on}"
        );

        let judgment = judgment(&service, &mut court, &appeal, true);
        assert_eq!(judgment.kind, "UITSPRAAK");
        assert_eq!(judgment.refers_to.as_deref(), Some(appeal.id.as_str()));
        assert_eq!(judgment.fields["dagtekening"], json!("2027-03-01"));
        assert_eq!(judgment.outputs["beroep_ontvankelijk"], json!(in_time));
        assert_eq!(judgment.outputs["uitspraak_strekt_tot"], json!(holding));
        assert_eq!(
            judgment.outputs["bestreden_besluit_vernietigd"],
            json!(in_time)
        );
        // A judgment is no BESLUIT, so the hook on decisions stays silent.
        assert!(!judgment.outputs.contains_key("motivering_vereist"));
        court.explain(&service, &[], &judgment.id).unwrap();
        assert_eq!(kinds(&court), ["BEROEP", "UITSPRAAK"]);
    }
}

#[test]
fn an_appeal_straight_against_the_first_decision_is_inadmissible() {
    let service = service();
    let mut school = bare_cell(SCHOOL);
    let mut court = bare_cell(COURT);
    let refusal = decided_and_announced(&service, &mut school, false);
    let copy = school.afschrift(&service, &[], &refusal.id).unwrap();
    let appeal = appeal(&service, &mut court, &copy, "2026-11-01");
    assert_eq!(
        given(&service, &court, &appeal)["tijdig_ingediend"],
        json!(true)
    );
    let judgment = judgment(&service, &mut court, &appeal, true);
    assert_eq!(judgment.outputs["beroep_ontvankelijk"], json!(false));
    assert_eq!(
        judgment.outputs["bestreden_besluit_vernietigd"],
        json!(false)
    );
}

#[test]
fn after_a_decision_is_annulled_the_objection_is_decided_on_again() {
    let service = service();
    let mut school = bare_cell(SCHOOL);
    let mut court = bare_cell(COURT);
    let case = contested(&service, &mut school);
    let copy = school
        .afschrift(&service, &[], &case.on_objection.id)
        .unwrap();
    let appeal = appeal(&service, &mut court, &copy, "2026-12-01");
    let judgment = judgment(&service, &mut court, &appeal, true);

    let received = receipt(&service, &mut school, &court, &judgment, &case.on_objection).unwrap();
    assert_eq!(received.basis, format!("{GENERAL}#8:79"));
    assert_eq!(
        received.refers_to.as_deref(),
        Some(case.on_objection.id.as_str())
    );
    let from = received.received.as_ref().unwrap();
    assert_eq!((&*from.from, &from.id), (COURT, &judgment.id));
    assert_eq!(received.fields["bestreden_besluit_vernietigd"], json!(true));

    let again = school
        .decide_after(
            &service,
            &[],
            GENERAL,
            OBJECTION,
            &case.objection.id,
            &received.id,
            &Map::new(),
            &reason(true),
            day("2027-03-10"),
        )
        .unwrap();
    assert_eq!(again.len(), 2);
    assert_eq!(
        again[0].refers_to.as_deref(),
        Some(case.objection.id.as_str())
    );
    assert_eq!(again[0].after.as_deref(), Some(received.id.as_str()));
    assert_eq!(again[0].fields["bestreden_besluit"], json!(case.refusal.id));
    assert_eq!(again[1].outputs["verlof_verleend"], json!(true));
    assert_eq!(leave_that_counts(&service, &school), EngineValue::Int(1));

    // The new decision on the objection has an announcement and a period of
    // its own; the annulled one still replays as it was taken.
    let announcement = announced(&service, &mut school, &again[0], "2027-03-11");
    assert_eq!(
        announcement.outputs["termijn_einddatum"],
        json!("2027-04-22")
    );
    school
        .explain(&service, &[], &case.on_objection.id)
        .unwrap();
    school.explain(&service, &[], &again[0].id).unwrap();
}

/// A grant that a decision on an objection put in the place of a refusal
/// counts as long as that decision does: it falls when the school receives
/// the judgment that annuls it, and stays when the appeal fails.
#[test]
fn a_grant_on_objection_counts_until_a_judgment_annuls_it() {
    for (breach, counts) in [(true, 0), (false, 1)] {
        let service = service();
        let mut school = bare_cell(SCHOOL);
        let mut court = bare_cell(COURT);
        let refusal = decided_and_announced(&service, &mut school, false);
        let objection = objection(&service, &mut school, &refusal, "2026-11-01");
        let on_objection = decided_on(
            &service,
            &mut school,
            &objection,
            &reason(true),
            "2026-11-20",
        )
        .remove(0);
        announced(&service, &mut school, &on_objection, "2026-11-23");
        assert_eq!(leave_that_counts(&service, &school), EngineValue::Int(1));

        let copy = school.afschrift(&service, &[], &on_objection.id).unwrap();
        let appeal = appeal(&service, &mut court, &copy, "2026-12-01");
        let judgment = judgment(&service, &mut court, &appeal, breach);
        // The judgment alone changes nothing in the school's chronicle.
        assert_eq!(leave_that_counts(&service, &school), EngineValue::Int(1));
        receipt(&service, &mut school, &court, &judgment, &on_objection).unwrap();
        assert_eq!(
            leave_that_counts(&service, &school),
            EngineValue::Int(counts),
            "breach: {breach}"
        );
    }
}

#[test]
fn a_judgment_is_received_once_and_for_the_decision_it_concerns() {
    let service = service();
    let mut school = bare_cell(SCHOOL);
    let mut court = bare_cell(COURT);
    let case = contested(&service, &mut school);
    let copy = school
        .afschrift(&service, &[], &case.on_objection.id)
        .unwrap();
    let appeal = appeal(&service, &mut court, &copy, "2026-12-01");
    let judgment = judgment(&service, &mut court, &appeal, false);
    let about: Option<Received> = court.afschrift(&service, &[], &judgment.id).unwrap().about;
    assert_eq!(about.unwrap().id, case.on_objection.id);

    let e = receipt(&service, &mut school, &court, &judgment, &case.refusal).unwrap_err();
    assert_refused(&e, "not the decision");
    receipt(&service, &mut school, &court, &judgment, &case.on_objection).unwrap();
    let recorded = school.grams().len();
    let e = receipt(&service, &mut school, &court, &judgment, &case.on_objection).unwrap_err();
    assert_refused(&e, "a copy is received once");
    assert_eq!(school.grams().len(), recorded);
}
