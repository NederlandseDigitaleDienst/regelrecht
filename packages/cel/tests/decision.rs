//! A cell decides on an application under a small fictional law (RFC-046):
//! a norm the law leaves to the deciding authority per case, a regulation
//! that fills it for some cases and is silent for others, and what a stage
//! requires of the cell.

// Test helpers outside a `#[test]` fn may unwrap and panic too; that is how
// a failing fixture reports itself.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{bare_cell, object_map, service_of};

use chrono::NaiveDate;
use regelrecht_cel::{Error, Source, decision};
use regelrecht_engine::LawExecutionService;
use serde_json::{Map, Value, json};

/// A procedure for a beschikking, with a stage for the application.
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

/// Article 1 establishes an application and decides on it, two things it
/// produces; the head judges per case whether the ground applies.
const SPECIAL_LAW: &str = r#"
$id: wet_verlof_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Het hoofd verleent op aanvraag verlof.
    machine_readable:
      open_terms:
        - id: grond_aanwezig
          type: boolean
          decided_per_case_by: het hoofd
      execution:
        produces:
          - type: AANVRAAG
            requests: wet_verlof_fictief#1
            parameters: [dagen]
          - type: BESCHIKKING
            outputs: [verlof_verleend]
        parameters:
          - {name: dagen, type: number}
        output:
          - {name: verlof_verleend, type: boolean}
        actions:
          - output: verlof_verleend
            value: $grond_aanwezig
"#;

/// A regulation that grants the ground for a short leave, and leaves a
/// longer one to the head, with an open term of its own (RFC-048 §2).
const POLICY: &str = r#"
$id: beleid_verlof_fictief
regulatory_layer: UITVOERINGSBELEID
publication_date: '2026-01-01'
valid_from: '2026-01-01'
url: https://example.org/beleid
articles:
  - number: '1'
    text: Bij ten hoogste drie dagen is de grond aanwezig.
    machine_readable:
      open_terms:
        - id: grond_aanwezig_volgens_hoofd
          type: boolean
          decided_per_case_by: het hoofd
      implements:
        - {law: wet_verlof_fictief, article: '1', open_term: grond_aanwezig}
      execution:
        parameters:
          - {name: dagen, type: number}
        output:
          - {name: grond_aanwezig, type: boolean}
        actions:
          - output: grond_aanwezig
            value:
              operation: IF
              cases:
                - when: {operation: LESS_THAN_OR_EQUAL, subject: $dagen, value: 3}
                  then: true
              default: $grond_aanwezig_volgens_hoofd
"#;

const LAW: &str = "wet_verlof_fictief";
const ON: &str = "2026-10-13";

fn day() -> NaiveDate {
    common::day(ON)
}

/// Record an application for `dagen` days and decide on it with `supplied`:
/// the decision, and the findings it used ([`Cell::findings`]).
fn decide(
    service: &LawExecutionService,
    dagen: i64,
    supplied: Value,
) -> Result<(regelrecht_cel::Gram, Vec<String>), Error> {
    let mut cell = bare_cell("fictieve_school");
    let app = cell
        .record_submission(
            service,
            &[],
            LAW,
            "1",
            None,
            &object_map(json!({"dagen": dagen})),
            day(),
        )
        .unwrap();
    cell.decide(
        service,
        &[],
        LAW,
        "1",
        &app.id,
        &Map::new(),
        &object_map(supplied),
        day(),
    )
    .map(|mut grams| grams.remove(0))
    .map(|gram| {
        let findings = cell.findings(service, &[], &gram.id).unwrap();
        (gram, findings)
    })
}

#[test]
fn the_policy_fills_the_term_and_names_the_heads_finding() {
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW, POLICY]);
    let shape = decision::derive(&service, LAW, "1", day()).unwrap();
    assert!(shape.input("grond_aanwezig").is_none());
    assert!(shape.filled("grond_aanwezig"));
    let cell = bare_cell("fictieve_school");
    let by = cell.authority();
    assert!(shape.finding("grond_aanwezig", by).is_none());
    let own = shape.finding("grond_aanwezig_volgens_hoofd", by).unwrap();
    assert_eq!(own.declared_by(), "beleid_verlof_fictief#1");
    // No regulation names who answers it: whoever executes the policy does.
    assert!(own.answered_by.is_empty());
}

