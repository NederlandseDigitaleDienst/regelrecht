//! A submission reads the record it refers to (schema v0.10.0, RFC-062): a
//! hook on an objection reads what the contested decision and its
//! announcement hold as `$act.refers_to.<name>`, such as the end of the
//! objection period a hook on the announcement gives. The cell couples no
//! field of the objection to the decision by name.

// Test helpers outside a `#[test]` fn may unwrap and panic too; that is how
// a failing fixture reports itself.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{bare_cell, object_map, service_of};

use regelrecht_cel::{Cell, Disk, Error, Gram, Reference};
use regelrecht_engine::LawExecutionService;
use serde_json::{Map, json};

/// The kinds of act and their order, a hook on the announcement that gives
/// the end of the objection period, an objection with a decision on it, and
/// a hook on the objection that reads the contested decision.
const GENERAL_LAW: &str = r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json
$id: wet_algemeen_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '0'
    text: De soorten handeling, elk met de dag waarop zij verricht is, en hun volgorde.
    machine_readable:
      act_kinds:
        - kind: AANVRAAG
        - kind: BESLUIT
          variants: [TOEKENNING, AFWIJZING]
          fields:
            - {name: besluit_datum, type: date, act_date: true}
        - kind: UITREIKING
        - kind: BEKENDMAKING
          fields:
            - {name: bekendmaking_datum, type: date, act_date: true}
        - kind: BEZWAAR
          fields:
            - {name: datum_ontvangst, type: date, act_date: true}
      procedure_transitions:
        - {from: {kind: AANVRAAG}, to: {kind: BESLUIT}}
        - {from: {kind: BESLUIT}, to: {kind: BEKENDMAKING}}
        - from: {kind: BEZWAAR}
          to: {kind: BESLUIT, article: '2'}
  - number: '1'
    text: De bezwaartermijn eindigt zes weken na de bekendmaking.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {kind: BEKENDMAKING}
      execution:
        output:
          - {name: termijn_einde, type: date}
        actions:
          - output: termijn_einde
            value: {operation: DATE_ADD, date: $act.bekendmaking_datum, weeks: 6}
  - number: '2'
    text: Tegen een besluit kan bezwaar worden gemaakt.
    machine_readable:
      execution:
        acts:
          - kind: BEZWAAR
            parameters: [bestreden_besluit]
          - kind: BESLUIT
            outputs: [bezwaar_behandeld]
        parameters:
          - {name: bestreden_besluit, type: decision}
        output:
          - {name: bezwaar_behandeld, type: boolean}
        actions:
          - {output: bezwaar_behandeld, value: true}
  - number: '3'
    text: Een bezwaar is tijdig als het voor het einde van de termijn is ontvangen.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {kind: BEZWAAR}
      execution:
        output:
          - {name: tijdig, type: boolean}
          - {name: bestreden_besluit_verleende, type: boolean}
          - {name: bestreden_variant, type: string, nullable: true}
        actions:
          - output: tijdig
            value:
              operation: GREATER_THAN_OR_EQUAL
              subject:
                operation: DATE_DIFF
                from: $act.datum_ontvangst
                to: $act.refers_to.termijn_einde
                in: days
              value: 0
          - {output: bestreden_besluit_verleende, value: $act.refers_to.verlof_verleend}
          - {output: bestreden_variant, value: $act.refers_to.variant}
  - number: '4'
    text: Bij de uitreiking staat vast wat er is besloten.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {kind: UITREIKING}
      execution:
        output:
          - {name: uitgereikte_variant, type: string, nullable: true}
        actions:
          - {output: uitgereikte_variant, value: $act.refers_to.variant}
"#;

