//! The answer of the competent cell (RFC-051, RFC-048 §4), under a small
//! fictional law. Art. 2 establishes whether a card was issued to the
//! applicant before, and its open term makes a college or the national
//! issuer competent for it; art. 1 decides on an application and reads that
//! fact through `source.regulation`. Art. 2 also requires a fact only a GGD
//! establishes. A policy binds the term to the answer `eerder_verstrekt`
//! (RFC-048). Each cell gives that answer from its own decisions. The
//! deciding cell asks the one competent cell among the cells it takes
//! along; two competent cells are an error, since one question goes to one
//! cell. Most tests decide in the cell of the RDW, which the term does not
//! name.

// Test helpers outside a `#[test]` fn may unwrap and panic too; that is how
// a failing fixture reports itself.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{day, object_map};

use regelrecht_cel::{Cell, Disk, Error, Gram, SphereCell};
use regelrecht_engine::{FilledBy, LawExecutionService};
use serde_json::{Map, Value, json};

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

/// Art. 1: one card per person. Art. 2: whether one was issued before, for
/// the issuing body to say.
const SPECIAL_LAW: &str = r#"
$id: wet_kaart_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Het college verstrekt op aanvraag een kaart, tenzij eerder een kaart is verstrekt.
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
          - name: eerder
            type: boolean
            source:
              regulation: wet_kaart_fictief
              output: eerder_verstrekt
              parameters:
                bsn: $bsn
        output:
          - {name: kaart_verstrekt, type: boolean}
          # Beside the decision: no item lists it (RFC-045 §1).
          - {name: kaart_genummerd, type: boolean}
        actions:
          - output: kaart_verstrekt
            value: {operation: NOT, value: $eerder}
          - output: kaart_genummerd
            value: true
  - number: '2'
    text: Of eerder een kaart is verstrekt, zegt de verstrekkende instantie.
    machine_readable:
      requires:
        - fact: keuring
          parameters: [bsn]
          competent_authority:
            name: Gemeentelijke Gezondheidsdienst
            type: CATEGORY
      open_terms:
        - id: eerder_verstrekt
          competent_authority:
            - name: college van burgemeester en wethouders
              type: CATEGORY
            - name: Landelijke uitgever
          type: boolean
          required: true
          decided_per_case_by: de verstrekkende instantie
      execution:
        parameters:
          - {name: bsn, type: string}
        output:
          - {name: eerder_verstrekt, type: boolean}
        actions:
          - output: eerder_verstrekt
            value: $eerder_verstrekt
"#;

/// The policy of the RDW that binds the term of art. 2 to the answer of the
/// competent cells (RFC-048). It is the RDW's ground to use what a college
/// or the national issuer holds (RFC-056). Since the term names who is
/// competent, the engine asks those and not the holder. A college that
/// decides under it asks only its own cell, which needs no ground, so the
/// fiction lets every college of these tests decide under it too.
const BINDING: &str = r#"
$id: beleid_eerder_fictief
regulatory_layer: UITVOERINGSBELEID
publication_date: '2026-01-01'
valid_from: '2026-01-01'
url: https://example.org/beleid
competent_authority:
  name: RDW
articles:
  - number: '1'
    text: Of eerder een kaart is verstrekt, zeggen de verstrekkende instanties.
    machine_readable:
      open_terms:
        - id: eerder_verstrekt_volgens_college
          type: boolean
          required: true
          decided_per_case_by: het college
      implements:
        - {law: wet_kaart_fictief, article: '2', open_term: eerder_verstrekt}
      execution:
        parameters:
          - {name: bsn, type: string}
        input:
          - name: antwoord
            type: boolean
            nullable: true
            source:
              reduction: eerder_verstrekt
              parameters:
                bsn: $bsn
        output:
          - {name: eerder_verstrekt, type: boolean}
        actions:
          - output: eerder_verstrekt
            value:
              operation: IF
              cases:
                - when: {operation: EQUALS, subject: $antwoord, value: null}
                  then: $eerder_verstrekt_volgens_college
              default: $antwoord
"#;

