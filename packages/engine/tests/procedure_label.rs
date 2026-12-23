//! The items of a procedure share a label (schema v0.10.0, RFC-062).
//!
//! `procedure: <label>` on an act under `acts` puts it in a procedure, keyed as
//! `<law $id>#<label>`; a qualified label, `other_law#label`, joins one in
//! another law. Without a label an item belongs to the procedure of its
//! article. The transitions between kinds of act order the items: the start
//! is the item no transition from another item leads to, and a node is an
//! item, known by its kind and its article; an item the transitions do not
//! reach stands on its own.
//!
//! The regelwerken here are fictional and written for the engine.

// Allowed crate-wide: test helpers outside a `#[test]` fn may unwrap, expect and
// panic too, because that is how a failing fixture reports itself.
// `allow-*-in-tests` in clippy.toml only reaches `#[test]` fns.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use regelrecht_engine::{LawExecutionService, Value};
use std::collections::BTreeMap;

const DAY: &str = "2026-06-01";

const V0_10_0: &str = "$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json";

/// The kinds of act and the transitions between them, as a general law
/// declares them: an application leads to a decision, and a decision to its
/// announcement. A decision grants or refuses. The application and the
/// announcement get the date of the act. `hooks` are articles beside it.
/// Another regelwerk names these kinds and variants in full,
/// `wet_procedures#<NAME>`.
fn general_law(hooks: &str) -> String {
    format!(
        r#"{V0_10_0}
$id: wet_procedures
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: soorten
    text: De soorten handeling en de overgangen ertussen.
    machine_readable:
      act_kinds:
        - kind: BESLUIT
          variants: [TOEKENNING, AFWIJZING]
        - kind: AANVRAAG
          fields:
            - {{name: datum_ontvangst, type: date, act_date: true}}
        - kind: BEKENDMAKING
          fields:
            - {{name: bekendmaking_datum, type: date, act_date: true}}
        - kind: BEZWAAR
      procedure_transitions:
        - {{from: {{kind: AANVRAAG}}, to: {{kind: BESLUIT}}}}
        - {{from: {{kind: BESLUIT}}, to: {{kind: BEKENDMAKING}}}}
{hooks}"#
    )
}

/// One article of `wet_vergunning` under which the acts `items` are performed, with one output.
/// An item computes only the outputs it lists (schema v0.10.0); an output no
/// item lists is computed only when it is asked for.
fn article(number: &str, items: &str, output: &str) -> String {
    format!(
        r#"  - number: '{number}'
    text: Een artikel over een vergunning.
    machine_readable:
      execution:
        acts:
{items}
        output:
          - {{name: {output}, type: boolean}}
        actions:
          - {{output: {output}, value: true}}
"#
    )
}

/// `article` declaring the kinds of act `kinds` itself.
fn declaring(kinds: &[&str], article: String) -> String {
    let declared: String = kinds
        .iter()
        .map(|kind| format!("        - kind: {kind}\n"))
        .collect();
    article.replacen(
        "    machine_readable:\n",
        &format!("    machine_readable:\n      act_kinds:\n{declared}"),
        1,
    )
}

/// `wet_vergunning` with `articles`.
fn law(id: &str, articles: &[String]) -> String {
    format!(
        "{V0_10_0}\n$id: {id}\nregulatory_layer: WET\npublication_date: '2026-01-01'\n\
         valid_from: '2026-01-01'\narticles:\n{}",
        articles.concat()
    )
}

fn service(laws: &[&str]) -> LawExecutionService {
    let mut service = LawExecutionService::new();
    for law in laws {
        service.load_law(law).unwrap();
    }
    service
}

/// Article 4 establishes the application, article 6 takes the decision;
/// the label puts them in one procedure.
fn application_and_decision_apart() -> String {
    law(
        "wet_vergunning",
        &[
            article(
                "4",
                "          - {kind: wet_procedures#AANVRAAG, procedure: vergunning, outputs: [aangevraagd]}",
                "aangevraagd",
            ),
            article(
                "6",
                "          - {kind: wet_procedures#BESLUIT, legal_character: BESCHIKKING, procedure: vergunning, variant: wet_procedures#TOEKENNING, outputs: [verleend]}",
                "verleend",
            ),
        ],
    )
}