const SPECIAL_LAW: &str = r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json
$id: wet_verlof_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Het hoofd verleent op aanvraag verlof.
    machine_readable:
      execution:
        acts:
          - kind: wet_algemeen_fictief#AANVRAAG
            parameters: [dagen]
          - kind: wet_algemeen_fictief#BESLUIT
            legal_character: BESCHIKKING
            variant: $soort_besluit
            outputs: [verlof_verleend, soort_besluit]
        parameters:
          - {name: dagen, type: number}
        output:
          - {name: verlof_verleend, type: boolean}
          - {name: soort_besluit, type: string}
        actions:
          - output: verlof_verleend
            value: {operation: LESS_THAN_OR_EQUAL, subject: $dagen, value: 3}
          - output: soort_besluit
            value:
              operation: IF
              cases:
                - {when: $verlof_verleend, then: wet_algemeen_fictief#TOEKENNING}
              default: wet_algemeen_fictief#AFWIJZING
"#;

/// A decision on an application, taken and announced on 13 October 2026.
fn announced_decision(service: &LawExecutionService, cell: &mut Cell) -> Gram {
    let decided = decision(service, cell);
    cell.announce(
        service,
        &[],
        &decided.id,
        &Map::new(),
        common::day("2026-10-13"),
    )
    .unwrap();
    decided
}

/// A decision on an application for two days, which is granted, taken on 13
/// October 2026 and not yet announced.
fn decision(service: &LawExecutionService, cell: &mut Cell) -> Gram {
    decision_on(service, cell, 2)
}

/// A decision on an application for `days`, taken on 13 October 2026.
fn decision_on(service: &LawExecutionService, cell: &mut Cell, days: u32) -> Gram {
    let on = common::day("2026-10-13");
    let app = cell
        .record_submission(
            service,
            &[],
            "wet_verlof_fictief",
            "1",
            None,
            &object_map(json!({"dagen": days})),
            on,
        )
        .unwrap();
    cell.decide(
        service,
        &[],
        "wet_verlof_fictief",
        "1",
        &app.id,
        &Map::new(),
        &Map::new(),
        on,
    )
    .unwrap()
    .remove(0)
}

fn objection(service: &LawExecutionService, cell: &mut Cell, decision: &str, on: &str) -> Gram {
    cell.record_submission(
        service,
        &[],
        "wet_algemeen_fictief",
        "2",
        Some(Reference::Local(decision)),
        &Map::new(),
        common::day(on),
    )
    .unwrap()
}

/// An objection on `on` in another cell, against the copy of `decision` it
/// received from `cell`, with that other cell.
fn objection_to_copy(
    service: &LawExecutionService,
    cell: &Cell,
    decision: &str,
    on: &str,
) -> (Cell, Gram) {
    let copy = cell.afschrift(service, &[], decision).unwrap();
    let mut other = bare_cell("fictieve_instantie");
    let gram = other
        .record_submission(
            service,
            &[],
            "wet_algemeen_fictief",
            "2",
            Some(Reference::Received(&copy)),
            &Map::new(),
            common::day(on),
        )
        .unwrap();
    (other, gram)
}

#[test]
fn a_hook_on_a_submission_reads_the_decision_and_its_announcement() {
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW]);
    let mut cell = bare_cell("fictieve_school");
    let decided = announced_decision(&service, &mut cell);

    // The period ends six weeks after the announcement: 24 November.
    let in_time = objection(&service, &mut cell, &decided.id, "2026-11-24");
    let outputs = cell.submission_outputs(&service, &[], &in_time.id).unwrap();
    assert_eq!(outputs["tijdig"], json!(true), "{outputs:?}");
    assert_eq!(outputs["bestreden_besluit_verleende"], json!(true));
    // The objection holds the decision it contests and its own date, and
    // nothing of the decision or its announcement by name.
    assert_eq!(in_time.fields["bestreden_besluit"], json!(decided.id));
    assert!(
        !in_time.fields.contains_key("termijn_einde"),
        "{:?}",
        in_time.fields
    );
    assert!(!in_time.fields.contains_key("verlof_verleend"));

    let late = objection(&service, &mut cell, &decided.id, "2026-11-25");
    let outputs = cell.submission_outputs(&service, &[], &late.id).unwrap();
    assert_eq!(outputs["tijdig"], json!(false), "{outputs:?}");
}

