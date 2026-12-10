//! A cell of the sphere is known by the questions it answers, not by its
//! chronicle (RFC-062): who it is, what it answers as it knew things on a
//! day, which facts its records require of the asking cell, and on which day
//! it recorded a fact for a record of the asking cell. A cell that answers
//! only those questions, and lets no one see its chronicle, gives another
//! cell the same pending facts, work list and decision as the cell itself.
//!
//! The fixture is a small fictional rulework. A municipality decides on an
//! application for a card; whether the applicant passed an examination is an
//! open term for the examining body, which its policy fills with the answer
//! of that body's cell. The policy also asks for the examination when an
//! application comes in, and processes the outcome after it.

// Test helpers outside a `#[test]` fn may unwrap and panic too; that is how
// a failing fixture reports itself.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{day, object_map};

use chrono::NaiveDate;
use regelrecht_cel::{Cell, Gram, Required, SphereCell};
use regelrecht_engine::{Authority, FilledBy, LawExecutionService, OpenTermAnswerer};
use serde_json::{Map, json};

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

/// Art. 1 decides on an application for a card; art. 2 grants it to whom
/// the examining body passed.
const LAW: &str = r#"
$id: wet_kaart_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Het college verstrekt op aanvraag een kaart.
    machine_readable:
      execution:
        produces:
          - type: AANVRAAG
            requests: wet_kaart_fictief#1
            parameters: [bsn]
          - type: BESCHIKKING
            outputs: [kaart_verstrekt]
        parameters:
          - {name: bsn, type: string}
        input:
          - name: toegestaan
            type: boolean
            source:
              regulation: wet_kaart_fictief
              output: kaart_toegestaan
              parameters: {bsn: $bsn}
        output:
          - {name: kaart_verstrekt, type: boolean}
        actions:
          - {output: kaart_verstrekt, value: $toegestaan}
  - number: '2'
    text: De kaart wordt verstrekt aan wie de onderzoeksdienst goedkeurde.
    machine_readable:
      open_terms:
        - id: goedgekeurd
          type: boolean
          required: true
          competent_authority: {name: onderzoeksdienst, type: CATEGORY}
      execution:
        parameters:
          - {name: bsn, type: string}
        output:
          - {name: kaart_toegestaan, type: boolean}
        actions:
          - {output: kaart_toegestaan, value: $goedgekeurd}
"#;

/// Art. 3 declares the examination and who carries it out.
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
          parameters: [bsn, goedgekeurd]
          competent_authority: {name: onderzoeksdienst, type: CATEGORY}
      execution:
        parameters:
          - {name: bsn, type: string}
          - {name: goedgekeurd, type: boolean}
"#;

/// The municipality's policy: art. 1 fills the term with the examining
/// body's answer, art. 9 asks for the examination and processes it after.
const POLICY: &str = r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.8.27/schema/v0.8.27/schema.json
$id: beleid_kaart_fictief
regulatory_layer: UITVOERINGSBELEID
publication_date: '2026-01-01'
valid_from: '2026-01-01'
url: https://example.org/beleid
competent_authority:
  name: Gemeente Fictief
articles:
  - number: '1'
    text: Het college neemt de uitslag van de onderzoeksdienst over.
    machine_readable:
      implements:
        - {law: wet_kaart_fictief, article: '2', open_term: goedgekeurd}
      execution:
        parameters:
          - {name: bsn, type: string}
        input:
          - name: uitslag
            type: boolean
            nullable: true
            source:
              reduction: goedgekeurd
              parameters: {bsn: $bsn}
        output:
          - {name: goedgekeurd, type: boolean}
        actions:
          - output: goedgekeurd
            value:
              operation: IF
              cases:
                - when: {operation: EQUALS, subject: $uitslag, value: null}
                  then: false
              default: $uitslag
  - number: '9'
    text: Komt een aanvraag binnen, dan vraagt het college om een onderzoek.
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
        output:
          - {name: onderzoek_vragen, type: boolean}
        actions:
          - {output: onderzoek_vragen, value: true}
"#;

