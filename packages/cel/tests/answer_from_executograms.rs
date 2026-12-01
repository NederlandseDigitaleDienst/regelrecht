//! An open term that a reduction answers from executograms, facts that refer
//! to no submission (RFC-051, RFC-048), with the deciding authority's own
//! judgement where the cell is silent. The case is leave outside the school
//! holidays.
//!
//! Whether leave falls outside the school holidays (art. 13a of the
//! fictional school leave act, after the Leerplichtwet 1969) follows from
//! what the school recorded and the law, not from a judgement of the head
//! (RFC-051). A fictional holidays regulation (after the Regeling
//! vaststelling schoolvakanties 2025–2030) fixes the kerst- and
//! zomervakantie, the last per region; the region follows from the province
//! where the school is established, an executogram in its own chronicle.
//! The regulation knows only the three provinces and the school years
//! 2026–2027 and 2027–2028 the tests use; the herfst-
//! and voorjaarsvakantie are a rule of the school, in its own policy, one
//! version per school year. The head's policy binds the open term to the
//! answer of the cell of OBS De Klimop, which gives it with its reduction
//! (RFC-048).

// Test helpers outside a `#[test]` fn may unwrap and panic too; that is how
// a failing fixture reports itself.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{answered, day, object_map};

use std::path::Path;

use regelrecht_cel::{Cell, Error, Gram};
use regelrecht_engine::LawExecutionService;
use serde_json::{Map, json};

const LAW: &str = "test_school_leave_act";
const ARTICLE: &str = "13a";
const RECORDING_ACTOR: &str = "obs_de_klimop";
const REGELING: &str = "test_school_holidays_regulation";
const ROOSTER: &str = "fictief_beleid_vakantierooster_obs_de_klimop";
const PROFESSION: &str = "specifieke_aard_beroep_ouder";
const OUTSIDE_HOLIDAYS: &str = "verlof_valt_buiten_schoolvakanties";
/// The head's judgement on it where the cell is silent: an open term of his
/// policy (art. 4, RFC-048 §2).
const OUTSIDE_HOLIDAYS_HEAD: &str = "verlof_valt_buiten_schoolvakanties_volgens_hoofd";
const HOLIDAYS: &str = "reductie_verlof_valt_buiten_schoolvakanties";

/// The school leave act, the general act, the holidays regulation and the
/// school's policies from the fixtures.
fn service() -> LawExecutionService {
    service_with(&[])
}

/// [`service`], with the versions `extra` loaded as well.
fn service_with(extra: &[String]) -> LawExecutionService {
    let mut service = LawExecutionService::new();
    let laws = [
        format!("regulation/nl/wet/{LAW}"),
        "regulation/nl/wet/test_general_administrative_act".to_string(),
        // The day of announcement comes from the school's policy (Awb 3:41).
        "regulation/nl/uitvoeringsbeleid/fictief_beleid_bekendmaking_obs_de_klimop".to_string(),
        format!("regulation/nl/ministeriele_regeling/{REGELING}"),
        "regulation/nl/uitvoeringsbeleid/fictief_beleid_schooljaar_obs_de_klimop".to_string(),
        "regulation/nl/uitvoeringsbeleid/fictief_beleid_schooljaargrenzen_obs_de_klimop"
            .to_string(),
        format!("regulation/nl/uitvoeringsbeleid/{ROOSTER}"),
        "regulation/nl/uitvoeringsbeleid/fictief_beleid_vestiging_obs_de_klimop".to_string(),
        // The head's policy, which binds the terms to the answers of the
        // school's cell, and the reductions of that cell (RFC-048).
        "regulation/nl/uitvoeringsbeleid/fictief_beleid_vakantieverlof_obs_de_klimop".to_string(),
        common::reduction_dir("reductie_plaats_van_vestiging"),
        common::reduction_dir("reductie_verlof_al_verleend_in_schooljaar"),
        common::reduction_dir(HOLIDAYS),
        // The decisions under an article as aggregates, with what the Awb
        // gives a decision on an objection and the receipt of a ruling.
        common::reduction_dir("reductie_verlof"),
        "regulation/nl/uitvoeringsbeleid/fictief_beleid_verleend_verlof_obs_de_klimop".to_string(),
    ];
    common::load(&mut service, laws);
    for yaml in extra {
        service.load_law(yaml).unwrap();
    }
    service
}