/// A hook on a submission reads the variant of the decision it refers to by
/// its full name, as a hook on the announcement of that decision does. It
/// follows from what the decision gave, also for a copy of the decision of
/// another cell.
#[test]
fn a_hook_on_a_submission_reads_the_variant_of_the_decision() {
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW]);
    for (days, variant) in [
        (2, "wet_algemeen_fictief#TOEKENNING"),
        (5, "wet_algemeen_fictief#AFWIJZING"),
    ] {
        let mut cell = bare_cell("fictieve_school");
        let decided = decision_on(&service, &mut cell, days);
        let own = objection(&service, &mut cell, &decided.id, "2026-10-14");
        let outputs = cell.submission_outputs(&service, &[], &own.id).unwrap();
        assert_eq!(outputs["bestreden_variant"], json!(variant), "{outputs:?}");

        let (other, copied) = objection_to_copy(&service, &cell, &decided.id, "2026-10-14");
        let outputs = other.submission_outputs(&service, &[], &copied.id).unwrap();
        assert_eq!(outputs["bestreden_variant"], json!(variant), "{outputs:?}");
    }
}

/// The variant of a decision is the one its article gave on the day it was
/// taken, also for a copy: a later version of the regelwerk that gives
/// another variant does not change what the submission reads.
#[test]
fn the_variant_of_a_decision_is_that_of_the_day_it_was_taken() {
    let version = |valid_from: &str, variant: &str| {
        SPECIAL_LAW
            .replace(
                "valid_from: '2026-01-01'",
                &format!("valid_from: '{valid_from}'"),
            )
            .replace(
                "variant: $soort_besluit",
                &format!("variant: wet_algemeen_fictief#{variant}"),
            )
    };
    let service = service_of(&[
        GENERAL_LAW,
        &version("2026-01-01", "TOEKENNING"),
        &version("2026-11-01", "AFWIJZING"),
    ]);
    let mut school = bare_cell("fictieve_school");
    let decided = decision(&service, &mut school);
    let own = objection(&service, &mut school, &decided.id, "2026-11-10");
    let (other, copied) = objection_to_copy(&service, &school, &decided.id, "2026-11-10");
    for (cell, submission) in [(&school, &own), (&other, &copied)] {
        let outputs = cell
            .submission_outputs(&service, &[], &submission.id)
            .unwrap();
        assert_eq!(
            outputs["bestreden_variant"],
            json!("wet_algemeen_fictief#TOEKENNING"),
            "{outputs:?}"
        );
    }
}

/// A decision whose item takes its variant from an output it does not list
/// holds no such output. Its variant is then unknown and not null, which
/// would say that the decision has none.
#[test]
fn a_variant_from_an_output_the_decision_does_not_hold_is_unknown() {
    let unlisted = SPECIAL_LAW.replace(
        "outputs: [verlof_verleend, soort_besluit]",
        "outputs: [verlof_verleend]",
    );
    assert_ne!(unlisted, SPECIAL_LAW);
    let service = service_of(&[GENERAL_LAW, &unlisted]);
    let mut school = bare_cell("fictieve_school");
    let decided = decision(&service, &mut school);
    assert!(!decided.outputs.contains_key("soort_besluit"));

    let own = objection(&service, &mut school, &decided.id, "2026-10-14");
    let (other, copied) = objection_to_copy(&service, &school, &decided.id, "2026-10-14");
    for (cell, submission) in [(&school, &own), (&other, &copied)] {
        let outputs = cell
            .submission_outputs(&service, &[], &submission.id)
            .unwrap();
        assert_eq!(
            outputs["bestreden_variant"]["__unknown"],
            json!(true),
            "{outputs:?}"
        );
    }
    let fact = school
        .record_fact_referring(
            &service,
            &[],
            "wet_algemeen_fictief#0#UITREIKING",
            &Map::new(),
            Some(&decided.id),
            common::day("2026-10-14"),
        )
        .unwrap();
    assert_eq!(
        fact.outputs["uitgereikte_variant"]["__unknown"],
        json!(true)
    );
}

