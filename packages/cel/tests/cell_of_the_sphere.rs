//! A cell of the sphere is known by the questions it answers, not by its
//! chronicle (RFC-062): who it is, what it answers as it knew things on a
//! day, which facts its records require of the asking cell, and on which day
//! it recorded a fact for a record of the asking cell. A cell that is only
//! its answers, given as data with no chronicle behind them, gives another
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
use regelrecht_cel::{Cell, Gram, RecordedBy, Required, SphereCell};
use regelrecht_engine::{
    Answer, AnswerRequest, Authority, FilledBy, LawExecutionService, OpenTermAnswerer,
};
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

/// Art. 3 declares the examination and art. 4 the report on it, both for
/// the examining body.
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
  - number: '4'
    text: De onderzoeksdienst stuurt een verslag van het onderzoek.
    machine_readable:
      requires:
        - fact: verslag_verstuurd
          parameters: [bsn]
          competent_authority: {name: onderzoeksdienst, type: CATEGORY}
      execution:
        parameters:
          - {name: bsn, type: string}
"#;

/// The municipality's policy: art. 1 fills the term with the examining
/// body's answer, art. 9 asks for the examination, and after it for a report
/// of the examining body and the processing by the college.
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
        - fact: 'regeling_onderzoek_fictief#4#verslag_verstuurd'
          when: $onderzoek_vragen
          after: 'regeling_onderzoek_fictief#3#onderzoek_verricht'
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
const REPORT: &str = "regeling_onderzoek_fictief#4#verslag_verstuurd";
const PROCESSED: &str = "beleid_kaart_fictief#9#uitslag_verwerkt";
const MUNICIPALITY: &str = "gemeente_fictief";
const EXAMINERS: &str = "onderzoeksdienst_fictief";
const BSN: &str = "999990019";

/// A cell of the sphere that is nothing but its answers: who it is, the
/// facts its records require, and the days it recorded facts, all given as
/// data. It has no chronicle to read. What it answers on a day comes from
/// `answers`, the cell elsewhere that runs its reduction, as a server of its
/// own would; without one it is silent.
struct Answers<'c> {
    recording_actor: String,
    authority: Authority,
    required: Vec<Required>,
    /// `(fact, from, record, day)`.
    recorded: Vec<(String, String, String, NaiveDate)>,
    answers: Option<&'c Cell>,
}

impl<'c> Answers<'c> {
    /// A cell that says it is `actor` of `authority`, and nothing else.
    fn of(actor: &str, authority: &Authority) -> Self {
        Self {
            recording_actor: actor.to_string(),
            authority: authority.clone(),
            required: Vec::new(),
            recorded: Vec::new(),
            answers: None,
        }
    }
}

/// An answerer that gives nothing.
struct Silent<'a>(&'a Authority);

impl OpenTermAnswerer for Silent<'_> {
    fn authority(&self) -> &Authority {
        self.0
    }

    fn answer(
        &self,
        _: &LawExecutionService,
        _: &AnswerRequest<'_>,
    ) -> regelrecht_engine::Result<Option<Answer>> {
        Ok(None)
    }
}