/// The examining body's reduction: whether it passed the applicant, silent
/// for one it did not examine. It reads the recorded facts directly
/// (`source.facts`), which schema v0.8.19 no longer allows, so it declares
/// v0.8.17.
const PASSED: &str = r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.8.17/schema/v0.8.17/schema.json
$id: reductie_goedgekeurd
regulatory_layer: REDUCTIE
publication_date: '2026-01-01'
valid_from: '2026-01-01'
url: https://example.org/reductie-goedgekeurd
articles:
  - number: '1'
    text: De uitslag van het onderzoek van de aanvrager.
    machine_readable:
      execution:
        parameters:
          - {name: bsn, type: string}
        input:
          - name: onderzoeken
            type: array
            source:
              facts: regeling_onderzoek_fictief#3#onderzoek_verricht
        output:
          - {name: goedgekeurd, type: boolean, nullable: true}
        actions:
          - output: goedgekeurd
            value:
              operation: FOREACH
              collection: $onderzoeken
              as: onderzoek
              filter: {operation: EQUALS, subject: $onderzoek.bsn, value: $bsn}
              body: $onderzoek.goedgekeurd
              combine: ONLY
"#;

const MUNICIPALITY_CELL: &str = r#"
name: Gemeente Fictief
category: college
"#;

const EXAMINERS_CELL: &str = r#"
name: Onderzoeksdienst Fictief
category: onderzoeksdienst
answers:
  goedgekeurd: reductie_goedgekeurd
"#;

const EXAMINATION: &str = "regeling_onderzoek_fictief#3#onderzoek_verricht";
const PROCESSED: &str = "beleid_kaart_fictief#9#uitslag_verwerkt";
const MUNICIPALITY: &str = "gemeente_fictief";
const EXAMINERS: &str = "onderzoeksdienst_fictief";
const BSN: &str = "999990019";

/// A cell of the sphere that answers the four questions and nothing else:
/// whoever holds it cannot read the chronicle behind it, as a cell on
/// another server keeps its chronicle to itself.
struct OnlyQuestions<'c>(&'c Cell);

impl SphereCell for OnlyQuestions<'_> {
    fn recording_actor(&self) -> &str {
        SphereCell::recording_actor(self.0)
    }

    fn authority(&self) -> &Authority {
        SphereCell::authority(self.0)
    }

    fn known_on(&self, on: NaiveDate) -> Box<dyn OpenTermAnswerer + '_> {
        self.0.known_on(on)
    }

    fn required_of(
        &self,
        service: &LawExecutionService,
        asker: &dyn SphereCell,
        beside: &[&dyn SphereCell],
    ) -> regelrecht_cel::Result<Vec<Required>> {
        self.0.required_of(service, asker, beside)
    }

    fn fact_recorded_on(
        &self,
        fact: &str,
        from: &str,
        record: &str,
    ) -> regelrecht_cel::Result<Option<NaiveDate>> {
        self.0.fact_recorded_on(fact, from, record)
    }
}

fn service() -> LawExecutionService {
    common::service_of(&[GENERAL_LAW, LAW, EXAMINATION_LAW, POLICY, PASSED])
}

/// The cell of `actor` with the catalogue `identity`, keeping `reductions`,
/// and the directory that must outlive it.
fn cell(actor: &str, identity: &str, reductions: &[(&str, &str)]) -> (Cell, tempfile::TempDir) {
    let dir = common::cell_tempdir();
    for (id, yaml) in reductions {
        common::keep_reduction(dir.path(), id, yaml);
    }
    common::write_identity(dir.path(), identity.trim_start());
    (Cell::in_memory(actor, dir.path()).unwrap(), dir)
}

fn municipality() -> (Cell, tempfile::TempDir) {
    cell(MUNICIPALITY, MUNICIPALITY_CELL, &[])
}

fn examiners() -> (Cell, tempfile::TempDir) {
    cell(
        EXAMINERS,
        EXAMINERS_CELL,
        &[("reductie_goedgekeurd", PASSED)],
    )
}

fn apply(service: &LawExecutionService, cell: &mut Cell) -> Gram {
    cell.record_submission(
        service,
        &[],
        "wet_kaart_fictief",
        "1",
        None,
        &object_map(json!({"bsn": BSN})),
        day("2026-03-02"),
    )
    .unwrap()
}

/// The facts pending at `cell` with `sphere`, by fact and record, with the
/// day each is due.
fn pending(
    service: &LawExecutionService,
    cell: &Cell,
    sphere: &[&dyn SphereCell],
) -> Vec<(String, String, NaiveDate)> {
    cell.pending_facts(service, sphere)
        .unwrap()
        .into_iter()
        .map(|p| (p.fact, p.refers_to, p.since))
        .collect()
}