/// The reduction of the cell `actor`: true when it issued `bsn` a card
/// before, otherwise silent.
fn reduction(actor: &str) -> String {
    format!(
        r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.8.16/schema/v0.8.16/schema.json
$id: reductie_eerder_{actor}
regulatory_layer: REDUCTIE
publication_date: '2026-01-01'
valid_from: '2026-01-01'
url: https://example.org/reductie
articles:
  - number: '1'
    text: Eerder een kaart verstrekt door deze cel.
    machine_readable:
      execution:
        parameters:
          - {{name: bsn, type: string}}
        input:
          - name: besluiten
            type: array
            source:
              decisions: wet_kaart_fictief#1
        output:
          - {{name: eerder_verstrekt, type: boolean, nullable: true}}
        actions:
          - output: eerder_verstrekt
            value:
              operation: IF
              cases:
                - when:
                    operation: FOREACH
                    collection: $besluiten
                    as: besluit
                    filter:
                      operation: AND
                      conditions:
                        - {{operation: EQUALS, subject: $besluit.kaart_verstrekt, value: true}}
                        - {{operation: EQUALS, subject: $besluit.bsn, value: $bsn}}
                    body: true
                    combine: OR
                  then: true
              default: null
"#
    )
}

const LAW: &str = "wet_kaart_fictief";
const BSN: &str = "999990019";
const COLLEGE: &str = "college van burgemeester en wethouders";

/// The actors of the cells of these tests, each with its reduction.
const CELLS: [&str; 5] = ["oostmeer", "wilgendaal", "landelijk", "ggd", "rdw"];

fn service() -> LawExecutionService {
    let mut service = LawExecutionService::new();
    service.load_law(GENERAL_LAW).unwrap();
    service.load_law(SPECIAL_LAW).unwrap();
    service.load_law(BINDING).unwrap();
    for actor in CELLS {
        service.load_law(&reduction(actor)).unwrap();
    }
    service
}

/// The cell `actor`, named `name` in its `cel.yaml` (`category`
/// optional), that gives the answer `eerder_verstrekt` from its reduction.
fn cell(actor: &str, name: &str, category: Option<&str>) -> Cell {
    cell_answering(actor, name, category, true, Vec::new())
}

/// [`cell`], giving the answer or not, with the chronicle `grams`.
fn cell_answering(
    actor: &str,
    name: &str,
    category: Option<&str>,
    answers: bool,
    grams: Vec<Gram>,
) -> Cell {
    let dir = tempfile::tempdir().unwrap();
    let mut identity = format!("name: {name}\n");
    if let Some(category) = category {
        identity.push_str(&format!("category: {category}\n"));
    }
    if answers {
        identity.push_str(&format!(
            "answers:\n  eerder_verstrekt: reductie_eerder_{actor}\n"
        ));
        common::keep_reduction(
            dir.path(),
            &format!("reductie_eerder_{actor}"),
            &reduction(actor),
        );
    }
    common::write_identity(dir.path(), &identity);
    Cell::restore(&Disk, actor, dir.path(), grams).unwrap()
}

fn college(actor: &str) -> Cell {
    cell(actor, actor, Some(COLLEGE))
}

/// A cell that decides under art. 1 and that the term of art. 2 does not
/// name, so it asks only the competent cells it takes along.
fn rdw() -> Cell {
    cell("rdw", "RDW", None)
}

fn ggd() -> Cell {
    cell(
        "ggd",
        "GGD Wilgendaal",
        Some("Gemeentelijke Gezondheidsdienst"),
    )
}

/// Apply for a card in `cell` on `on` and decide on it with the cells of
/// `sphere`, without a finding: the decision.
fn issue(
    service: &LawExecutionService,
    cell: &mut Cell,
    sphere: &[&dyn SphereCell],
    on: &str,
) -> regelrecht_cel::Result<Gram> {
    issue_with(service, cell, sphere, on, Map::new())
}

/// The first card anyone issues: the issuing body finds none was issued
/// before, as no cell knows of one.
fn first(
    service: &LawExecutionService,
    cell: &mut Cell,
    sphere: &[&dyn SphereCell],
    on: &str,
) -> regelrecht_cel::Result<Gram> {
    issue_with(
        service,
        cell,
        sphere,
        on,
        object_map(json!({"eerder_verstrekt_volgens_college": false})),
    )
}