/// A submission against a copy, recorded before the cell kept the kind and
/// the day of the decision (`received.decision`), still computes: the
/// variant is unknown, and what the copy itself holds is there.
#[test]
fn a_stored_copy_without_its_decision_day_gives_an_unknown_variant() {
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW]);
    let mut school = bare_cell("fictieve_school");
    let decided = decision(&service, &mut school);
    let (_, copied) = objection_to_copy(&service, &school, &decided.id, "2026-10-14");

    let mut stored = serde_json::to_value(&copied).unwrap();
    let decision = stored["received"]
        .as_object_mut()
        .unwrap()
        .remove("decision");
    assert_eq!(
        decision,
        Some(json!({"kind": decided.kind, "recorded_on": "2026-10-13"}))
    );
    let dir = common::cell_tempdir();
    let other = Cell::restore(
        &Disk,
        "fictieve_instantie",
        dir.path(),
        vec![serde_json::from_value(stored).unwrap()],
    )
    .unwrap();
    let outputs = other.submission_outputs(&service, &[], &copied.id).unwrap();
    assert_eq!(
        outputs["bestreden_variant"]["__unknown"],
        json!(true),
        "{outputs:?}"
    );
    assert_eq!(outputs["bestreden_besluit_verleende"], json!(true));
}

/// A hook on a fact reads the variant of the record it refers to: that of a
/// decision, null for a record that has none, such as an application, and
/// unknown when the act refers to no record or the regelwerk the record
/// rests on is not loaded.
#[test]
fn a_hook_on_a_fact_reads_the_variant_of_the_record() {
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW]);
    let mut cell = bare_cell("fictieve_school");
    let decided = decision(&service, &mut cell);
    let mut variant_read = |service: &LawExecutionService, refers_to: Option<&str>| {
        cell.record_fact_referring(
            service,
            &[],
            "wet_algemeen_fictief#0#UITREIKING",
            &Map::new(),
            refers_to,
            common::day("2026-10-14"),
        )
        .unwrap()
        .outputs["uitgereikte_variant"]
            .clone()
    };
    assert_eq!(
        variant_read(&service, Some(&decided.id)),
        json!("wet_algemeen_fictief#TOEKENNING")
    );
    assert_eq!(
        variant_read(&service, decided.refers_to.as_deref()),
        json!(null)
    );
    assert_eq!(variant_read(&service, None)["__unknown"], json!(true));
    let without = service_of(&[GENERAL_LAW]);
    assert_eq!(
        variant_read(&without, Some(&decided.id))["__unknown"],
        json!(true)
    );
}

/// A submission reads the record it refers to as the cell held it when it
/// recorded the submission: an announcement recorded later leaves what the
/// submission gives as it was.
#[test]
fn a_submission_reads_the_referred_record_as_it_was_when_recorded() {
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW]);
    let mut cell = bare_cell("fictieve_school");
    let decided = decision(&service, &mut cell);
    let early = objection(&service, &mut cell, &decided.id, "2026-10-14");
    let before = cell.submission_outputs(&service, &[], &early.id).unwrap();
    // The decision is there; the end of the period, which its announcement
    // gives, is not yet, so whether the objection is in time is unknown.
    assert_eq!(
        before["bestreden_besluit_verleende"],
        json!(true),
        "{before:?}"
    );
    assert_eq!(before["tijdig"]["__unknown"], json!(true), "{before:?}");

    cell.announce(
        &service,
        &[],
        &decided.id,
        &Map::new(),
        common::day("2026-10-15"),
    )
    .unwrap();
    let after = cell.submission_outputs(&service, &[], &early.id).unwrap();
    assert_eq!(after, before);
}