/// An application in one article and the decision on it in another share a
/// label: the application requests that decision, and the decision finds
/// the application.
#[test]
fn a_label_joins_an_application_and_a_decision_in_two_articles() {
    let service = service(&[&general_law(""), &application_and_decision_apart()]);
    assert_eq!(
        service
            .requested_decision("wet_vergunning", "4", DAY)
            .unwrap()
            .as_deref(),
        Some("wet_vergunning#6")
    );
    assert_eq!(
        service
            .applications_for("wet_vergunning", "6", DAY)
            .unwrap(),
        ["wet_vergunning#4"]
    );
    let submission = service.submission("wet_vergunning", "4", DAY).unwrap();
    assert_eq!(submission.map(|s| s.kind).as_deref(), Some("AANVRAAG"));
}

/// Two decisions in one law each have their own label, so each
/// application requests its own decision and not the other.
#[test]
fn two_labels_keep_two_procedures_of_one_law_apart() {
    // Each item lists the output it yields.
    let articles: Vec<String> = [
        ("1", "AANVRAAG", "standplaats", "standplaats_gevraagd"),
        ("2", "BESLUIT", "standplaats", "standplaats_verleend"),
        ("3", "AANVRAAG", "terras", "terras_gevraagd"),
        ("4", "BESLUIT", "terras", "terras_verleend"),
    ]
    .into_iter()
    .map(|(number, ty, label, output)| {
        let outputs = format!(", outputs: [{output}]");
        let items =
            format!("          - {{kind: wet_procedures#{ty}, procedure: {label}{outputs}}}");
        article(number, &items, output)
    })
    .collect();
    let vergunning = law("wet_vergunning", &articles);
    let service = service(&[&general_law(""), &vergunning]);
    let requested = |article: &str| {
        service
            .requested_decision("wet_vergunning", article, DAY)
            .unwrap()
    };
    assert_eq!(requested("1").as_deref(), Some("wet_vergunning#2"));
    assert_eq!(requested("3").as_deref(), Some("wet_vergunning#4"));
    let applications = |article: &str| {
        service
            .applications_for("wet_vergunning", article, DAY)
            .unwrap()
    };
    assert_eq!(applications("2"), ["wet_vergunning#1"]);
    assert_eq!(applications("4"), ["wet_vergunning#3"]);
}

/// A hook narrowed to an application for a beschikking, as Awb 4:2 is,
/// fires on an application whose transitions lead to a decision with the
/// legal character BESCHIKKING, also when that decision is taken in another
/// article.
#[test]
fn a_narrowing_on_an_application_follows_its_label() {
    let hook = r#"  - number: '1'
    text: Een aanvraag om een beschikking is ondertekend.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {kind: AANVRAAG, leads_to: {kind: BESLUIT, legal_character: BESCHIKKING}}
      execution:
        output:
          - {name: ondertekend, type: boolean}
        actions:
          - {output: ondertekend, value: true}
"#;
    let service = service(&[&general_law(hook), &application_and_decision_apart()]);
    let result = service
        .execute_act(
            "wet_vergunning",
            "4",
            "AANVRAAG",
            None,
            BTreeMap::from([("datum_ontvangst".to_string(), Value::String(DAY.into()))]),
            DAY,
        )
        .unwrap();
    assert_eq!(
        result.outputs.get("ondertekend"),
        Some(&Value::Bool(true)),
        "{:?}",
        result.outputs
    );
}

/// An article that holds only an application runs through the procedure of
/// its label: its AANVRAAG node, with the date of the application. The
/// procedure is named after its label.
#[test]
fn an_article_with_only_an_application_runs_its_stage_of_the_procedure() {
    let service = service(&[&general_law(""), &application_and_decision_apart()]);
    let stage = service
        .procedure_stage("wet_vergunning", "4", "AANVRAAG", DAY)
        .unwrap();
    assert_eq!(stage.procedure_id, "wet_vergunning#vergunning");
    assert_eq!(stage.act_date, ["datum_ontvangst"]);
    assert!(
        stage.requires.iter().any(|r| r.name == "datum_ontvangst"),
        "{:?}",
        stage.requires
    );
}