/// A fictional next version of the school's policy, for the school year
/// 2027–2028, from 1 August 2027.
fn rooster_2027() -> String {
    let current = std::fs::read_to_string(common::corpus().join(format!(
        "regulation/nl/uitvoeringsbeleid/{ROOSTER}/2026-08-01.yaml"
    )))
    .unwrap();
    let next = [
        (
            "publication_date: '2026-07-01'",
            "publication_date: '2027-07-01'",
        ),
        ("valid_from: '2026-08-01'", "valid_from: '2027-08-01'"),
        ("value: 2026\n", "value: 2027\n"),
        ("'2026-10-17'", "'2027-10-16'"),
        ("'2026-10-25'", "'2027-10-24'"),
        ("'2027-02-20'", "'2028-02-19'"),
        ("'2027-02-28'", "'2028-02-27'"),
    ]
    .iter()
    .fold(current.clone(), |yaml, (from, to)| {
        assert!(yaml.contains(from), "{from}");
        yaml.replace(from, to)
    });
    assert_ne!(next, current);
    next
}

/// The school's own cell, with all its reductions, and an empty chronicle.
fn school() -> Cell {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("tests/fixtures/corpus/cells/{RECORDING_ACTOR}"));
    Cell::in_memory(RECORDING_ACTOR, dir).unwrap()
}

/// Record that the school is established in `gemeente` of `provincie` since
/// `sinds`, on `on` (an executogram).
fn established(cell: &mut Cell, gemeente: &str, provincie: &str, sinds: &str, on: &str) -> Gram {
    let fact = object_map(json!({ "gemeente": gemeente, "provincie": provincie, "sinds": sinds }));
    cell.record_executogram(
        &service(),
        "fictief_beleid_vestiging_obs_de_klimop#1#vestiging",
        &fact,
        day(on),
    )
    .unwrap()
}

/// The school, established in `gemeente` since 2020, recorded on 1 August
/// 2026.
fn school_in(gemeente: &str, provincie: &str) -> Cell {
    let mut cell = school();
    established(&mut cell, gemeente, provincie, "2020-08-01", "2026-08-01");
    cell
}

/// An application for leave from `first` to `last`, recorded on `on`, with
/// fictional data.
fn applied(cell: &mut Cell, first: &str, last: &str, on: &str) -> Gram {
    let supplied = object_map(json!({
        "bsn_jongere": "999990019",
        "eerste_verlofdag": first,
        "laatste_verlofdag": last,
        "aanvraag_ondertekend": true,
        "naam_aanvrager": "J. Jansen",
        "adres_aanvrager": "Voorbeeldstraat 1",
        "dagtekening": on,
        "gevraagde_beschikking": "vakantieverlof",
    }));
    cell.record_submission(&mut service(), &[], LAW, ARTICLE, None, &supplied, day(on))
        .unwrap()
}

/// The head decides on `application` on `on`, finding only the profession
/// of a parent: whether the leave falls outside the school holidays, and
/// whether it already had leave this school year, the cell answers.
fn decide(cell: &mut Cell, application: &str, on: &str) -> Result<Gram, Error> {
    let findings = object_map(json!({ PROFESSION: true }));
    cell.decide(
        &mut service(),
        &[],
        LAW,
        ARTICLE,
        application,
        &Map::new(),
        &findings,
        day(on),
    )
    .map(|mut grams| grams.remove(0))
}

/// The decision asks the head's finding on whether the leave falls outside
/// the school holidays: the cell was silent, and the head's policy leaves
/// the case to him.
fn asks_the_head(e: &Error) {
    let text = e.to_string();
    assert!(
        matches!(e, Error::Engine(_))
            && text.contains(&format!("'{OUTSIDE_HOLIDAYS_HEAD}'"))
            && text.contains("no judgement was given for this case"),
        "{e}"
    );
}

fn granted(gram: &Gram) -> bool {
    gram.outputs["verlof_verleend"] == json!(true)
}