fn issue_with(
    service: &LawExecutionService,
    cell: &mut Cell,
    sphere: &[&dyn SphereCell],
    on: &str,
    findings: Map<String, Value>,
) -> regelrecht_cel::Result<Gram> {
    let applied = cell.record_submission(
        service,
        sphere,
        LAW,
        "1",
        None,
        &object_map(json!({"bsn": BSN})),
        day(on),
    )?;
    let mut taken = cell.decide(
        service,
        sphere,
        LAW,
        "1",
        &applied.id,
        &Map::new(),
        &findings,
        day(on),
    )?;
    Ok(taken.remove(0))
}

fn issued(gram: &Gram) -> bool {
    gram.outputs["kaart_verstrekt"] == json!(true)
}

#[test]
fn a_card_of_a_college_counts() {
    let service = service();
    let mut oostmeer = college("oostmeer");
    let mut rdw = rdw();
    assert!(issued(
        &first(&service, &mut oostmeer, &[], "2026-03-01").unwrap()
    ));
    let decision = issue(&service, &mut rdw, &[&oostmeer], "2026-10-05").unwrap();
    assert!(!issued(&decision));
    // The trace names who answered: Oostmeer, not the deciding cell.
    let explained = rdw.explain(&service, &[&oostmeer], &decision.id).unwrap();
    let filled = explained
        .open_terms
        .iter()
        .find(|f| f.term == "eerder_verstrekt")
        .unwrap();
    // The binding filled it, with the answer of the competent cell.
    let FilledBy::Answer {
        law_id,
        article,
        answers,
        ..
    } = &filled.filled_by
    else {
        panic!("one answer: {:?}", filled.filled_by)
    };
    assert_eq!(
        (law_id.as_str(), article.as_str()),
        ("beleid_eerder_fictief", "1")
    );
    let [provenance] = answers.as_slice() else {
        panic!("one answer: {answers:?}")
    };
    assert_eq!(provenance.answerer, "oostmeer");
    assert_eq!(provenance.answer, "eerder_verstrekt");
    assert_eq!(provenance.law_id, "reductie_eerder_oostmeer");
}

#[test]
fn without_the_other_cell_nobody_answers_and_the_term_is_the_finding() {
    let service = service();
    let mut oostmeer = college("oostmeer");
    let mut wilgendaal = college("wilgendaal");
    first(&service, &mut oostmeer, &[], "2026-03-01").unwrap();
    // The deciding cell's own reduction is silent, so the finding of the
    // issuing body decides; without it the decision fails on the term.
    let e = issue(&service, &mut wilgendaal, &[], "2026-10-05").unwrap_err();
    assert!(e.to_string().contains("eerder_verstrekt"), "{e}");
}

#[test]
fn a_replay_after_the_other_cell_recorded_later_is_the_same() {
    let service = service();
    let mut oostmeer = college("oostmeer");
    let mut rdw = rdw();
    // The RDW issues first, while Oostmeer knows nothing.
    let earlier = first(&service, &mut rdw, &[&oostmeer], "2026-03-01").unwrap();
    assert!(issued(&earlier));
    // Later Oostmeer issues a card too, without asking the RDW.
    let later = first(&service, &mut oostmeer, &[], "2026-05-01").unwrap();
    assert!(issued(&later));
    // The replay of the RDW's decision asks Oostmeer as of 1 March, so the
    // card of May does not count; with it, the replay would differ.
    rdw.explain(&service, &[&oostmeer], &earlier.id).unwrap();
}

#[test]
fn a_replay_reads_the_cited_cell_up_to_its_sequence_number() {
    let service = service();
    let mut oostmeer = college("oostmeer");
    let mut rdw = rdw();
    let earlier = first(&service, &mut rdw, &[&oostmeer], "2026-03-01").unwrap();
    assert!(issued(&earlier));
    // Oostmeer issues a card on the same day, without asking the RDW. Asked
    // by the day, it would now say a card was issued before.
    assert!(issued(
        &first(&service, &mut oostmeer, &[], "2026-03-01").unwrap()
    ));
    // The decision cites the answer of Oostmeer, which read nothing then,
    // so the replay asks Oostmeer up to that and is the decision again.
    rdw.explain(&service, &[&oostmeer], &earlier.id).unwrap();
}