/// A qualified label joins a procedure in another law: the application in
/// `wet_aanvraag` requests the decision `wet_vergunning` takes.
#[test]
fn a_qualified_label_joins_a_procedure_of_another_law() {
    let asking = law(
        "wet_aanvraag",
        &[article(
            "1",
            "          - {kind: wet_procedures#AANVRAAG, procedure: 'wet_vergunning#vergunning', outputs: [gevraagd]}",
            "gevraagd",
        )],
    );
    let service = service(&[&general_law(""), &application_and_decision_apart(), &asking]);
    assert_eq!(
        service
            .requested_decision("wet_aanvraag", "1", DAY)
            .unwrap()
            .as_deref(),
        Some("wet_vergunning#6")
    );
    // The deciding law first, then the others.
    assert_eq!(
        service
            .applications_for("wet_vergunning", "6", DAY)
            .unwrap(),
        ["wet_vergunning#4", "wet_aanvraag#1"]
    );
}

/// Two items of one procedure that each lead on, but that no transition
/// orders, are two starts: an error when the procedure runs, with a message
/// that names both. An item from and to which no transition leads stands on
/// its own instead.
#[test]
fn two_starts_in_one_procedure_are_an_error() {
    let two = law(
        "wet_vergunning",
        &[
            article(
                "4",
                "          - {kind: wet_procedures#AANVRAAG, procedure: vergunning, outputs: [aangevraagd]}",
                "aangevraagd",
            ),
            article(
                "5",
                "          - {kind: wet_procedures#BEZWAAR, procedure: vergunning, outputs: [bezwaard]}",
                "bezwaard",
            ),
            article(
                "6",
                "          - {kind: wet_procedures#BESLUIT, procedure: vergunning, outputs: [verleend]}",
                "verleend",
            ),
        ],
    );
    // An objection leads on to the decision as well (the `hooks` slot of
    // `templates` continues the list of transitions).
    let general = general_law("        - {from: {kind: BEZWAAR}, to: {kind: BESLUIT}}\n");
    // Loading does not depend on the transitions: the regelwerk loads.
    let service = service(&[&general, &two]);
    let error = service
        .requested_decision("wet_vergunning", "4", DAY)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("two starts")
            && error.contains("wet_vergunning#4")
            && error.contains("wet_vergunning#5"),
        "{error}"
    );
}

/// Transitions that lead back to where they started give a procedure
/// without a start: an error that names the items.
#[test]
fn a_cycle_of_transitions_is_an_error() {
    let cycle = general_law(
        r#"  - number: terug
    text: Na het besluit weer een aanvraag.
    machine_readable:
      procedure_transitions:
        - {from: {kind: BESLUIT}, to: {kind: AANVRAAG}}
"#,
    );
    let service = service(&[&cycle, &application_and_decision_apart()]);
    let error = service
        .requested_decision("wet_vergunning", "4", DAY)
        .unwrap_err()
        .to_string();
    assert!(error.contains("cycle"), "{error}");
}

/// Whether a regelwerk loads, and what its items are, does not depend on
/// the order the regelwerken load in: the places follow from the
/// transitions that are loaded when the article runs.
#[test]
fn the_order_of_loading_does_not_matter() {
    let templates = general_law("");
    let law = application_and_decision_apart();
    for order in [[&templates, &law], [&law, &templates]] {
        let service = service(&[order[0].as_str(), order[1].as_str()]);
        assert_eq!(
            service
                .requested_decision("wet_vergunning", "4", DAY)
                .unwrap()
                .as_deref(),
            Some("wet_vergunning#6")
        );
    }
}

/// A label whose decision no loaded regelwerk takes requests none: the
/// application starts the procedure, and the node of the decision stays
/// unfilled.
#[test]
fn a_label_without_a_decision_requests_none() {
    let alone = law(
        "wet_vergunning",
        &[article(
            "4",
            "          - {kind: wet_procedures#AANVRAAG, procedure: vergunning, outputs: [aangevraagd]}",
            "aangevraagd",
        )],
    );
    let service = service(&[&general_law(""), &alone]);
    assert_eq!(
        service
            .requested_decision("wet_vergunning", "4", DAY)
            .unwrap(),
        None
    );
}