#[test]
fn an_answer_from_executograms_fills_the_term_without_a_finding() {
    let mut cell = school_in("Utrecht", "Utrecht");
    let app = applied(&mut cell, "2026-12-21", "2026-12-23", "2026-11-02");
    let gram = decide(&mut cell, &app.id, "2026-11-09").unwrap();
    assert!(!granted(&gram));
    // What the engine used: the cell's answer, not a finding of the head.
    assert_eq!(gram.fields[OUTSIDE_HOLIDAYS], json!(false));
    let found = cell.findings(&mut service(), &[], &gram.id).unwrap();
    assert_eq!(found, vec![PROFESSION.to_string()]);

    // In the trace of the decision, the answer is one node, given by the
    // school: its cell, with the reduction and its version; the head's
    // policy filled the term with it.
    let explained = cell.explain(&mut service(), &[], &gram.id).unwrap();
    let trace = explained.trace.as_ref().unwrap();
    let nodes = answered(trace);
    let node = nodes
        .iter()
        .find(|n| n.name == OUTSIDE_HOLIDAYS)
        .unwrap_or_else(|| panic!("{}", trace.render_box_drawing()));
    let answer = node.answer.as_ref().unwrap();
    assert_eq!(answer.answerer, RECORDING_ACTOR);
    assert_eq!(answer.law_id, HOLIDAYS);
    assert_eq!(answer.valid_from, "2026-08-01");
    let rendered = trace.render_box_drawing();
    assert!(
        rendered.contains(&format!("with the answer of {RECORDING_ACTOR}")),
        "{rendered}"
    );

    // Why: the cell's own account runs its reduction, which read the
    // kerstvakantie from the regeling.
    let why = cell
        .explain_answer(&mut service(), &[], &gram.id, OUTSIDE_HOLIDAYS)
        .unwrap();
    assert_eq!(why.len(), 1);
    assert_eq!(why[0].outputs[OUTSIDE_HOLIDAYS].to_string(), "false");
    let reduction = why[0].trace.as_ref().unwrap().render_box_drawing();
    assert!(reduction.contains("2026-12-19"), "{reduction}");
}

#[test]
fn outside_every_period_the_answer_is_true() {
    let mut cell = school_in("Utrecht", "Utrecht");
    let app = applied(&mut cell, "2027-02-01", "2027-02-05", "2026-10-13");
    let gram = decide(&mut cell, &app.id, "2026-10-20").unwrap();
    assert!(granted(&gram), "{:?}", gram.outputs);
    assert_eq!(gram.fields[OUTSIDE_HOLIDAYS], json!(true));
}

#[test]
fn the_answer_follows_an_executogram_the_cell_recorded() {
    // 12 to 16 July 2027: summer in regio Noord (from 10 July), not yet in
    // regio Zuid (from 24 July).
    let mut noord = school_in("Groningen", "Groningen");
    let mut zuid = school_in("Maastricht", "Limburg");
    let leave = |cell: &mut Cell| {
        let app = applied(cell, "2027-07-12", "2027-07-16", "2027-05-31");
        decide(cell, &app.id, "2027-06-01").unwrap()
    };
    assert!(!granted(&leave(&mut noord)));
    assert!(granted(&leave(&mut zuid)));
}

#[test]
fn a_period_from_the_cells_own_policy_counts() {
    let mut cell = school_in("Utrecht", "Utrecht");
    let app = applied(&mut cell, "2026-10-19", "2026-10-23", "2026-09-21");
    let gram = decide(&mut cell, &app.id, "2026-10-01").unwrap();
    assert!(!granted(&gram));
    assert_eq!(gram.fields[OUTSIDE_HOLIDAYS], json!(false));
    // One day of it is enough: 25 October is its last day.
    let app = applied(&mut cell, "2026-10-25", "2026-10-29", "2026-10-01");
    let gram = decide(&mut cell, &app.id, "2026-10-05").unwrap();
    assert_eq!(gram.fields[OUTSIDE_HOLIDAYS], json!(false));
    // The week after is outside it.
    let app = applied(&mut cell, "2026-10-26", "2026-10-30", "2026-10-05");
    assert!(granted(&decide(&mut cell, &app.id, "2026-10-05").unwrap()));
}