#[test]
fn a_decision_without_sources_is_replayed_by_the_day() {
    let service = service();
    let mut oostmeer = college("oostmeer");
    let mut rdw = rdw();
    let earlier = first(&service, &mut rdw, &[&oostmeer], "2026-03-01").unwrap();
    first(&service, &mut oostmeer, &[], "2026-03-01").unwrap();
    // The same chronicle, as a cell wrote it before decisions cited their
    // sources, without the key: it still reads and opens, and its replay
    // asks Oostmeer by the day.
    let grams: Vec<Gram> = rdw
        .grams()
        .iter()
        .map(|gram| {
            let mut stored = serde_json::to_value(gram).unwrap();
            stored.as_object_mut().unwrap().remove("sources");
            serde_json::from_value(stored).unwrap()
        })
        .collect();
    assert!(grams.iter().all(|g| g.sources.is_empty()));
    let rdw = cell_answering("rdw", "RDW", None, true, grams);
    let e = rdw
        .explain(&service, &[&oostmeer], &earlier.id)
        .unwrap_err();
    assert!(
        e.to_string().contains("the replay is not this decision"),
        "{e}"
    );
}

#[test]
fn a_decision_cites_the_answer_it_took() {
    let service = service();
    let mut oostmeer = college("oostmeer");
    let mut rdw = rdw();
    first(&service, &mut oostmeer, &[], "2026-03-01").unwrap();
    let read = oostmeer.grams().last().unwrap().sequence;
    let decision = issue(&service, &mut rdw, &[&oostmeer], "2026-10-05").unwrap();
    let [source] = decision.sources.as_slice() else {
        panic!("one source: {:?}", decision.sources)
    };
    assert_eq!(source.provenance.answerer, "oostmeer");
    assert_eq!(
        source.provenance.chronicle,
        regelrecht_engine::CELL_CHRONICLE
    );
    assert_eq!(source.provenance.answer, "eerder_verstrekt");
    assert_eq!(source.provenance.law_id, "reductie_eerder_oostmeer");
    assert_eq!(source.provenance.last_sequence, Some(read));
    assert_eq!(source.parameters["bsn"], json!(BSN));
    assert_eq!(source.value, json!(true));
    // Within one server nothing is signed.
    assert_eq!(source.signed, None);
}

#[test]
fn the_decisions_resting_on_a_record_are_read_from_the_chronicle() {
    let service = service();
    let mut oostmeer = college("oostmeer");
    let mut rdw = rdw();
    first(&service, &mut oostmeer, &[], "2026-03-01").unwrap();
    let read = oostmeer.grams().last().unwrap().sequence;
    let decision = issue(&service, &mut rdw, &[&oostmeer], "2026-10-05").unwrap();
    let ids = |sequence| {
        rdw.citing("oostmeer", sequence)
            .map(|g| g.id.clone())
            .collect::<Vec<_>>()
    };
    // The decision read Oostmeer up to `read`: it rests on every record up
    // to it, and on none after it.
    assert_eq!(ids(1), vec![decision.id.clone()]);
    assert_eq!(ids(read), vec![decision.id]);
    assert!(ids(read + 1).is_empty());
    assert!(rdw.citing("wilgendaal", 1).next().is_none());
}

#[test]
fn two_competent_cells_are_an_error() {
    // Both issuing bodies may answer, and both are in the call. One question
    // goes to one cell, and which of them answers is open, so the decision
    // fails and nothing is recorded.
    let service = service();
    let oostmeer = college("oostmeer");
    let landelijk = cell("landelijk", "Landelijke uitgever", None);
    let mut rdw = rdw();
    let e = issue(&service, &mut rdw, &[&oostmeer, &landelijk], "2026-10-05").unwrap_err();
    assert!(
        e.to_string()
            .contains("2 cells of the call are named by 'college van burgemeester en wethouders' or 'Landelijke uitgever': Landelijke uitgever, oostmeer"),
        "{e}"
    );
    assert!(
        !rdw.grams()
            .iter()
            .any(|g| g.outputs.contains_key("kaart_verstrekt"))
    );
}