/// An item without a label stays in the procedure of its article, also
/// beside an item of the same article that carries a label.
#[test]
fn an_item_without_a_label_stays_in_its_article() {
    let beside = law(
        "wet_vergunning",
        &[
            article(
                "4",
                "          - {kind: wet_procedures#AANVRAAG, procedure: vergunning, outputs: [aangevraagd]}\n          - {kind: wet_procedures#BESLUIT, variant: wet_procedures#AFWIJZING}",
                "aangevraagd",
            ),
            article(
                "6",
                "          - {kind: wet_procedures#BESLUIT, legal_character: BESCHIKKING, procedure: vergunning, variant: wet_procedures#TOEKENNING, outputs: [verleend]}",
                "verleend",
            ),
        ],
    );
    let service = service(&[&general_law(""), &beside]);
    // The application belongs to the label, the decision beside it to
    // article 4 alone: each procedure has its own decision.
    assert_eq!(
        service
            .requested_decision("wet_vergunning", "4", DAY)
            .unwrap()
            .as_deref(),
        Some("wet_vergunning#6")
    );
    assert!(
        service
            .applications_for("wet_vergunning", "4", DAY)
            .unwrap()
            .is_empty()
    );
}

/// A regelwerk below schema v0.10.0 that names an article with `requests`
/// joins the procedure of that article, and where the decision there
/// carries a label, the procedure of the label: found from either side.
#[test]
fn an_old_request_joins_the_label_of_the_article_it_names() {
    let old = r#"
$id: wet_oud
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Een aanvraag bij een andere wet.
    machine_readable:
      execution:
        produces:
          - {type: AANVRAAG, requests: 'wet_vergunning#6', outputs: [gevraagd]}
        output:
          - {name: gevraagd, type: boolean}
        actions:
          - {output: gevraagd, value: true}
"#;
    let service = service(&[&general_law(""), &application_and_decision_apart(), old]);
    assert_eq!(
        service
            .requested_decision("wet_oud", "1", DAY)
            .unwrap()
            .as_deref(),
        Some("wet_vergunning#6")
    );
    assert_eq!(
        service
            .applications_for("wet_vergunning", "6", DAY)
            .unwrap(),
        ["wet_vergunning#4", "wet_oud#1"]
    );
}

/// On schema v0.10.0 an item that no loaded transition orders stands on its
/// own (RFC-062): an article with two such items runs, and concludes with
/// neither, since nothing orders them.
#[test]
fn items_on_their_own_take_no_decision() {
    let two = law(
        "wet_vergunning",
        &[declaring(
            &["BESLUIT", "TOETS"],
            article(
                "1",
                "          - {kind: BESLUIT}\n          - {kind: TOETS}",
                "verleend",
            ),
        )],
    );
    let service = service(&[&two]);
    let result = service
        .evaluate_law_output("wet_vergunning", "verleend", BTreeMap::new(), DAY)
        .unwrap();
    assert_eq!(result.outputs["verleend"], Value::Bool(true));
    let law = service
        .resolver()
        .get_law_for_date("wet_vergunning", None)
        .unwrap();
    let roles = service
        .article_roles(
            "wet_vergunning",
            law.find_article_by_number("1").unwrap(),
            None,
        )
        .unwrap();
    assert_eq!(roles.concluding(), None);
    assert_eq!(roles.alone().len(), 2);
}

/// An act is one by its kind and its procedure (RFC-062): one article may
/// take two decisions under two labels, and refuses two of one kind under
/// one label.
#[test]
fn an_act_is_one_by_its_kind_and_procedure() {
    let two = law(
        "wet_vergunning",
        &[article(
            "6",
            "          - {kind: wet_procedures#BESLUIT, procedure: vergunning, outputs: [verleend]}\n          - {kind: wet_procedures#BESLUIT, procedure: ontheffing, outputs: [ontheffing_verleend]}",
            "verleend",
        )
        .replace(
            "        output:\n",
            "        output:\n          - {name: ontheffing_verleend, type: boolean}\n",
        )
        .replace(
            "        actions:\n",
            "        actions:\n          - {output: ontheffing_verleend, value: true}\n",
        )],
    );
    service(&[&general_law(""), &two]);

    let same = law(
        "wet_vergunning",
        &[article(
            "6",
            "          - {kind: wet_procedures#BESLUIT, legal_character: BESCHIKKING, procedure: vergunning, variant: wet_procedures#TOEKENNING}\n          - {kind: wet_procedures#BESLUIT, legal_character: BESCHIKKING, procedure: vergunning, variant: wet_procedures#TOEKENNING}",
            "verleend",
        )],
    );
    let mut service = LawExecutionService::new();
    let e = service.load_law(&same).unwrap_err().to_string();
    assert!(
        e.contains("lists two acts of kind 'BESLUIT' in one procedure"),
        "{e}"
    );
}

