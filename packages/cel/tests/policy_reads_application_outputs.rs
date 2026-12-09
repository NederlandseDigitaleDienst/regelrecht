//! A policy that fills a term of the decision reads what a hook on the
//! application concluded when it came in (`decision::derive`), under a small
//! fictional law. Art. 1 of the law lets the body grant a card on
//! application, as far as it uses its power to (an open term). The body's
//! policy says how: art. 2 fires as a hook on each application and concludes,
//! from the body's own chronicle as it stood when the application came in,
//! whether an earlier application of the same applicant was still waiting
//! for a decision; art. 1 fills the term and does not use the power on such
//! an application. The chronicle is read by a reduction that plays one
//! aggregate per application, which a decision on it closes.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{day, object_map};

use regelrecht_cel::{Cell, Gram};
use regelrecht_engine::LawExecutionService;
use serde_json::{Map, json};

/// A procedure for a beschikking.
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
      - name: BESLUIT
      - name: BEKENDMAKING
articles: []
"#;

/// Art. 1 establishes the application and decides on it; whether the body
/// uses its power is an open term, which the body judges per case where no
/// policy fills it.
const LAW: &str = r#"
$id: wet_kaart_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Het bestuur kan de aanvrager een kaart verstrekken.
    machine_readable:
      open_terms:
        - id: bevoegdheid_gebruikt
          type: boolean
          required: true
          decided_per_case_by: het bestuur
      execution:
        produces:
          - type: AANVRAAG
            requests: wet_kaart_fictief#1
            parameters: [aanvrager]
          - type: BESCHIKKING
            outputs: [verstrekt]
        parameters:
          - {name: aanvrager, type: string}
        output:
          - {name: verstrekt, type: boolean}
        actions:
          - {output: verstrekt, value: $bevoegdheid_gebruikt}
"#;

/// The body's policy. Art. 2 fires on each application and concludes from
/// the answer of the body's own cell whether an earlier one was waiting;
/// art. 1 fills the term of the law with that conclusion. Art. 4 fills a
/// term of art. 1, which has the number of the deciding article in another
/// regulation.
const POLICY: &str = r#"
$id: beleid_kaart_fictief
regulatory_layer: UITVOERINGSBELEID
publication_date: '2026-01-01'
valid_from: '2026-01-01'
url: https://example.org/beleid
competent_authority:
  name: Bestuur
articles:
  - number: '1'
    text: Op zo'n aanvraag verstrekt het bestuur geen kaart.
    machine_readable:
      open_terms:
        - id: uitzondering
          type: boolean
          required: false
      implements:
        - {law: wet_kaart_fictief, article: '1', open_term: bevoegdheid_gebruikt}
      execution:
        parameters:
          - name: eerdere_aanvraag_in_behandeling
            type: boolean
            required: false
            nullable: true
        output:
          - {name: bevoegdheid_gebruikt, type: boolean}
        actions:
          - output: bevoegdheid_gebruikt
            value:
              operation: NOT
              value: {operation: EQUALS, subject: $eerdere_aanvraag_in_behandeling, value: true}
  - number: '2'
    text: Bij binnenkomst stelt het bestuur vast of een eerdere aanvraag nog loopt.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to:
            submission: AANVRAAG
            established_by: wet_kaart_fictief#1
      open_terms:
        - id: aanvraag_in_behandeling
          type: boolean
          required: true
      execution:
        parameters:
          - {name: aanvrager, type: string}
        output:
          - {name: eerdere_aanvraag_in_behandeling, type: boolean}
          - {name: aanvraag_ontvangen, type: boolean}
        actions:
          - {output: eerdere_aanvraag_in_behandeling, value: $aanvraag_in_behandeling}
          - {output: aanvraag_ontvangen, value: true}
  - number: '3'
    text: Of een aanvraag in behandeling is, ontleent het bestuur aan zijn eigen cel.
    machine_readable:
      implements:
        - {law: beleid_kaart_fictief, article: '2', open_term: aanvraag_in_behandeling}
      execution:
        parameters:
          - {name: aanvrager, type: string}
        input:
          - name: antwoord
            type: boolean
            nullable: true
            source:
              reduction: aanvrager_heeft_aanvraag_in_behandeling
              parameters:
                aanvrager: $aanvrager
        output:
          - {name: aanvraag_in_behandeling, type: boolean}
        actions:
          - output: aanvraag_in_behandeling
            value:
              operation: IF
              cases:
                - when: {operation: EQUALS, subject: $antwoord, value: null}
                  then: false
              default: $antwoord
  - number: '4'
    text: Een uitzondering op artikel 1 is er niet.
    machine_readable:
      implements:
        - {law: beleid_kaart_fictief, article: '1', open_term: uitzondering}
      execution:
        parameters:
          - {name: aanvraag_ontvangen, type: boolean, required: false, nullable: true}
        output:
          - {name: uitzondering, type: boolean}
        actions:
          - {output: uitzondering, value: false}
"#;