/// The policy names another authority on its own term (`competent_authority`):
/// the finding is that authority's, not the cell's.
fn policy_answered_by(authority: &str) -> String {
    POLICY.replace(
        "          decided_per_case_by: het hoofd\n      implements:",
        &format!(
            "          decided_per_case_by: het hoofd\n          competent_authority:\n            \
             name: {authority}\n      implements:"
        ),
    )
}

#[test]
fn a_finding_another_authority_answers_is_refused() {
    let policy = policy_answered_by("de leerplichtambtenaar");
    assert_ne!(policy, POLICY);
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW, &policy]);
    let shape = decision::derive(&service, LAW, "1", day()).unwrap();
    let cell = bare_cell("fictieve_school");
    let own = shape
        .terms
        .iter()
        .find(|t| t.id == "grond_aanwezig_volgens_hoofd")
        .unwrap();
    assert!(own.asks_finding());
    assert!(!own.answers(cell.authority()));
    assert!(
        shape
            .finding("grond_aanwezig_volgens_hoofd", cell.authority())
            .is_none()
    );
    let e = decide(&service, 5, json!({"grond_aanwezig_volgens_hoofd": true})).unwrap_err();
    assert!(
        matches!(&e, Error::Refused(m) if m.contains("answered by 'de leerplichtambtenaar'")),
        "{e}"
    );
}

#[test]
fn a_finding_the_cell_answers_by_name_is_taken() {
    // The cell is "Testcel" (common::cell_tempdir): named, it answers.
    let policy = policy_answered_by("Testcel");
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW, &policy]);
    let (gram, findings) =
        decide(&service, 5, json!({"grond_aanwezig_volgens_hoofd": true})).unwrap();
    assert_eq!(gram.outputs["verlof_verleend"], json!(true));
    assert_eq!(findings, ["grond_aanwezig_volgens_hoofd"]);
}

#[test]
fn where_the_policy_leaves_the_case_to_the_head_his_finding_decides() {
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW, POLICY]);
    let (gram, findings) =
        decide(&service, 5, json!({"grond_aanwezig_volgens_hoofd": false})).unwrap();
    assert_eq!(gram.outputs["verlof_verleend"], json!(false));
    assert_eq!(gram.fields["grond_aanwezig"], json!(false));
    assert_eq!(gram.fields["grond_aanwezig_volgens_hoofd"], json!(false));
    assert_eq!(findings, ["grond_aanwezig_volgens_hoofd"]);

    // Without the finding, nothing decides the norm for this case.
    let e = decide(&service, 5, json!({})).unwrap_err();
    assert!(
        matches!(&e, Error::Engine(m) if m.to_string().contains("decided per case by het hoofd")),
        "{e}"
    );
}

#[test]
fn a_finding_on_a_term_the_policy_fills_is_refused() {
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW, POLICY]);
    // No judgement of the head steps in where the policy fills the term
    // (RFC-048 §2).
    let e = decide(&service, 2, json!({"grond_aanwezig": false})).unwrap_err();
    assert!(
        matches!(&e, Error::Refused(m) if m.contains("is filled by the policy")),
        "{e}"
    );
    let (gram, findings) = decide(&service, 2, json!({})).unwrap();
    assert_eq!(gram.outputs["verlof_verleend"], json!(true));
    assert_eq!(gram.fields["grond_aanwezig"], json!(true));
    assert!(findings.is_empty(), "{:?}", findings);
}

#[test]
fn a_stage_of_the_application_that_requires_more_than_a_date_is_a_setup_error() {
    let general = GENERAL_LAW.replace(
        "requires: [{name: aanvraag_datum, type: date}]",
        "requires: [{name: kanaal, type: string}]",
    );
    let service = service_of(&[&general, SPECIAL_LAW]);
    let mut cell = bare_cell("fictieve_school");
    let e = cell
        .record_submission(
            &service,
            &[],
            LAW,
            "1",
            None,
            &object_map(json!({"dagen": 2})),
            day(),
        )
        .unwrap_err();
    assert!(
        matches!(&e, Error::Setup(m) if m.contains("requires 'kanaal'") && m.contains("only a date")),
        "{e}"
    );
    assert!(cell.grams().is_empty());
}