/// Without a label a procedure is named after the article of its start
/// (RFC-062), and its nodes follow the transitions from there.
#[test]
fn a_procedure_without_a_label_is_named_after_its_start() {
    let together = law(
        "wet_vergunning",
        &[article(
            "6",
            "          - {kind: wet_procedures#AANVRAAG, outputs: [aangevraagd]}\n          - {kind: wet_procedures#BESLUIT}",
            "aangevraagd",
        )],
    );
    let service = service(&[&general_law(""), &together]);
    let law = service
        .resolver()
        .get_law_for_date("wet_vergunning", None)
        .unwrap();
    let article = law.find_article_by_number("6").unwrap();
    let procedure = service
        .procedure_of("wet_vergunning", article, None)
        .unwrap()
        .unwrap();
    assert_eq!(procedure.id, "wet_vergunning#6");
    let stages: Vec<&str> = procedure.stages.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(stages, ["AANVRAAG", "BESLUIT", "BEKENDMAKING"]);
}

/// An item that no transition leads from or to, on its own, follows no
/// procedure: it runs as an article.
#[test]
fn a_lone_item_follows_no_procedure() {
    let alone = law(
        "wet_vergunning",
        &[declaring(
            &["TOETS"],
            article("6", "          - {kind: TOETS}", "verleend"),
        )],
    );
    let service = service(&[&general_law(""), &alone]);
    let law = service
        .resolver()
        .get_law_for_date("wet_vergunning", None)
        .unwrap();
    let article = law.find_article_by_number("6").unwrap();
    assert!(
        service
            .procedure_of("wet_vergunning", article, None)
            .unwrap()
            .is_none()
    );
}

/// Two acts of one kind in one article and procedure are refused, also when
/// their variants differ: a node of a procedure is the act of its kind in
/// its article, and a variant is what a record turns out to be, so an
/// advance and the decision that settles it would be one node. Until an
/// act can carry a name of its own, they go in two articles (RFC-062).
#[test]
fn two_acts_of_one_kind_in_one_article_and_procedure_are_refused() {
    let subsidy = law(
        "wet_vergunning",
        &[article(
            "8",
            "          - {kind: wet_procedures#AANVRAAG, procedure: subsidie}\n          \
             - {kind: wet_procedures#BESLUIT, procedure: subsidie, variant: wet_procedures#TOEKENNING, outputs: [verleend]}\n          \
             - {kind: wet_procedures#BESLUIT, procedure: subsidie, variant: wet_procedures#AFWIJZING, outputs: [vastgesteld]}",
            "verleend",
        )
        .replace(
            "        output:\n",
            "        output:\n          - {name: vastgesteld, type: boolean}\n",
        )
        .replace(
            "        actions:\n",
            "        actions:\n          - {output: vastgesteld, value: true}\n",
        )],
    );
    let mut service = LawExecutionService::new();
    service.load_law(&general_law("")).unwrap();
    let e = service.load_law(&subsidy).unwrap_err().to_string();
    assert!(
        e.contains("article 8 lists two acts of kind 'BESLUIT' in one procedure"),
        "{e}"
    );
    assert!(e.contains("put them in two articles"), "{e}");
}