/// The body's reduction: one aggregate per application, which a decision on
/// it closes, and whether one of the applicant's is still open.
const REDUCTION: &str = r#"
$id: reductie_aanvraag_fictief
regulatory_layer: REDUCTIE
publication_date: '2026-01-01'
valid_from: '2026-01-01'
url: https://example.org/reductie
articles:
  - number: aanvraag
    text: Per aanvraag het besluit erop, als dat er is.
    machine_readable:
      projection:
        per: wet_kaart_fictief#1#AANVRAAG
        state:
          - {name: besluit, type: string}
        steps:
          - record: wet_kaart_fictief#1#BESCHIKKING
            actions:
              - {output: besluit, value: $record.id}
  - number: in_behandeling
    text: Of een aanvraag van de aanvrager nog op een besluit wacht.
    machine_readable:
      execution:
        parameters:
          - {name: aanvrager, type: string}
        input:
          - name: aanvragen
            type: array
            source:
              projections: reductie_aanvraag_fictief#aanvraag
              where:
                aanvrager: $aanvrager
        output:
          - {name: aanvrager_heeft_aanvraag_in_behandeling, type: boolean}
        actions:
          - output: aanvrager_heeft_aanvraag_in_behandeling
            value:
              operation: FOREACH
              collection: $aanvragen
              as: aanvraag
              filter: {operation: EQUALS, subject: $aanvraag.besluit, value: null}
              body: true
              combine: OR
"#;

fn service() -> LawExecutionService {
    common::service_of(&[GENERAL_LAW, LAW, POLICY, REDUCTION])
}

/// The body's cell, which answers from its reduction.
fn body() -> Cell {
    let dir = tempfile::tempdir().unwrap();
    common::keep_reduction(dir.path(), "reductie_aanvraag_fictief", REDUCTION);
    common::write_identity(
        dir.path(),
        "name: Bestuur\nanswers:\n  aanvrager_heeft_aanvraag_in_behandeling: \
         reductie_aanvraag_fictief\n",
    );
    Cell::in_memory("bestuur", dir.path()).unwrap()
}

fn apply(service: &LawExecutionService, body: &mut Cell, aanvrager: &str, on: &str) -> Gram {
    body.record_submission(
        service,
        &[],
        "wet_kaart_fictief",
        "1",
        None,
        &object_map(json!({"aanvrager": aanvrager})),
        day(on),
    )
    .unwrap()
}

fn decide(service: &LawExecutionService, body: &mut Cell, application: &Gram, on: &str) -> Gram {
    body.decide(
        service,
        &[],
        "wet_kaart_fictief",
        "1",
        &application.id,
        &Map::new(),
        &Map::new(),
        day(on),
    )
    .unwrap()
    .remove(0)
}

#[test]
fn the_hook_concludes_on_the_chronicle_before_the_application() {
    let service = service();
    let mut body = body();
    let first = apply(&service, &mut body, "burger_x", "2026-03-01");
    let second = apply(&service, &mut body, "burger_x", "2026-03-02");

    let given = |g: &Gram| body.submission_outputs(&service, &[], &g.id).unwrap();
    // The first does not count against itself; the second finds it open.
    assert_eq!(
        given(&first)["eerdere_aanvraag_in_behandeling"],
        json!(false)
    );
    assert_eq!(
        given(&second)["eerdere_aanvraag_in_behandeling"],
        json!(true)
    );
}

#[test]
fn a_policy_that_fills_a_term_of_the_decision_reads_what_the_hook_concluded() {
    let service = service();
    let mut body = body();
    let first = apply(&service, &mut body, "burger_x", "2026-03-01");
    let second = apply(&service, &mut body, "burger_x", "2026-03-02");

    let on_second = decide(&service, &mut body, &second, "2026-03-03");
    let on_first = decide(&service, &mut body, &first, "2026-03-04");

    assert_eq!(on_second.outputs["verstrekt"], json!(false));
    assert_eq!(on_first.outputs["verstrekt"], json!(true));
    // The decision keeps what it was taken on, as it keeps any value from
    // the application.
    assert_eq!(
        on_second.fields["eerdere_aanvraag_in_behandeling"],
        json!(true)
    );
}

#[test]
fn an_application_after_a_decision_finds_none_open() {
    let service = service();
    let mut body = body();
    let first = apply(&service, &mut body, "burger_x", "2026-03-01");
    decide(&service, &mut body, &first, "2026-03-02");
    let again = apply(&service, &mut body, "burger_x", "2026-03-03");

    let outputs = body.submission_outputs(&service, &[], &again.id).unwrap();
    assert_eq!(outputs["eerdere_aanvraag_in_behandeling"], json!(false));
    let decision = decide(&service, &mut body, &again, "2026-03-04");
    assert_eq!(decision.outputs["verstrekt"], json!(true));
}

#[test]
fn another_applicants_open_application_is_not_theirs() {
    let service = service();
    let mut body = body();
    apply(&service, &mut body, "burger_y", "2026-03-01");
    let mine = apply(&service, &mut body, "burger_x", "2026-03-02");

    let outputs = body.submission_outputs(&service, &[], &mine.id).unwrap();
    assert_eq!(outputs["eerdere_aanvraag_in_behandeling"], json!(false));
}

#[test]
fn only_a_filler_of_the_deciding_articles_term_takes_from_the_application() {
    // Art. 4 fills a term of art. 1 of the policy, not of art. 1 of the
    // law, and declares a parameter the hook gives: the engine hands it the
    // parameters of the policy's art. 1, so the decision does not take that
    // value from the application.
    let service = service();
    let mut body = body();
    let application = apply(&service, &mut body, "burger_x", "2026-03-01");
    let given = body
        .submission_outputs(&service, &[], &application.id)
        .unwrap();
    assert_eq!(given["aanvraag_ontvangen"], json!(true));

    let decision = decide(&service, &mut body, &application, "2026-03-02");
    assert!(
        decision
            .fields
            .contains_key("eerdere_aanvraag_in_behandeling")
    );
    assert!(
        !decision.fields.contains_key("aanvraag_ontvangen"),
        "{:?}",
        decision.fields
    );
}