/// [`GENERAL_LAW`] with a stage BEKENDMAKING that requires `later`, the
/// stage BESLUIT requiring `earlier` and a hook on BESLUIT that gives
/// `given`.
fn announced(earlier: &str, later: &str, given: &str) -> String {
    GENERAL_LAW
        .replace(
            "requires: [{name: besluit_datum, type: date}]",
            &format!("requires: [{{name: {earlier}, type: date}}]"),
        )
        .replace(
            "      - name: BEKENDMAKING\n",
            &format!("      - name: BEKENDMAKING\n        requires: [{{name: {later}, type: date}}]\n"),
        )
        .replace(
            "          - {name: motivering_vereist, type: boolean}\n        actions:\n          - {output: motivering_vereist, value: true}",
            &format!(
                "          - {{name: {given}, type: date}}\n        actions:\n          - {{output: {given}, value: '2026-10-20'}}"
            ),
        )
}

#[test]
fn a_later_stage_takes_a_date_an_earlier_stages_hook_gives() {
    let general = announced("besluit_datum", "bekendmaking_datum", "bekendmaking_datum");
    let service = service_of(&[&general, SPECIAL_LAW]);
    let shape = decision::derive(&service, LAW, "1", day()).unwrap();
    assert_eq!(
        shape.input("besluit_datum").map(|i| &i.source),
        Some(&Source::Cell)
    );
    assert_eq!(
        shape.input("bekendmaking_datum").map(|i| &i.source),
        Some(&Source::Stage)
    );
    // Deciding, the stage BEKENDMAKING runs on the hook's date, not on the
    // day of the decision, and the decision keeps it among its fields.
    let (decided, _) = decide(&service, 2, json!({"grond_aanwezig": true})).unwrap();
    assert_eq!(decided.fields["besluit_datum"], json!(ON));
    assert_eq!(decided.fields["bekendmaking_datum"], json!("2026-10-20"));
}

/// A null from the hook is no date: the later stage lacks it, so the
/// decision is not taken, rather than taken with periods that run from
/// nothing.
#[test]
fn a_later_stage_does_not_run_on_a_null_date_an_earlier_stages_hook_gives() {
    let general = announced("besluit_datum", "bekendmaking_datum", "bekendmaking_datum")
        .replace(
            "{name: bekendmaking_datum, type: date}\n        actions:",
            "{name: bekendmaking_datum, type: date, nullable: true}\n        actions:",
        )
        .replace(
            "{output: bekendmaking_datum, value: '2026-10-20'}",
            "{output: bekendmaking_datum, value: null}",
        );
    assert!(general.contains("value: null"), "{general}");
    let service = service_of(&[&general, SPECIAL_LAW]);
    let shape = decision::derive(&service, LAW, "1", day()).unwrap();
    assert_eq!(
        shape.input("bekendmaking_datum").map(|i| &i.source),
        Some(&Source::Stage)
    );
    let e = decide(&service, 2, json!({"grond_aanwezig": true})).unwrap_err();
    assert!(e.to_string().contains("requires bekendmaking_datum"), "{e}");
}

#[test]
fn two_stages_that_require_one_date_name_a_hook_gives_is_a_setup_error() {
    let general = announced("x", "x", "x");
    let service = service_of(&[&general, SPECIAL_LAW]);
    let e = decision::derive(&service, LAW, "1", day()).unwrap_err();
    let Error::Setup(message) = &e else {
        panic!("not a setup error: {e}");
    };
    assert_eq!(
        message,
        "beschikking stage BEKENDMAKING and beschikking stage BESLUIT both require 'x', \
         and a hook of beschikking stage BESLUIT or of a later stage gives it: those are \
         two different dates, which the rulework must give two names"
    );
}

