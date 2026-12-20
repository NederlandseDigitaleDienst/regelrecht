//! `produces` in either form (schema v0.8.1, RFC-045): one object, or a
//! list of items that each say with `type` what they are, and own their
//! parameters and outputs. Readers go through the article's helpers, and
//! what each item is to its procedure through `ArticleRoles`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use regelrecht_law_model::{ArticleBasedLaw, ArticleRoles, Place, Role};

fn law(produces: &str) -> Result<ArticleBasedLaw, serde_yaml_ng::Error> {
    serde_yaml_ng::from_str(&format!(
        r#"
$id: wet_verlof
regulatory_layer: WET
publication_date: '2026-10-14'
articles:
  - number: '1'
    text: Het hoofd verleent op aanvraag verlof.
    machine_readable:
      execution:
        produces:
{produces}
        parameters:
          - {{name: dagen, type: number}}
          - {{name: reden, type: string}}
        output:
          - {{name: verlof_verleend, type: boolean}}
          - {{name: ontvangen, type: boolean}}
"#
    ))
}

/// The places transitions give these items: a submission kind leads on to
/// the decision beside it. In the engine the loaded transitions say it
/// (RFC-062); this test gives them as such transitions would. The
/// regelwerk has no `$schema`, so it reads as one below schema v0.10.0.
fn by_kind(article: &regelrecht_law_model::Article) -> ArticleRoles<'_> {
    ArticleRoles::new(article, true, |i| Place {
        role: Role::Node,
        leads_on: matches!(i.item_type.as_str(), "AANVRAAG" | "BEZWAAR" | "BEROEP"),
        leads_to_own_kind: false,
    })
}

/// The characteristic of the record the article concludes with.
fn concluding_characteristic<'a>(roles: &ArticleRoles<'a>) -> Option<&'a str> {
    roles.concluding().and_then(|d| roles.characteristic(d))
}

const LIST: &str = "          - type: AANVRAAG
            requests: wet_verlof#1
            parameters: [dagen]
          - type: BESCHIKKING
            decision_type: TOEKENNING
            outputs: [verlof_verleend]";

#[test]
fn a_list_item_says_what_it_is_with_type_and_owns_its_parameters_and_outputs() {
    let law = law(LIST).unwrap();
    let article = &law.articles[0];
    let roles = by_kind(article);
    assert!(article.produces_list());
    let submission = roles.submission().unwrap();
    assert_eq!(roles.submission_kind(submission), Some("AANVRAAG"));
    assert_eq!(roles.characteristic(submission), None);
    assert_eq!(submission.requests(), Some("wet_verlof#1"));
    assert_eq!(article.parameters_of(submission), ["dagen"]);
    // The submission lists no outputs, so it yields none.
    assert!(roles.outputs_of(submission).is_empty());
    let decision = roles.concluding().unwrap();
    assert_eq!(roles.characteristic(decision), Some("BESCHIKKING"));
    assert_eq!(decision.decision_type(), Some("TOEKENNING"));
    assert_eq!(roles.outputs_of(decision), ["verlof_verleend"]);
    assert!(article.parameters_of(decision).is_empty());
}