/// The advance and the settlement in two articles under one label: each
/// article concludes with its own decision, and the transition that article
/// 9 declares from the decision of article 8 leads on to the settlement.
/// Each is a node of its own, by its article, and is named so.
#[test]
fn an_advance_in_an_article_of_its_own_concludes_that_article() {
    let general = general_law(
        r#"  - number: voorschot
    text: Een besluit kan een voorschot zijn of een vaststelling.
    machine_readable:
      act_kinds:
        - extends: BESLUIT
          variants: [VOORSCHOT, VASTSTELLING]
"#,
    );
    let subsidy = law(
        "wet_vergunning",
        &[
            article(
                "4",
                "          - {kind: wet_procedures#AANVRAAG, procedure: subsidie}",
                "aangevraagd",
            ),
            article(
                "8",
                "          - {kind: wet_procedures#BESLUIT, procedure: subsidie, variant: wet_procedures#VOORSCHOT, outputs: [voorschot_verleend]}",
                "voorschot_verleend",
            ),
            article(
                "9",
                "          - {kind: wet_procedures#BESLUIT, procedure: subsidie, variant: wet_procedures#VASTSTELLING, outputs: [vastgesteld]}",
                "vastgesteld",
            )
            .replacen(
                "    machine_readable:\n",
                "    machine_readable:\n      procedure_transitions:\n        - from: {kind: wet_procedures#BESLUIT, article: '8'}\n          to: {kind: wet_procedures#BESLUIT, article: '9'}\n",
                1,
            ),
        ],
    );
    let service = service(&[&general, &subsidy]);
    let law = service
        .resolver()
        .get_law_for_date("wet_vergunning", None)
        .unwrap();
    for (number, variant) in [
        ("8", "wet_procedures#VOORSCHOT"),
        ("9", "wet_procedures#VASTSTELLING"),
    ] {
        let article = law.find_article_by_number(number).unwrap();
        let roles = service
            .article_roles("wet_vergunning", article, None)
            .unwrap();
        let concluding = roles.concluding().expect("each article concludes");
        assert_eq!(concluding.variant(), Some(variant));
    }
    let article = law.find_article_by_number("8").unwrap();
    let procedure = service
        .procedure_of("wet_vergunning", article, None)
        .unwrap()
        .expect("the items form a procedure");
    let stages: Vec<&str> = procedure.stages.iter().map(|s| s.name.as_str()).collect();
    assert!(
        stages.starts_with(&[
            "AANVRAAG",
            "BESLUIT/wet_vergunning#8",
            "BESLUIT/wet_vergunning#9"
        ]),
        "{stages:?}"
    );
}

/// The kinds and transitions of [the variant tests]: after a grant the
/// permit can be handed out (UITREIKING), and after that it can
/// be registered (INSCHRIJVING). `facts` is added to article `uitreiking`:
/// what it performs as a fact, if anything.
fn handing_out_law(facts: &str) -> String {
    general_law(&format!(
        r#"  - number: uitreiking
    text: Na een besluit tot toekenning kan de vergunning worden uitgereikt en daarna ingeschreven.
    machine_readable:
      act_kinds:
        - kind: UITREIKING
        - kind: INSCHRIJVING
      procedure_transitions:
        - from: {{kind: BESLUIT, variant: TOEKENNING}}
          to: {{kind: UITREIKING}}
        - {{from: {{kind: UITREIKING}}, to: {{kind: INSCHRIJVING}}}}
{facts}"#
    ))
}