#[test]
fn a_cell_the_term_does_not_name_is_not_asked() {
    // The GGD issued a card before and its reduction would say so; the term
    // makes no GGD competent, so the binding does not ask it, and the
    // finding of the issuing body decides.
    let service = service();
    let mut ggd = ggd();
    first(&service, &mut ggd, &[], "2026-03-01").unwrap();
    let e = issue(&service, &mut ggd, &[], "2026-10-05").unwrap_err();
    assert!(e.to_string().contains("eerder_verstrekt"), "{e}");
    assert!(e.to_string().contains("no judgement was given"), "{e}");
}

#[test]
fn a_cell_of_the_sphere_the_term_does_not_name_is_not_asked_either() {
    let service = service();
    let mut ggd = ggd();
    first(&service, &mut ggd, &[], "2026-03-01").unwrap();
    let mut wilgendaal = college("wilgendaal");
    let e = issue(&service, &mut wilgendaal, &[&ggd], "2026-10-05").unwrap_err();
    assert!(e.to_string().contains("no judgement was given"), "{e}");
}

#[test]
fn a_competent_cell_without_the_answer_is_silent() {
    // Oostmeer issued a card, but its catalogue does not give the answer:
    // it says nothing, and the finding decides.
    let service = service();
    let mut oostmeer = cell_answering("oostmeer", "oostmeer", Some(COLLEGE), false, Vec::new());
    first(&service, &mut oostmeer, &[], "2026-03-01").unwrap();
    let mut rdw = rdw();
    let e = issue(&service, &mut rdw, &[&oostmeer], "2026-10-05").unwrap_err();
    assert!(e.to_string().contains("no judgement was given"), "{e}");
    let decision = first(&service, &mut rdw, &[&oostmeer], "2026-10-06").unwrap();
    assert!(issued(&decision));
}

#[test]
fn an_output_beside_the_decision_is_not_recorded_with_it() {
    // What belongs to the decision is what its item lists (RFC-045 §1); another
    // output of the article is not computed for it and not recorded.
    let service = service();
    let mut wilgendaal = college("wilgendaal");
    let gram = first(&service, &mut wilgendaal, &[], "2026-10-05").unwrap();
    assert!(
        gram.outputs.contains_key("kaart_verstrekt"),
        "{:?}",
        gram.outputs
    );
    assert!(
        !gram.outputs.contains_key("kaart_genummerd"),
        "{:?}",
        gram.outputs
    );
}

#[test]
fn only_a_cell_the_fact_names_records_it() {
    let service = service();
    let fact = "wet_kaart_fictief#2#keuring";
    let supplied = object_map(json!({ "bsn": BSN }));
    let mut ggd = ggd();
    ggd.record_executogram(&service, fact, &supplied, day("2026-10-05"))
        .unwrap();
    let mut wilgendaal = college("wilgendaal");
    let e = wilgendaal
        .record_executogram(&service, fact, &supplied, day("2026-10-05"))
        .unwrap_err();
    assert!(
        matches!(&e, Error::Refused(m) if m.contains("is established by 'Gemeentelijke Gezondheidsdienst', and the cell is 'wilgendaal' (college van burgemeester en wethouders)")),
        "{e}"
    );
    assert!(wilgendaal.grams().is_empty());
}

#[test]
fn a_cell_without_cel_yaml_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let e = Cell::in_memory("naamloos", dir.path()).unwrap_err();
    assert!(
        matches!(&e, Error::Setup(m) if m.contains("cel.yaml")),
        "{e}"
    );
}

#[test]
fn a_cel_yaml_with_an_unknown_key_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("cel.yaml"), "name: x\nsoort: y\n").unwrap();
    let e = Cell::in_memory("x", dir.path()).unwrap_err();
    assert!(matches!(&e, Error::Setup(m) if m.contains("soort")), "{e}");
}

#[test]
fn the_cell_is_known_by_its_identity() {
    let cell = college("wilgendaal");
    assert_eq!(cell.authority().name, "wilgendaal");
    assert_eq!(cell.authority().category.as_deref(), Some(COLLEGE));
}

#[test]
fn a_blank_name_or_category_is_an_error() {
    for identity in ["name: ' '\ncategory: c\n", "name: n\ncategory: ''\n"] {
        let dir = tempfile::tempdir().unwrap();
        common::write_identity(dir.path(), identity);
        let e = Cell::in_memory("x", dir.path()).unwrap_err();
        assert!(
            matches!(&e, Error::Setup(m) if m.contains("may not be empty")),
            "{e}"
        );
    }
}