#[test]
fn an_objection_is_a_submission_and_the_decision_on_it_the_decision() {
    // As Awb 7:11 writes it (RFC-045 §7): the objection, and the decision on it.
    let law = law("          - type: BEZWAAR
            requests: wet_verlof#1
          - type: BESCHIKKING
            outputs: [verlof_verleend]")
    .unwrap();
    let article = &law.articles[0];
    let roles = by_kind(article);
    let submission = roles.submission().unwrap();
    assert_eq!(roles.submission_kind(submission), Some("BEZWAAR"));
    assert_eq!(roles.characteristic(submission), None);
    let decision = roles.concluding().unwrap();
    assert_eq!(roles.characteristic(decision), Some("BESCHIKKING"));
    assert_eq!(roles.submission_kind(decision), None);
    assert_eq!(roles.outputs_of(decision), ["verlof_verleend"]);
}

#[test]
fn an_appeal_is_a_submission_and_the_judgment_on_it_the_decision() {
    // As Awb 8:70 writes it (schema v0.8.10): the appeal, and the judgment.
    let law = law("          - type: BEROEP
            requests: wet_verlof#1
          - type: UITSPRAAK
            outputs: [verlof_verleend]")
    .unwrap();
    let article = &law.articles[0];
    let roles = by_kind(article);
    let submission = roles.submission().unwrap();
    assert_eq!(roles.submission_kind(submission), Some("BEROEP"));
    assert_eq!(roles.characteristic(submission), None);
    let decision = roles.concluding().unwrap();
    assert_eq!(roles.characteristic(decision), Some("UITSPRAAK"));
    assert_eq!(roles.submission_kind(decision), None);
}

#[test]
fn the_decision_without_outputs_yields_every_output_no_item_lists() {
    let law = law("          - type: AANVRAAG
            requests: wet_verlof#1
            parameters: [dagen]
          - type: BESCHIKKING")
    .unwrap();
    let article = &law.articles[0];
    let roles = by_kind(article);
    let submission = roles.submission().unwrap();
    assert!(roles.outputs_of(submission).is_empty());
    let decision = roles.concluding().unwrap();
    assert_eq!(roles.outputs_of(decision), ["verlof_verleend", "ontvangen"]);
}

#[test]
fn the_object_form_is_one_item_with_every_parameter_and_output() {
    let law = law("          legal_character: BESCHIKKING\n          submission: {kind: AANVRAAG}")
        .unwrap();
    let article = &law.articles[0];
    let roles = by_kind(article);
    assert!(!article.produces_list());
    let item = roles.submission().unwrap();
    assert_eq!(roles.concluding(), Some(item));
    assert_eq!(article.parameters_of(item), ["dagen", "reden"]);
    assert_eq!(roles.outputs_of(item), ["verlof_verleend", "ontvangen"]);
    assert_eq!(item.requests(), None);
}

#[test]
fn each_form_serializes_back_as_written() {
    for produces in [
        LIST,
        "          legal_character: BESCHIKKING\n          submission: {kind: AANVRAAG}",
    ] {
        let law = law(produces).unwrap();
        let again: ArticleBasedLaw =
            serde_yaml_ng::from_str(&serde_yaml_ng::to_string(&law).unwrap()).unwrap();
        assert_eq!(again, law);
    }
}

#[test]
fn a_list_item_refuses_the_fields_of_the_object_form_and_a_requests_that_names_no_article() {
    for (produces, why) in [
        ("          - submission: {kind: AANVRAAG}", "submission"),
        (
            "          - legal_character: BESCHIKKING",
            "legal_character",
        ),
        (
            "          - type: AANVRAAG\n            requests: BESCHIKKING",
            "requests",
        ),
    ] {
        assert!(
            law(produces).is_err(),
            "{why} must not parse in a list item"
        );
    }
}

/// Each form reports its own error, not that the value matches neither form.
#[test]
fn an_error_inside_either_form_is_reported_as_written() {
    for (produces, expected) in [
        (
            "          legal_character: BESCHIKKING\n          submission: {kind: AANVRAAG, soort: x}",
            "unknown field `soort`",
        ),
        (
            "          - type: AANVRAAG\n            soort: x",
            "unknown field `soort`",
        ),
    ] {
        let message = law(produces).unwrap_err().to_string();
        assert!(message.contains(expected), "got: {message}");
        assert!(
            !message.contains("did not match any variant"),
            "got: {message}"
        );
    }
}

/// From schema v0.10.0 the transitions give each item its place
/// (RFC-062). The same items read as items on their own and as an
/// application with the decision on it, as the places say.
#[test]
fn what_an_item_is_follows_from_the_place_it_is_given() {
    let law = law("          - type: AANVRAAG
            parameters: [dagen]
          - type: BESLUIT
            outputs: [verlof_verleend]")
    .unwrap();
    let article = &law.articles[0];
    let staged = ArticleRoles::new(article, false, |i| Place {
        role: Role::Node,
        leads_on: i.item_type == "AANVRAAG",
        leads_to_own_kind: false,
    });
    let submission = staged.submission().unwrap();
    assert_eq!(staged.role(submission), Some(Role::Node));
    assert_eq!(staged.submission_kind(submission), Some("AANVRAAG"));
    let decision = staged.concluding().unwrap();
    assert_eq!(staged.kind(decision), Some("BESLUIT"));

    // An item on its own is no submission, and two of them without an
    // order between them leave nothing the article concludes with.
    let alone = ArticleRoles::new(article, false, |_| Place {
        role: Role::Alone,
        leads_on: false,
        leads_to_own_kind: false,
    });
    assert_eq!(alone.submission(), None);
    assert_eq!(alone.concluding(), None);
    assert_eq!(alone.alone().len(), 2);
}

/// The object form says its roles itself: `legal_character` is the decision
/// and `submission` the submission, whatever places the list form is given.
#[test]
fn the_object_form_says_its_own_roles() {
    let law = law("          legal_character: BESCHIKKING\n          submission: {kind: AANVRAAG}")
        .unwrap();
    let article = &law.articles[0];
    let roles = ArticleRoles::new(article, true, |_| Place {
        role: Role::Alone,
        leads_on: false,
        leads_to_own_kind: false,
    });
    assert_eq!(concluding_characteristic(&roles), Some("BESCHIKKING"));
    assert_eq!(roles.submission_kind_of_article(), Some("AANVRAAG"));
}

/// The same article with `acts` in place of `produces` and `kind` in place
/// of `type`, as schema v0.10.0 writes it (RFC-062).
fn with_acts(acts: &str) -> Result<ArticleBasedLaw, serde_yaml_ng::Error> {
    serde_yaml_ng::from_str(&format!(
        r#"
$id: wet_verlof
regulatory_layer: WET
publication_date: '2026-10-14'
articles:
  - number: '1'
    text: Het hoofd verleent op aanvraag verlof.
    machine_readable:
      execution:
        acts:
{acts}
        parameters:
          - {{name: dagen, type: number}}
"#
    ))
}

const ACTS: &str = "          - kind: AANVRAAG
            parameters: [dagen]
          - kind: BESLUIT
            legal_character: BESCHIKKING
            variant: TOEKENNING";

#[test]
fn acts_read_as_the_items_of_a_list_with_their_kind() {
    let law = with_acts(ACTS).unwrap();
    let execution = law.articles[0]
        .machine_readable
        .as_ref()
        .and_then(|m| m.execution.as_ref())
        .unwrap();
    assert!(execution.acts_form);
    let kinds: Vec<_> = law.articles[0]
        .get_produced()
        .iter()
        .map(|p| p.item_type().unwrap_or_default())
        .collect();
    assert_eq!(kinds, ["AANVRAAG", "BESLUIT"]);
}

#[test]
fn acts_serialize_back_as_acts_with_the_kind_first() {
    let law = with_acts(ACTS).unwrap();
    let written = serde_yaml_ng::to_string(&law).unwrap();
    assert!(written.contains("acts:\n"), "got: {written}");
    assert!(!written.contains("produces"), "got: {written}");
    assert!(written.contains("- kind: BESLUIT\n"), "got: {written}");
    let again: ArticleBasedLaw = serde_yaml_ng::from_str(&written).unwrap();
    assert_eq!(again, law);
}

#[test]
fn acts_are_a_list_and_never_beside_produces() {
    assert!(
        with_acts("          kind: BESLUIT").is_err(),
        "acts has no object form"
    );
    let both = with_acts("          - kind: BESLUIT\n        produces:\n          - type: BESLUIT")
        .unwrap_err()
        .to_string();
    assert!(both.contains("not both"), "got: {both}");
}