#[test]
fn two_stages_that_require_one_date_name_no_hook_gives_take_it_from_the_cell() {
    // The hook on BESLUIT gives another name: `x` is the day of the decision
    // at both stages, one date under one name.
    let general = announced("x", "x", "y");
    let service = service_of(&[&general, SPECIAL_LAW]);
    let shape = decision::derive(&service, LAW, "1", day()).unwrap();
    assert_eq!(shape.input("x").map(|i| &i.source), Some(&Source::Cell));
}

/// The application holds the parameters its item lists, and the hooks on
/// it; a parameter of the article it does not list is no field of it, and
/// the decision asks it of the deciding authority (RFC-045 §5).
#[test]
fn the_application_holds_what_its_item_lists() {
    let special = SPECIAL_LAW.replace(
        "          - {name: dagen, type: number}\n        output:",
        "          - {name: dagen, type: number}\n          - {name: reden, type: string}\n        output:",
    );
    assert_ne!(special, SPECIAL_LAW);
    let service = service_of(&[GENERAL_LAW, &special]);
    let application = regelrecht_cel::shape::derive(&service, LAW, "1", day()).unwrap();
    let names: Vec<&str> = application.fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["dagen"]);
    assert_eq!(
        application.requests.as_deref(),
        Some("wet_verlof_fictief#1")
    );
    let shape = decision::derive(&service, LAW, "1", day()).unwrap();
    assert_eq!(shape.input("dagen").unwrap().source, Source::Application);
    assert_eq!(shape.input("reden").unwrap().source, Source::Supplied);
}

#[test]
fn what_the_authority_gives_splits_into_what_it_supplies_and_its_findings() {
    let special = SPECIAL_LAW.replace(
        "          - {name: dagen, type: number}\n        output:",
        "          - {name: dagen, type: number}\n          - {name: reden, type: string}\n        output:",
    );
    let service = service_of(&[GENERAL_LAW, &special]);
    let shape = decision::derive(&service, LAW, "1", day()).unwrap();
    let given = object_map(json!({"reden": "ziek", "grond_aanwezig": true, "dagen": 9}));
    let (supplied, findings) = shape.split(&given);
    assert_eq!(
        supplied.keys().collect::<Vec<_>>(),
        ["dagen", "reden"],
        "a parameter of the decision is supplied"
    );
    assert_eq!(findings.keys().collect::<Vec<_>>(), ["grond_aanwezig"]);
    // The split decides nothing: the parameter the application holds is
    // refused as one when the cell decides.
    let mut cell = bare_cell("fictieve_school");
    let app = cell
        .record_submission(
            &service,
            &[],
            LAW,
            "1",
            None,
            &object_map(json!({"dagen": 2})),
            day(),
        )
        .unwrap();
    let err = cell
        .decide(
            &service,
            &[],
            LAW,
            "1",
            &app.id,
            &supplied,
            &findings,
            day(),
        )
        .unwrap_err();
    assert!(
        err.to_string()
            .contains("'dagen' of the decision of wet_verlof_fictief#1 comes from the application"),
        "{err}"
    );
    let (supplied, findings) = shape.split(&object_map(
        json!({"reden": "ziek", "grond_aanwezig": true}),
    ));
    let gram = cell
        .decide(
            &service,
            &[],
            LAW,
            "1",
            &app.id,
            &supplied,
            &findings,
            day(),
        )
        .unwrap()
        .remove(0);
    assert_eq!(gram.fields["reden"], "ziek");
}

/// Article 1 decides; article 2 establishes the application and asks for
/// the decision of article 1 with `requests`.
const SPLIT_LAW: &str = r#"
$id: wet_verlof_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Het hoofd verleent verlof.
    machine_readable:
      execution:
        produces:
          - type: BESCHIKKING
            outputs: [verlof_verleend]
        parameters:
          - {name: dagen, type: number}
        output:
          - {name: verlof_verleend, type: boolean}
        actions:
          - output: verlof_verleend
            value: {operation: LESS_THAN_OR_EQUAL, subject: $dagen, value: 3}
  - number: '2'
    text: Verlof wordt aangevraagd bij het hoofd.
    machine_readable:
      execution:
        produces:
          - type: AANVRAAG
            requests: wet_verlof_fictief#1
            parameters: [dagen]
            outputs: [aangevraagd]
        parameters:
          - {name: dagen, type: number}
        output:
          - {name: aangevraagd, type: boolean}
        actions:
          - {output: aangevraagd, value: true}