/// A submission against a copy of another cell's decision reads the same
/// record when it is recorded and when it is computed again: the decision
/// value the copy holds, and what the copy's announcement held, which the
/// submission keeps (`received.announced`).
#[test]
fn a_hook_on_a_submission_reads_a_copied_decision_and_its_announcement() {
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW]);
    let mut school = bare_cell("fictieve_school");
    let decided = announced_decision(&service, &mut school);
    let copy = school.afschrift(&service, &[], &decided.id).unwrap();

    let mut other = bare_cell("fictieve_instantie");
    let in_time = other
        .record_submission(
            &service,
            &[],
            "wet_algemeen_fictief",
            "2",
            Some(Reference::Received(&copy)),
            &Map::new(),
            common::day("2026-11-24"),
        )
        .unwrap();
    let received = in_time.received.as_ref().unwrap();
    assert_eq!(
        received.announced.as_ref().unwrap()["termijn_einde"],
        json!("2026-11-24")
    );
    let outputs = other
        .submission_outputs(&service, &[], &in_time.id)
        .unwrap();
    assert_eq!(outputs["tijdig"], json!(true), "{outputs:?}");
    assert_eq!(outputs["bestreden_besluit_verleende"], json!(true));
}

/// The cell keeps a copy of another cell's decision only in a field of type
/// `decision`, so a submission without one cannot refer to such a copy: it
/// could not read the copy again when it is computed again.
#[test]
fn a_submission_without_a_decision_field_cannot_refer_to_a_copy() {
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW]);
    let mut school = bare_cell("fictieve_school");
    let decided = announced_decision(&service, &mut school);
    let copy = school.afschrift(&service, &[], &decided.id).unwrap();

    let mut other = bare_cell("fictieve_instantie");
    let err = other
        .record_submission(
            &service,
            &[],
            "wet_verlof_fictief",
            "1",
            Some(Reference::Received(&copy)),
            &object_map(json!({"dagen": 2})),
            common::day("2026-11-24"),
        )
        .unwrap_err();
    let Error::Refused(message) = &err else {
        panic!("expected a refusal, got {err:?}");
    };
    assert!(
        message.contains("holds no field of type decision")
            && message.contains(&format!("the copy of '{}'", decided.id)),
        "{message}"
    );
    assert!(other.grams().is_empty());
}

/// The same application in a regelwerk below schema v0.10.0, where no hook
/// reads the record a submission refers to.
const OLD_LAW: &str = r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.9.0/schema/v0.9.0/schema.json
$id: wet_oud_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Het hoofd verleent op aanvraag verlof.
    machine_readable:
      execution:
        produces:
          - type: AANVRAAG
            parameters: [dagen]
          - type: BESCHIKKING
            outputs: [verlof_verleend]
        parameters:
          - {name: dagen, type: number}
        output:
          - {name: verlof_verleend, type: boolean}
        actions:
          - output: verlof_verleend
            value: {operation: LESS_THAN_OR_EQUAL, subject: $dagen, value: 3}
"#;

/// Below schema v0.10.0 no hook reads the record a submission refers to,
/// so a submission without a field of type `decision` still refers to a
/// copy and reads nothing of it, when it is recorded and when it is
/// computed again.
#[test]
fn below_v0_10_0_a_submission_without_a_decision_field_refers_to_a_copy() {
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW, OLD_LAW]);
    let mut school = bare_cell("fictieve_school");
    let decided = announced_decision(&service, &mut school);
    let copy = school.afschrift(&service, &[], &decided.id).unwrap();

    let mut other = bare_cell("fictieve_instantie");
    let recorded = other
        .record_submission(
            &service,
            &[],
            "wet_oud_fictief",
            "1",
            Some(Reference::Received(&copy)),
            &object_map(json!({"dagen": 2})),
            common::day("2026-11-24"),
        )
        .unwrap();
    assert_eq!(recorded.received.as_ref().unwrap().id, decided.id);
    let outputs = other
        .submission_outputs(&service, &[], &recorded.id)
        .unwrap();
    assert_eq!(outputs, recorded.outputs.clone().into_iter().collect());
}