/// Article 6 grants or refuses: the variant of its decision follows from
/// the output `soort_besluit`.
fn granting_or_refusing() -> String {
    law(
        "wet_vergunning",
        &[r#"  - number: '6'
    text: De vergunning wordt verleend of geweigerd.
    machine_readable:
      execution:
        acts:
          - {kind: wet_procedures#BESLUIT, variant: $soort_besluit, outputs: [soort_besluit]}
        parameters:
          - {name: aanvaardbaar, type: boolean}
        output:
          - {name: soort_besluit, type: string}
        actions:
          - output: soort_besluit
            value:
              operation: IF
              cases:
                - {when: $aanvaardbaar, then: wet_procedures#TOEKENNING}
              default: wet_procedures#AFWIJZING
"#
        .to_string()],
    )
}

/// The stages of the procedure of article 6 of `wet_vergunning`.
fn stages_of_article_6(service: &LawExecutionService) -> Vec<String> {
    let law = service
        .resolver()
        .get_law_for_date("wet_vergunning", None)
        .unwrap();
    let article = law.find_article_by_number("6").unwrap();
    let procedure = service
        .procedure_of("wet_vergunning", article, None)
        .unwrap()
        .unwrap();
    procedure.stages.into_iter().map(|s| s.name).collect()
}

/// A transition narrowed to a variant leads on from a decision whose variant
/// follows from an output (`variant: $<output>`): which variant it is, the
/// run tells, so the act the transition leads to is in its procedure
/// (RFC-062).
#[test]
fn a_transition_from_a_variant_leads_on_from_a_variant_that_follows_from_an_output() {
    let service = service(&[&handing_out_law(""), &granting_or_refusing()]);
    assert_eq!(
        stages_of_article_6(&service),
        ["BESLUIT", "BEKENDMAKING", "UITREIKING", "INSCHRIJVING"]
    );
}

/// An act that lists no outputs computes nothing: a cell records it apart,
/// with its article as the basis. The run of the decision does not perform
/// it, nor the act that follows only it (RFC-062).
#[test]
fn an_act_recorded_as_a_fact_is_no_stage_of_the_run() {
    let facts = "      execution:
        acts:
          - kind: UITREIKING
            competent_authority: {name: college van burgemeester en wethouders}
            parameters: [vergunninghouder]
        parameters:
          - {name: vergunninghouder, type: string}
";
    let service = service(&[&handing_out_law(facts), &granting_or_refusing()]);
    assert_eq!(stages_of_article_6(&service), ["BESLUIT", "BEKENDMAKING"]);
}

/// A variant in a transition is a condition on its edge, not a part of the
/// node (RFC-062): the procedure holds the act the transition leads to
/// whatever variant the decision turns out to have, the stage of that act
/// names the condition with the transition that sets it, and the act is
/// performed after a refusal too. Whether the records meet it is for a view
/// of the procedure to show (#2303), not for the run to refuse.
#[test]
fn a_variant_in_a_transition_is_a_condition_on_its_edge() {
    let service = service(&[&handing_out_law(""), &granting_or_refusing()]);
    assert_eq!(
        stages_of_article_6(&service),
        ["BESLUIT", "BEKENDMAKING", "UITREIKING", "INSCHRIJVING"]
    );
    let handing_out = service
        .procedure_stage("wet_vergunning", "6", "UITREIKING", DAY)
        .unwrap();
    let conditions = &handing_out.grounds.conditions;
    assert_eq!(conditions.len(), 1, "{conditions:?}");
    assert_eq!(conditions[0].declared_in, "wet_procedures#uitreiking");
    assert_eq!(conditions[0].written_in, "wet_procedures");
    assert_eq!(conditions[0].from.variant(), Some("TOEKENNING"));
    // The registration follows the handing out without a condition.
    let registration = service
        .procedure_stage("wet_vergunning", "6", "INSCHRIJVING", DAY)
        .unwrap();
    assert!(registration.grounds.conditions.is_empty());
    // After a refusal the handing out is still performed.
    let mut parameters = BTreeMap::new();
    parameters.insert("aanvaardbaar".to_string(), Value::Bool(false));
    service
        .execute_act_in(
            "wet_vergunning",
            "6",
            "UITREIKING",
            None,
            parameters,
            regelrecht_engine::Call::default(),
            DAY,
        )
        .unwrap();
}

/// Two decisions of one procedure in two articles, whose variants follow
/// from an output, and a transition from the one to the other by article:
/// each decision is a node of its own, by its article, so the procedure has
/// one start and both decisions run (RFC-062). With a node of a kind and a
/// variant, the two fell together and the second counted as a second start.
#[test]
fn two_decisions_in_two_articles_ordered_by_article_are_two_nodes() {
    let decision = |number: &str, verdict: &str| {
        format!(
            r#"  - number: '{number}'
    text: Het college beslist over de subsidie.
    machine_readable:
      execution:
        acts:
          - {{kind: wet_procedures#BESLUIT, procedure: subsidie, variant: ${verdict}, outputs: [{verdict}]}}
        parameters:
          - {{name: voldoet, type: boolean}}
        output:
          - {{name: {verdict}, type: string}}
        actions:
          - output: {verdict}
            value:
              operation: IF
              cases:
                - {{when: $voldoet, then: wet_procedures#TOEKENNING}}
              default: wet_procedures#AFWIJZING
"#
        )
    };
    let subsidy = law(
        "wet_subsidie",
        &[
            article(
                "1",
                "          - {kind: wet_procedures#AANVRAAG, procedure: subsidie}",
                "aangevraagd",
            ),
            decision("2", "verlening"),
            decision("3", "vaststelling").replacen(
                "    machine_readable:\n",
                "    machine_readable:\n      procedure_transitions:\n        - from: {kind: wet_procedures#BESLUIT, article: '2'}\n          to: {kind: wet_procedures#BESLUIT, article: '3'}\n",
                1,
            ),
        ],
    );
    let service = service(&[&general_law(""), &subsidy]);
    let law = service
        .resolver()
        .get_law_for_date("wet_subsidie", None)
        .unwrap();
    let procedure = service
        .procedure_of(
            "wet_subsidie",
            law.find_article_by_number("2").unwrap(),
            None,
        )
        .unwrap()
        .expect("the items form a procedure");
    let stages: Vec<&str> = procedure.stages.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        stages,
        [
            "AANVRAAG",
            "BESLUIT/wet_subsidie#2",
            "BESLUIT/wet_subsidie#3",
            "BEKENDMAKING"
        ]
    );
    for (number, output, voldoet, variant) in [
        ("2", "verlening", true, "wet_procedures#TOEKENNING"),
        ("3", "vaststelling", false, "wet_procedures#AFWIJZING"),
    ] {
        let mut parameters = BTreeMap::new();
        parameters.insert("voldoet".to_string(), Value::Bool(voldoet));
        let result = service
            .execute_act_in(
                "wet_subsidie",
                number,
                "wet_procedures#BESLUIT",
                None,
                parameters,
                regelrecht_engine::Call::default(),
                DAY,
            )
            .unwrap();
        assert_eq!(result.outputs[output], Value::String(variant.to_string()));
        // Each article runs at the stage of its own decision.
        assert_eq!(
            service
                .stage_performing("wet_subsidie", number, "wet_procedures#BESLUIT", DAY)
                .unwrap(),
            format!("BESLUIT/wet_subsidie#{number}")
        );
    }
}

/// A transition from an announcement narrowed by `refers_to`, as Awb 7:12
/// writes the notice after the announcement of the decision on an
/// objection: the notice follows the announcement in the procedure of that
/// decision, and in no other, since what an announcement refers to follows
/// from the decision before it (RFC-062).
#[test]
fn a_transition_from_an_act_that_refers_to_a_decision_follows_its_announcement() {
    let general = general_law(
        r#"  - number: '7'
    text: Op het bezwaar beslist het bestuursorgaan.
    machine_readable:
      procedure_transitions:
        - from: {kind: BEZWAAR}
          to: {kind: BESLUIT, article: '7'}
      execution:
        acts:
          - {kind: BEZWAAR}
          - {kind: BESLUIT, outputs: [herzien]}
        output:
          - {name: herzien, type: boolean}
        actions:
          - {output: herzien, value: true}
  - number: mededeling
    text: Na de bekendmaking van de beslissing op het bezwaar volgt een mededeling.
    machine_readable:
      act_kinds:
        - kind: MEDEDELING
      procedure_transitions:
        - from:
            kind: BEKENDMAKING
            refers_to: {kind: BESLUIT, article: '7'}
          to: {kind: MEDEDELING}
"#,
    );
    let service = service(&[&general, &application_and_decision_apart()]);
    let procedures = service
        .resolver()
        .get_law_for_date("wet_procedures", None)
        .unwrap();
    let objection = service
        .procedure_of(
            "wet_procedures",
            procedures.find_article_by_number("7").unwrap(),
            None,
        )
        .unwrap()
        .expect("the objection starts a procedure");
    let stages: Vec<&str> = objection.stages.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(stages, ["BEZWAAR", "BESLUIT", "BEKENDMAKING", "MEDEDELING"]);
    let notice = service
        .procedure_stage("wet_procedures", "7", "MEDEDELING", DAY)
        .unwrap();
    assert_eq!(notice.grounds.led_by, ["wet_procedures#mededeling"]);
    assert!(
        notice.grounds.conditions[0].from.refers_to.is_some(),
        "{:?}",
        notice.grounds
    );

    // The announcement of another decision is followed by no notice.
    let permit = service
        .resolver()
        .get_law_for_date("wet_vergunning", None)
        .unwrap();
    let decision = service
        .procedure_of(
            "wet_vergunning",
            permit.find_article_by_number("6").unwrap(),
            None,
        )
        .unwrap()
        .expect("the application and the decision form a procedure");
    let stages: Vec<&str> = decision.stages.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(stages, ["AANVRAAG", "BESLUIT", "BEKENDMAKING"]);
}