"#;

#[test]
fn a_decision_is_taken_on_the_application_that_requests_it_from_another_article() {
    let service = service_of(&[GENERAL_LAW, SPLIT_LAW]);
    let shape = decision::derive(&service, LAW, "1", day()).unwrap();
    assert_eq!(shape.application.as_deref(), Some("wet_verlof_fictief#2"));
    let mut cell = bare_cell("fictieve_school");
    let app = cell
        .record_submission(
            &service,
            &[],
            LAW,
            "2",
            None,
            &object_map(json!({"dagen": 2})),
            day(),
        )
        .unwrap();
    let gram = cell
        .decide(
            &service,
            &[],
            LAW,
            "1",
            &app.id,
            &Map::new(),
            &Map::new(),
            day(),
        )
        .unwrap()
        .remove(0);
    assert_eq!(gram.refers_to.as_deref(), Some(app.id.as_str()));
    assert_eq!(gram.basis, "wet_verlof_fictief#1");
    assert_eq!(gram.outputs["verlof_verleend"], json!(true));
}

#[test]
fn an_application_for_a_decision_of_a_law_that_is_not_loaded_is_refused_when_recorded() {
    let split = SPLIT_LAW.replace(
        "requests: wet_verlof_fictief#1",
        "requests: wet_elders_fictief#4",
    );
    let service = service_of(&[GENERAL_LAW, &split]);
    let mut cell = bare_cell("fictieve_school");
    let e = cell
        .record_submission(
            &service,
            &[],
            LAW,
            "2",
            None,
            &object_map(json!({"dagen": 2})),
            day(),
        )
        .unwrap_err();
    assert!(
        e.to_string()
            .contains("requests the decision of wet_elders_fictief#4"),
        "{e}"
    );
    // And no application asks for the decision of article 1.
    let e = decision::derive(&service, LAW, "1", day()).unwrap_err();
    assert!(e.to_string().contains("no application asks"), "{e}");
}

#[test]
fn an_application_whose_decision_cannot_be_derived_is_still_recorded() {
    // A second article asks for the same decision, so the decision of
    // article 1 cannot be derived; the application is still recorded.
    let second = r#"
  - number: '3'
    text: Verlof wordt ook aangevraagd bij de directie.
    machine_readable:
      execution:
        produces:
          - type: AANVRAAG
            requests: wet_verlof_fictief#1
            parameters: [dagen]
        parameters:
          - {name: dagen, type: number}
"#;
    let split = format!("{SPLIT_LAW}{}", second.trim_start_matches('\n'));
    let service = service_of(&[GENERAL_LAW, &split]);
    let e = decision::derive(&service, LAW, "1", day()).unwrap_err();
    assert!(e.to_string().contains("several applications"), "{e}");
    let mut cell = bare_cell("fictieve_school");
    let app = cell
        .record_submission(
            &service,
            &[],
            LAW,
            "2",
            None,
            &object_map(json!({"dagen": 2})),
            day(),
        )
        .unwrap();
    assert_eq!(app.kind, "AANVRAAG");
    assert_eq!(cell.grams().len(), 1);
}