#[test]
fn an_executogram_counts_on_the_days_the_answer_is_about() {
    // Utrecht is in regio Midden, whose summer of 2027 starts on 17 July;
    // Maastricht is in regio Zuid, whose summer starts on 24 July. Recorded
    // on 1 April: the school moves to Maastricht on 1 May. The head decides
    // in April on leave in July: the holidays that count are those of the
    // school on the leave days, so those of Zuid.
    let mut cell = school_in("Utrecht", "Utrecht");
    established(
        &mut cell,
        "Maastricht",
        "Limburg",
        "2027-05-01",
        "2027-04-01",
    );
    let app = applied(&mut cell, "2027-07-19", "2027-07-23", "2027-04-10");
    let gram = decide(&mut cell, &app.id, "2027-04-15").unwrap();
    assert!(granted(&gram), "{:?}", gram.outputs);
    assert_eq!(gram.fields[OUTSIDE_HOLIDAYS], json!(true));

    // The cell explains where the school was: the reduction for its
    // vestiging, asked inside the one for the holidays, read the move.
    let why = cell
        .explain_answer(&mut service(), &[], &gram.id, "gemeente_van_vestiging")
        .unwrap();
    assert_eq!(
        why[0].outputs["gemeente_van_vestiging"].to_string(),
        "Maastricht"
    );
    let rendered = why[0].trace.as_ref().unwrap().render_box_drawing();
    // The policy of the head read the executograms, inside the reduction
    // (RFC-048).
    assert!(rendered.contains("$VESTIGINGEN"), "{rendered}");

    // Leave that ends before the move is judged on Utrecht.
    let early = applied(&mut cell, "2027-04-19", "2027-04-23", "2027-04-15");
    let gram = decide(&mut cell, &early.id, "2027-04-15").unwrap();
    let why = cell
        .explain_answer(&mut service(), &[], &gram.id, "gemeente_van_vestiging")
        .unwrap();
    assert_eq!(
        why[0].outputs["gemeente_van_vestiging"].to_string(),
        "Utrecht"
    );
}

#[test]
fn two_executograms_over_the_days_asked_fail_the_decision() {
    // From 1 June 2027 the school is in Maastricht. Leave from 31 May to 4
    // June has two vestigingen, so two regions; the regeling gives one per
    // school, and the decision fails rather than pick one.
    let mut cell = school_in("Utrecht", "Utrecht");
    established(
        &mut cell,
        "Maastricht",
        "Limburg",
        "2027-06-01",
        "2027-04-01",
    );
    let app = applied(&mut cell, "2027-05-31", "2027-06-04", "2027-04-10");
    let e = decide(&mut cell, &app.id, "2027-04-15").unwrap_err();
    assert!(
        matches!(&e, Error::Engine(m) if m.to_string().contains("ONLY")),
        "{e}"
    );
}

#[test]
fn a_period_the_policy_does_not_cover_leaves_it_to_the_finding() {
    // The policy in force knows the herfst- and voorjaarsvakantie of
    // 2026–2027 only. For leave in 2027–2028 the cell does not know them and
    // is silent, so the head judges as without the reduction.
    let mut cell = school_in("Utrecht", "Utrecht");
    let app = applied(&mut cell, "2028-02-07", "2028-02-11", "2027-07-01");
    let e = decide(&mut cell, &app.id, "2027-07-05").unwrap_err();
    asks_the_head(&e);
    let findings = object_map(json!({ PROFESSION: true, OUTSIDE_HOLIDAYS_HEAD: false }));
    let gram = cell
        .decide(
            &mut service(),
            &[],
            LAW,
            ARTICLE,
            &app.id,
            &Map::new(),
            &findings,
            day("2027-07-05"),
        )
        .unwrap()
        .remove(0);
    assert!(!granted(&gram));
    let found = cell.findings(&mut service(), &[], &gram.id).unwrap();
    assert!(
        found.contains(&OUTSIDE_HOLIDAYS_HEAD.to_string()),
        "{found:?}"
    );
}