impl SphereCell for Answers<'_> {
    fn recording_actor(&self) -> &str {
        &self.recording_actor
    }

    fn authority(&self) -> &Authority {
        &self.authority
    }

    fn known_on(&self, on: NaiveDate) -> Box<dyn OpenTermAnswerer + '_> {
        match self.answers {
            Some(cell) => cell.known_on(on),
            None => Box::new(Silent(&self.authority)),
        }
    }

    fn required_of(
        &self,
        _: &LawExecutionService,
        asker: &dyn SphereCell,
        _: &[&dyn SphereCell],
    ) -> regelrecht_cel::Result<Vec<Required>> {
        Ok(self
            .required
            .iter()
            .filter(|r| {
                matches!(&r.pending.recorded_by, RecordedBy::Elsewhere(awaited)
                    if awaited.cell.as_deref() == Some(asker.recording_actor()))
            })
            .cloned()
            .collect())
    }

    fn fact_recorded_on(
        &self,
        fact: &str,
        from: &str,
        record: &str,
    ) -> regelrecht_cel::Result<Option<NaiveDate>> {
        Ok(self
            .recorded
            .iter()
            .find(|(f, by, r, _)| f == fact && by == from && r == record)
            .map(|(.., on)| *on))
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

/// The requests due at `cell` with `sphere`, by fact and day.
fn due(
    service: &LawExecutionService,
    cell: &Cell,
    sphere: &[&dyn SphereCell],
) -> Vec<(String, NaiveDate)> {
    cell.requests_due(service, sphere)
        .unwrap()
        .into_iter()
        .map(|r| (r.pending.fact, r.pending.since))
        .collect()
}

/// The examining body records the request for `fact` on `on`.
fn record(service: &LawExecutionService, ggd: &mut Cell, gemeente: &Cell, fact: &str, on: &str) {
    let request = ggd
        .requests_due(service, &[gemeente])
        .unwrap()
        .into_iter()
        .find(|r| r.pending.fact == fact)
        .unwrap_or_else(|| panic!("{fact} is due"));
    let supplied = if fact == EXAMINATION {
        object_map(json!({"goedgekeurd": true}))
    } else {
        Map::new()
    };
    ggd.record_requested_fact(service, &[gemeente], &request, &supplied, day(on))
        .unwrap();
}

#[test]
fn a_cell_known_by_its_answers_says_which_facts_are_recorded() {
    let service = service();
    let (mut gemeente, _g) = municipality();
    let (mut ggd, _o) = examiners();
    let app = apply(&service, &mut gemeente);
    let mut answers = Answers::of(EXAMINERS, SphereCell::authority(&ggd));

    let before = pending(&service, &gemeente, &[&ggd]);
    assert_eq!(
        before,
        [(EXAMINATION.to_string(), app.id.clone(), day("2026-03-02"))]
    );
    assert_eq!(pending(&service, &gemeente, &[&answers]), before);

    // The examining body says it recorded the examination on 5 March: the
    // examination is no longer pending, and the facts after it are due
    // from that day. The cell itself gives the same.
    record(&service, &mut ggd, &gemeente, EXAMINATION, "2026-03-05");
    answers.recorded.push((
        EXAMINATION.to_string(),
        MUNICIPALITY.to_string(),
        app.id.clone(),
        day("2026-03-05"),
    ));
    let after = pending(&service, &gemeente, &[&ggd]);
    assert_eq!(
        after,
        [
            (REPORT.to_string(), app.id.clone(), day("2026-03-05")),
            (PROCESSED.to_string(), app.id, day("2026-03-05")),
        ]
    );
    assert_eq!(pending(&service, &gemeente, &[&answers]), after);
}

#[test]
fn a_cell_known_by_its_answers_gives_the_work_list() {
    let service = service();
    let (mut gemeente, _g) = municipality();
    let (mut ggd, _o) = examiners();
    let app = apply(&service, &mut gemeente);

    // What the municipality requires of the examining body: the
    // examination, and the report after it, which it does not ask back.
    let required = gemeente.required_of(&service, &ggd, &[]).unwrap();
    let asked: Vec<(&str, Option<&str>)> = required
        .iter()
        .map(|r| (r.pending.fact.as_str(), r.after.as_deref()))
        .collect();
    assert_eq!(asked, [(EXAMINATION, None), (REPORT, Some(EXAMINATION))]);
    assert_eq!(required[0].pending.refers_to, app.id);
    assert_eq!(required[0].pending.fields, object_map(json!({"bsn": BSN})));
    let mut answers = Answers::of(MUNICIPALITY, SphereCell::authority(&gemeente));
    answers.required = required;

    // The examining body takes off what waits for a fact it has not
    // recorded, and later what it recorded itself, with the municipality
    // giving the same answer throughout.
    let first = [(EXAMINATION.to_string(), day("2026-03-02"))];
    assert_eq!(due(&service, &ggd, &[&gemeente]), first);
    assert_eq!(due(&service, &ggd, &[&answers]), first);

    record(&service, &mut ggd, &gemeente, EXAMINATION, "2026-03-05");
    let second = [(REPORT.to_string(), day("2026-03-05"))];
    assert_eq!(due(&service, &ggd, &[&gemeente]), second);
    assert_eq!(due(&service, &ggd, &[&answers]), second);

    record(&service, &mut ggd, &gemeente, REPORT, "2026-03-06");
    assert!(due(&service, &ggd, &[&gemeente]).is_empty());
    assert!(due(&service, &ggd, &[&answers]).is_empty());
}

#[test]
fn a_cell_known_by_its_answers_gives_the_decision() {
    let service = service();
    let (mut gemeente, _g) = municipality();
    let (mut ggd, _o) = examiners();
    let app = apply(&service, &mut gemeente);
    record(&service, &mut ggd, &gemeente, EXAMINATION, "2026-03-05");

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
    // Its answers come from the examining body, which runs its reduction.
    let mut elsewhere = Answers::of(EXAMINERS, SphereCell::authority(&ggd));
    elsewhere.answers = Some(&ggd);
    let by_answers = decide(&mut gemeente.sandbox(), &[&elsewhere]);
    let by_cell = decide(&mut gemeente.sandbox(), &[&ggd]);
    assert_eq!(by_cell.outputs["kaart_verstrekt"], json!(true));
    assert_eq!(by_answers.outputs, by_cell.outputs);
    assert_eq!(by_answers.fields, by_cell.fields);

    // Silent, the examining body gives nothing, and the policy counts it as
    // not passed.
    let silent = Answers::of(EXAMINERS, SphereCell::authority(&ggd));
    let without = decide(&mut gemeente.sandbox(), &[&silent]);
    assert_eq!(without.outputs["kaart_verstrekt"], json!(false));

    // Explained by asking again, the answer is the examining body's, with
    // its reduction.
    let taken = decide(&mut gemeente, &[&elsewhere]);
    let explained = gemeente
        .explain(&service, &[&elsewhere], &taken.id)
        .unwrap();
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