/// Data derived for the decision (an output the decision item lists under
/// `derived`, RFC-045 §1) is computed at every stage of the decision, so a hook
/// that reads it as a parameter gets it from the execution: it is no input of
/// the decision.
#[test]
fn a_hook_that_reads_derived_data_asks_nothing_for_it() {
    let special = SPECIAL_LAW
        .replace(
            "            outputs: [verlof_verleend]\n",
            "            outputs: [verlof_verleend]\n            derived: [dagen_gevraagd]\n",
        )
        .replace(
            "          - {name: verlof_verleend, type: boolean}\n        actions:",
            "          - {name: verlof_verleend, type: boolean}\n          - {name: dagen_gevraagd, type: number}\n        actions:\n          - {output: dagen_gevraagd, value: $dagen}",
        );
    assert_ne!(special, SPECIAL_LAW);
    let general = format!(
        "{GENERAL_LAW}{}",
        r#"  - number: '2'
    text: Bij het besluit wordt het aantal dagen vermeld.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {legal_character: BESCHIKKING, stage: BEKENDMAKING}
      execution:
        parameters:
          - {name: dagen_gevraagd, type: number}
        output:
          - {name: dagen_vermeld, type: number}
        actions:
          - {output: dagen_vermeld, value: $dagen_gevraagd}
"#
    );
    let service = service_of(&[&general, &special, POLICY]);
    let shape = decision::derive(&service, LAW, "1", day()).unwrap();
    assert!(
        shape.input("dagen_gevraagd").is_none(),
        "{:?}",
        shape.inputs
    );
    assert_eq!(shape.outputs, ["verlof_verleend"]);
    let (gram, _) = decide(&service, 2, json!({})).unwrap();
    assert_eq!(gram.outputs["dagen_vermeld"], json!(2));
    assert!(!gram.fields.contains_key("dagen_gevraagd"));
}

/// A judgement that may be absent and that the head leaves out is not in
/// the chronolexogram, and no finding: the head found nothing.
#[test]
fn a_judgement_left_out_is_no_finding() {
    let special = SPECIAL_LAW
        .replace(
            "          decided_per_case_by: het hoofd\n",
            "          required: false\n          decided_per_case_by: het hoofd\n",
        )
        .replace(
            "          - {name: verlof_verleend, type: boolean}",
            "          - {name: verlof_verleend, type: boolean, nullable: true}",
        );
    assert_ne!(special, SPECIAL_LAW);
    let service = service_of(&[GENERAL_LAW, &special]);
    let (gram, findings) = decide(&service, 5, json!({})).unwrap();
    assert!(
        !gram.fields.contains_key("grond_aanwezig"),
        "{:?}",
        gram.fields
    );
    assert!(findings.is_empty(), "{:?}", findings);
}

/// A hook on every application that names its receipt as the moment
/// (Awb 4:13), and an article that decides on it by the day of receipt.
const RECEIPT_LAW: &str = r#"
$id: wet_ontvangst_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Het hoofd verleent op aanvraag verlof, als de aanvraag op tijd is ontvangen.
    machine_readable:
      execution:
        produces:
          - type: AANVRAAG
            requests: wet_ontvangst_fictief#1
            parameters: []
          - type: BESCHIKKING
            outputs: [ontvangen_op]
        parameters:
          - {name: datum_ontvangst, type: date}
        output:
          - {name: ontvangen_op, type: date}
        actions:
          - {output: ontvangen_op, value: $datum_ontvangst}
  - number: '2'
    text: De termijn loopt vanaf de ontvangst van de aanvraag.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {submission: AANVRAAG}
      execution:
        produces:
          moment:
            parameter: datum_ontvangst
            legal_basis: {law: Wet ontvangst fictief, article: '2'}
        parameters:
          - {name: datum_ontvangst, type: date, required: false}
        output:
          - {name: ontvangst_gezien, type: boolean}
        actions:
          - {output: ontvangst_gezien, value: true}
"#;

#[test]
fn the_decision_takes_the_moment_of_the_application() {
    let service = service_of(&[GENERAL_LAW, RECEIPT_LAW]);
    let shape = decision::derive(&service, "wet_ontvangst_fictief", "1", day()).unwrap();
    assert_eq!(
        shape.input("datum_ontvangst").map(|i| &i.source),
        Some(&Source::Application)
    );
    let mut cell = bare_cell("fictieve_school");
    let app = cell
        .record_submission(
            &service,
            &[],
            "wet_ontvangst_fictief",
            "1",
            None,
            &Map::new(),
            day(),
        )
        .unwrap();
    let later = day().succ_opt().unwrap();
    let gram = cell
        .decide(
            &service,
            &[],
            "wet_ontvangst_fictief",
            "1",
            &app.id,
            &Map::new(),
            &Map::new(),
            later,
        )
        .unwrap()
        .remove(0);
    assert_eq!(gram.outputs["ontvangen_op"], json!(ON));
}