#[test]
fn without_the_executogram_the_cell_is_silent_and_the_authority_finds() {
    let mut cell = school();
    let app = applied(&mut cell, "2027-02-01", "2027-02-05", "2026-10-13");
    let e = decide(&mut cell, &app.id, "2026-10-20").unwrap_err();
    asks_the_head(&e);
}

#[test]
fn two_executograms_from_the_same_day_are_refused() {
    let mut cell = school_in("Utrecht", "Utrecht");
    established(
        &mut cell,
        "Maastricht",
        "Limburg",
        "2020-08-01",
        "2026-08-01",
    );
    let app = applied(&mut cell, "2027-02-01", "2027-02-05", "2026-10-13");
    let e = decide(&mut cell, &app.id, "2026-10-20").unwrap_err();
    assert!(
        matches!(&e, Error::Engine(m) if m.to_string().contains("ONLY")),
        "{e}"
    );
}

#[test]
fn another_period_from_the_cells_own_policy_counts() {
    let mut cell = school_in("Utrecht", "Utrecht");
    let app = applied(&mut cell, "2027-02-22", "2027-02-26", "2026-11-02");
    let gram = decide(&mut cell, &app.id, "2026-11-09").unwrap();
    assert!(!granted(&gram));
    assert_eq!(gram.fields[OUTSIDE_HOLIDAYS], json!(false));
}

#[test]
fn a_period_of_the_previous_year_runs_into_the_next() {
    // 30 August to 3 September 2027 falls in schooljaar 2027–2028, and in
    // regio Zuid still in the summer of 2027 (until 5 September). In regio
    // Noord that summer ended on 22 August. Decided in August 2027, the
    // school's policy for 2027–2028 is in force.
    let next = [rooster_2027()];
    let outside = |gemeente: &str, provincie: &str| {
        let mut cell = school_in(gemeente, provincie);
        let app = applied(&mut cell, "2027-08-30", "2027-09-03", "2027-08-02");
        let findings = object_map(json!({ PROFESSION: true }));
        let gram = cell
            .decide(
                &mut service_with(&next),
                &[],
                LAW,
                ARTICLE,
                &app.id,
                &Map::new(),
                &findings,
                day("2027-08-06"),
            )
            .unwrap()
            .remove(0);
        gram.fields[OUTSIDE_HOLIDAYS].clone()
    };
    assert_eq!(outside("Maastricht", "Limburg"), json!(false));
    assert_eq!(outside("Groningen", "Groningen"), json!(true));
}

#[test]
fn the_policy_version_in_force_gives_the_periods_of_its_year() {
    // In force from 1 August 2027, the policy for 2027–2028 puts the
    // herfstvakantie on 16 to 24 October 2027.
    let next = [rooster_2027()];
    let mut cell = school_in("Utrecht", "Utrecht");
    let app = applied(&mut cell, "2027-10-18", "2027-10-22", "2027-09-01");
    let findings = object_map(json!({ PROFESSION: true }));
    let gram = cell
        .decide(
            &mut service_with(&next),
            &[],
            LAW,
            ARTICLE,
            &app.id,
            &Map::new(),
            &findings,
            day("2027-09-06"),
        )
        .unwrap()
        .remove(0);
    assert_eq!(gram.fields[OUTSIDE_HOLIDAYS], json!(false));
}

#[test]
fn a_sandbox_keeps_the_executograms_and_answers_as_the_cell() {
    let mut cell = school_in("Utrecht", "Utrecht");
    let app = applied(&mut cell, "2026-12-21", "2026-12-23", "2026-11-02");
    let mut sandbox = cell.sandbox();
    assert_eq!(sandbox.grams(), cell.grams());
    let gram = decide(&mut sandbox, &app.id, "2026-11-09").unwrap();
    assert_eq!(gram.fields[OUTSIDE_HOLIDAYS], json!(false));
    // A move recorded in the sandbox stays out of the cell.
    established(
        &mut sandbox,
        "Groningen",
        "Groningen",
        "2026-11-10",
        "2026-11-10",
    );
    assert_eq!(cell.grams().len(), 2);
}