#[test]
fn a_cell_that_only_answers_questions_gives_the_same_pending_facts() {
    let service = service();
    let (mut gemeente, _g) = municipality();
    let (mut ggd, _o) = examiners();
    let app = apply(&service, &mut gemeente);

    let before = pending(&service, &gemeente, &[&ggd]);
    assert_eq!(
        before,
        [(EXAMINATION.to_string(), app.id.clone(), day("2026-03-02"))]
    );
    assert_eq!(
        pending(&service, &gemeente, &[&OnlyQuestions(&ggd)]),
        before
    );

    // Recorded at the examining body, on a later day: the examination is no
    // longer pending at the municipality, and the fact after it is due from
    // that day. The municipality learns both by asking.
    let request = ggd.requests_due(&service, &[&gemeente]).unwrap().remove(0);
    ggd.record_requested_fact(
        &service,
        &[&gemeente],
        &request,
        &object_map(json!({"goedgekeurd": true})),
        day("2026-03-05"),
    )
    .unwrap();
    let after = pending(&service, &gemeente, &[&ggd]);
    assert_eq!(after, [(PROCESSED.to_string(), app.id, day("2026-03-05"))]);
    assert_eq!(pending(&service, &gemeente, &[&OnlyQuestions(&ggd)]), after);
}

#[test]
fn a_cell_that_only_answers_questions_gives_the_same_work_list() {
    let service = service();
    let (mut gemeente, _g) = municipality();
    let (mut ggd, _o) = examiners();
    let app = apply(&service, &mut gemeente);

    let due = ggd.requests_due(&service, &[&gemeente]).unwrap();
    assert_eq!(due.len(), 1, "{due:?}");
    assert_eq!(due[0].from, MUNICIPALITY);
    assert_eq!(due[0].pending.refers_to, app.id);
    assert_eq!(
        due[0].pending.fields,
        object_map(json!({"bsn": BSN})),
        "the fields come from the record of the municipality"
    );
    let asked = ggd
        .requests_due(&service, &[&OnlyQuestions(&gemeente)])
        .unwrap();
    assert_eq!(asked, due);

    // Recorded through the cell that only answers questions, the request is
    // done either way: the examining body takes off what it recorded itself.
    let recorded = ggd
        .record_requested_fact(
            &service,
            &[&OnlyQuestions(&gemeente)],
            &asked[0],
            &object_map(json!({"goedgekeurd": true})),
            day("2026-03-05"),
        )
        .unwrap();
    assert_eq!(recorded.received.as_ref().unwrap().id, app.id);
    assert!(ggd.requests_due(&service, &[&gemeente]).unwrap().is_empty());
    assert!(
        ggd.requests_due(&service, &[&OnlyQuestions(&gemeente)])
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_cell_that_only_answers_questions_gives_the_same_decision() {
    let service = service();
    let (mut gemeente, _g) = municipality();
    let (mut ggd, _o) = examiners();
    let app = apply(&service, &mut gemeente);
    let request = ggd.requests_due(&service, &[&gemeente]).unwrap().remove(0);
    ggd.record_requested_fact(
        &service,
        &[&gemeente],
        &request,
        &object_map(json!({"goedgekeurd": true})),
        day("2026-03-05"),
    )
    .unwrap();

    let decide = |cell: &mut Cell, sphere: &[&dyn SphereCell]| {
        cell.decide(
            &service,
            sphere,
            "wet_kaart_fictief",
            "1",
            &app.id,
            &Map::new(),
            &Map::new(),
            day("2026-03-16"),
        )
        .unwrap()
        .remove(0)
    };
    let mut asking = gemeente.sandbox();
    let by_questions = decide(&mut asking, &[&OnlyQuestions(&ggd)]);
    let by_cell = decide(&mut gemeente, &[&ggd]);
    assert_eq!(by_cell.outputs["kaart_verstrekt"], json!(true));
    assert_eq!(by_questions.outputs, by_cell.outputs);
    assert_eq!(by_questions.fields, by_cell.fields);

    // Explained by asking again, the answer is the examining body's, with
    // its reduction, whichever way the cell is known.
    for sphere in [
        &[&ggd as &dyn SphereCell][..],
        &[&OnlyQuestions(&ggd) as &dyn SphereCell][..],
    ] {
        let explained = gemeente.explain(&service, sphere, &by_cell.id).unwrap();
        let filled = explained
            .open_terms
            .iter()
            .find(|f| f.term == "goedgekeurd")
            .unwrap_or_else(|| panic!("filled: {:?}", explained.open_terms));
        let FilledBy::Answer { answers, .. } = &filled.filled_by else {
            panic!("filled by an answer: {:?}", filled.filled_by)
        };
        let [provenance] = answers.as_slice() else {
            panic!("one answer: {answers:?}")
        };
        assert_eq!(
            (provenance.answerer.as_str(), provenance.law_id.as_str()),
            (EXAMINERS, "reductie_goedgekeurd")
        );
    }
}
