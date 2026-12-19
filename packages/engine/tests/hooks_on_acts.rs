//! Hooks fire on acts (RFC-062).
//!
//! A stage names the act it performs (`stages[].act`); a hook names the kind
//! of act it fires on (`applies_to.act`), narrowed by `basis` to the act of
//! one article and by `legal_character` and `variant` to the decision the act
//! concerns, which for a submission is the decision it requests. A hook that
//! reads the act it fires on gets its record, with kind and variant (issue
//! #2272). A hook written before schema v0.10.0 fires where it fired before.

// Allowed crate-wide: test helpers outside a `#[test]` fn may unwrap, expect and
// panic too, because that is how a failing fixture reports itself.
// `allow-*-in-tests` in clippy.toml only reaches `#[test]` fns.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use regelrecht_engine::{ArticleResult, Call, LawExecutionService, Value};
use std::collections::BTreeMap;

const DATE: &str = "2026-06-01";

const V0_10_0: &str = "$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json";

/// A procedure whose stages name their act, as the general law declares it:
/// the application, a period without an act, the decision, and its
/// announcement. Beside it a procedure for a decision nobody applied for,
/// which starts at the decision.
fn general_law(hooks: &str) -> String {
    format!(
        r#"{V0_10_0}
$id: wet_procedure
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
procedure_templates:
  - id: besluit
    default: true
    applies_to: {{legal_character: BESCHIKKING}}
    stages:
      - {{name: INDIENING, act: AANVRAAG}}
      - {{name: BEHANDELING}}
      - {{name: BESLUIT, act: BESCHIKKING}}
      - {{name: BEKENDMAKING, act: BEKENDMAKING}}
  - id: ambtshalve
    applies_to: {{legal_character: BESCHIKKING}}
    stages:
      - {{name: BESLUIT, act: BESCHIKKING}}
      - {{name: BEKENDMAKING, act: BEKENDMAKING}}
articles:{articles}"#,
        articles = if hooks.is_empty() {
            " []\n".to_string()
        } else {
            format!("\n{hooks}")
        }
    )
}

/// A hook article `number` on `applies_to` that gives `output` true, and
/// reads the record it fires on into `<output>_soort`, `<output>_variant`
/// and `<output>_grondslag`.
fn hook(number: &str, applies_to: &str, output: &str) -> String {
    format!(
        r#"  - number: '{number}'
    text: Een eis bij een handeling.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {applies_to}
      execution:
        parameters:
          - {{name: vastlegging, type: decision, required: false, nullable: true}}
        output:
          - {{name: {output}, type: boolean}}
          - {{name: {output}_soort, type: string, nullable: true}}
          - {{name: {output}_variant, type: string, nullable: true}}
          - {{name: {output}_grondslag, type: string, nullable: true}}
        actions:
          - {{output: {output}, value: true}}
          - {{output: {output}_soort, value: $vastlegging.kind}}
          - {{output: {output}_variant, value: $vastlegging.variant}}
          - {{output: {output}_grondslag, value: $vastlegging.basis}}
"#
    )
}

/// Article 4 establishes an application for the decision of article 6, a
/// TOEKENNING; article 7 takes an AFWIJZING on an application of its own;
/// article 8 decides without an application, in the procedure `ambtshalve`.
const SPECIAL_LAW: &str = r#"
$id: wet_vergunning
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '4'
    text: Een vergunning wordt aangevraagd.
    machine_readable:
      execution:
        produces:
          - {type: AANVRAAG, requests: 'wet_vergunning#6', outputs: [aangevraagd]}
        output:
          - {name: aangevraagd, type: boolean}
        actions:
          - {output: aangevraagd, value: true}
  - number: '6'
    text: De vergunning wordt verleend.
    machine_readable:
      execution:
        produces: {legal_character: BESCHIKKING, variant: TOEKENNING}
        output:
          - {name: verleend, type: boolean}
        actions:
          - {output: verleend, value: true}
  - number: '7'
    text: Een ontheffing wordt aangevraagd en geweigerd.
    machine_readable:
      execution:
        produces:
          - {type: AANVRAAG}
          - {type: BESCHIKKING, variant: AFWIJZING}
        output:
          - {name: geweigerd, type: boolean}
        actions:
          - {output: geweigerd, value: false}
  - number: '8'
    text: Een heffing wordt ambtshalve opgelegd.
    machine_readable:
      execution:
        produces: {legal_character: BESCHIKKING, procedure_id: ambtshalve}
        output:
          - {name: opgelegd, type: boolean}
        actions:
          - {output: opgelegd, value: true}
"#;

fn service(hooks: &[String]) -> LawExecutionService {
    let mut service = LawExecutionService::new();
    service.load_law(&general_law(&hooks.concat())).unwrap();
    service.load_law(SPECIAL_LAW).unwrap();
    service
}

fn at_stage(
    service: &LawExecutionService,
    article: &str,
    stage: &str,
    call: Call<'_>,
) -> ArticleResult {
    service
        .execute_stage_in(
            "wet_vergunning",
            article,
            stage,
            None,
            BTreeMap::new(),
            call,
            DATE,
        )
        .unwrap_or_else(|e| panic!("{article} at {stage}: {e}"))
}

fn fired(result: &ArticleResult, output: &str) -> bool {
    result.outputs.get(output) == Some(&Value::Bool(true))
}

fn string(result: &ArticleResult, output: &str) -> Value {
    result
        .outputs
        .get(output)
        .cloned()
        .unwrap_or_else(|| panic!("no {output}: {:?}", result.outputs))
}

/// A hook on an act fires at the stage that performs it, whatever that stage
/// is called, and at no other: not at a stage without an act.
#[test]
fn a_hook_on_an_act_fires_at_the_stage_that_performs_it() {
    let service = service(&[
        hook("1", "{act: BESCHIKKING}", "op_besluit"),
        hook("2", "{act: BEKENDMAKING}", "op_bekendmaking"),
    ]);
    let besluit = at_stage(&service, "6", "BESLUIT", Call::default());
    assert!(fired(&besluit, "op_besluit"), "{:?}", besluit.outputs);
    assert!(!besluit.outputs.contains_key("op_bekendmaking"));

    let bekendmaking = at_stage(&service, "6", "BEKENDMAKING", Call::default());
    assert!(fired(&bekendmaking, "op_bekendmaking"));
    assert!(!bekendmaking.outputs.contains_key("op_besluit"));

    let behandeling = at_stage(&service, "6", "BEHANDELING", Call::default());
    assert!(!behandeling.outputs.contains_key("op_besluit"));
    assert!(!behandeling.outputs.contains_key("op_bekendmaking"));
}

/// A decision nobody applied for follows a procedure without an application
/// stage (`procedure_id`), so no hook on an application fires in its run.
/// The default procedure has that stage, and a decision that follows it
/// fires the hook there.
#[test]
fn a_decision_in_a_procedure_without_an_application_fires_no_hook_on_one() {
    let service = service(&[
        hook("1", "{act: AANVRAAG}", "op_aanvraag"),
        hook("2", "{act: BESCHIKKING}", "op_besluit"),
    ]);
    for stage in ["BESLUIT", "BEKENDMAKING"] {
        let result = at_stage(&service, "8", stage, Call::default());
        assert!(
            !result.outputs.contains_key("op_aanvraag"),
            "{stage}: {:?}",
            result.outputs
        );
    }
    assert!(fired(
        &at_stage(&service, "8", "BESLUIT", Call::default()),
        "op_besluit"
    ));
    let no_stage = service.execute_stage_in(
        "wet_vergunning",
        "8",
        "INDIENING",
        None,
        BTreeMap::new(),
        Call::default(),
        DATE,
    );
    let error = no_stage.unwrap_err().to_string();
    assert!(error.contains("INDIENING"), "{error}");

    assert!(fired(
        &at_stage(&service, "6", "INDIENING", Call::default()),
        "op_aanvraag"
    ));
}

/// `basis` narrows a hook to the act in the run of one article.
#[test]
fn basis_narrows_a_hook_to_the_act_of_one_article() {
    let service = service(&[hook(
        "1",
        "{act: BESCHIKKING, basis: 'wet_vergunning#7'}",
        "op_zeven",
    )]);
    assert!(
        !at_stage(&service, "6", "BESLUIT", Call::default())
            .outputs
            .contains_key("op_zeven")
    );
    assert!(fired(
        &at_stage(&service, "7", "BESLUIT", Call::default()),
        "op_zeven"
    ));
}

/// `legal_character` and `variant` narrow a hook to acts that concern a
/// decision of that kind and variant. For a submission that is the decision
/// it requests, also in another article; for a submission in the article of
/// its decision, that decision.
#[test]
fn the_narrowing_of_a_submission_follows_what_it_requests() {
    let service = service(&[
        hook(
            "1",
            "{act: AANVRAAG, legal_character: BESCHIKKING, variant: TOEKENNING}",
            "voor_toekenning",
        ),
        hook("2", "{act: AANVRAAG, variant: AFWIJZING}", "voor_afwijzing"),
    ]);
    let requests_elsewhere = service
        .evaluate_law_output("wet_vergunning", "aangevraagd", BTreeMap::new(), DATE)
        .unwrap();
    assert!(
        fired(&requests_elsewhere, "voor_toekenning"),
        "{:?}",
        requests_elsewhere.outputs
    );
    assert!(!requests_elsewhere.outputs.contains_key("voor_afwijzing"));

    let in_its_own_article = at_stage(&service, "7", "INDIENING", Call::default());
    assert!(
        fired(&in_its_own_article, "voor_afwijzing"),
        "{:?}",
        in_its_own_article.outputs
    );
    assert!(!in_its_own_article.outputs.contains_key("voor_toekenning"));
}

/// The submission a narrowed hook looks at requests a decision that is not
/// loaded: the hook cannot be matched, and that is an error, not a hook that
/// quietly does not fire.
#[test]
fn a_narrowing_to_a_requested_decision_that_is_not_there_is_an_error() {
    let mut service = LawExecutionService::new();
    service
        .load_law(&general_law(&hook(
            "1",
            "{act: AANVRAAG, legal_character: BESCHIKKING}",
            "voor_beschikking",
        )))
        .unwrap();
    service
        .load_law(
            r#"
$id: wet_los
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Een aanvraag bij een andere wet.
    machine_readable:
      execution:
        produces:
          - {type: AANVRAAG, requests: 'wet_elders#2', outputs: [aangevraagd]}
        output:
          - {name: aangevraagd, type: boolean}
        actions:
          - {output: aangevraagd, value: true}
"#,
        )
        .unwrap();
    let error = service
        .evaluate_law_output("wet_los", "aangevraagd", BTreeMap::new(), DATE)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("requests the decision of wet_elders#2"),
        "{error}"
    );
}

/// A hook on an act reads the record it fires on: the article, its kind and
/// its variant. The record of a decision exists without `taken_on`, and a
/// hook on a submission gets the record of the submission.
#[test]
fn a_hook_on_an_act_reads_the_record_it_fires_on() {
    let service = service(&[
        hook("1", "{act: BESCHIKKING}", "op_besluit"),
        hook("2", "{act: AANVRAAG}", "op_aanvraag"),
    ]);
    let besluit = at_stage(&service, "6", "BESLUIT", Call::default());
    assert_eq!(
        string(&besluit, "op_besluit_soort"),
        Value::String("BESCHIKKING".into())
    );
    assert_eq!(
        string(&besluit, "op_besluit_variant"),
        Value::String("TOEKENNING".into())
    );
    assert_eq!(
        string(&besluit, "op_besluit_grondslag"),
        Value::String("wet_vergunning#6".into())
    );

    let aanvraag = at_stage(&service, "7", "INDIENING", Call::default());
    assert_eq!(
        string(&aanvraag, "op_aanvraag_soort"),
        Value::String("AANVRAAG".into())
    );
    assert_eq!(string(&aanvraag, "op_aanvraag_variant"), Value::Null);
    assert_eq!(
        string(&aanvraag, "op_aanvraag_grondslag"),
        Value::String("wet_vergunning#7".into())
    );
    // At the stage of the application in a run of an article that only
    // decides, the act is still an application, not the decision.
    let alleen_besluit = at_stage(&service, "6", "INDIENING", Call::default());
    assert_eq!(
        string(&alleen_besluit, "op_aanvraag_soort"),
        Value::String("AANVRAAG".into())
    );
    assert_eq!(string(&alleen_besluit, "op_aanvraag_variant"), Value::Null);
}

/// The record of a decision names the submission it is taken on, when the
/// caller says which.
#[test]
fn a_record_names_the_submission_a_decision_is_taken_on() {
    let reads_taken_on = |number: &str, act: &str, output: &str| {
        format!(
            r#"  - number: '{number}'
    text: Een eis bij een handeling.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {{act: {act}}}
      execution:
        parameters:
          - {{name: vastlegging, type: decision, required: false, nullable: true}}
        output:
          - {{name: {output}, type: string, nullable: true}}
        actions:
          - {{output: {output}, value: $vastlegging.taken_on}}
"#
        )
    };
    let service = service(&[reads_taken_on("1", "BESCHIKKING", "genomen_op")]);
    let call = Call {
        taken_on: Some("wet_vergunning#4".into()),
        ..Call::default()
    };
    let besluit = at_stage(&service, "6", "BESLUIT", call);
    assert_eq!(
        string(&besluit, "genomen_op"),
        Value::String("wet_vergunning#4".into())
    );
}

/// From schema v0.10.0 a hook names its act; one that does not, or names a
/// stage beside it, is refused when its regelwerk loads.
#[test]
fn a_hook_of_schema_v0_10_0_names_its_act() {
    for (applies_to, message) in [
        (
            "{legal_character: BESCHIKKING}",
            "hook names no act; give applies_to.act",
        ),
        (
            "{act: BESCHIKKING, stage: BESLUIT}",
            "takes no applies_to.stage",
        ),
    ] {
        let mut service = LawExecutionService::new();
        let error = service
            .load_law(&general_law(&hook("1", applies_to, "x")))
            .unwrap_err()
            .to_string();
        assert!(error.contains(message), "{applies_to}: {error}");
    }
}

/// A procedure whose stages name no act, written before schema v0.10.0: its
/// stage BESLUIT performs the decision and BEKENDMAKING the announcement. A
/// hook on an act fires there, and an old hook beside it keeps firing where
/// it did.
const OLD_PROCEDURE: &str = r#"
$id: wet_oud
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
procedure:
  - id: besluit
    default: true
    applies_to: {legal_character: BESCHIKKING}
    stages:
      - {name: AANVRAAG}
      - {name: BESLUIT}
      - {name: BEKENDMAKING}
articles:
  - number: '1'
    text: Een oude eis bij het besluit.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {legal_character: BESCHIKKING}
      execution:
        output:
          - {name: oud_op_besluit, type: boolean}
        actions:
          - {output: oud_op_besluit, value: true}
  - number: '2'
    text: Een oude eis bij de aanvraag.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {submission: AANVRAAG}
      execution:
        output:
          - {name: oud_op_aanvraag, type: boolean}
        actions:
          - {output: oud_op_aanvraag, value: true}
"#;

#[test]
fn hooks_on_acts_and_old_hooks_fire_together_in_an_old_procedure() {
    let mut service = LawExecutionService::new();
    service.load_law(OLD_PROCEDURE).unwrap();
    service
        .load_law(&format!(
            "$id: wet_nieuw\nregulatory_layer: WET\npublication_date: '2026-01-01'\nvalid_from: '2026-01-01'\narticles:\n{}{}",
            hook("1", "{act: BESCHIKKING}", "nieuw_op_besluit"),
            hook("2", "{act: BEKENDMAKING}", "nieuw_op_bekendmaking"),
        ))
        .unwrap();
    service.load_law(SPECIAL_LAW).unwrap();

    let besluit = at_stage(&service, "7", "BESLUIT", Call::default());
    assert!(fired(&besluit, "oud_op_besluit"), "{:?}", besluit.outputs);
    assert!(fired(&besluit, "nieuw_op_besluit"));
    assert!(!besluit.outputs.contains_key("nieuw_op_bekendmaking"));
    assert!(!besluit.outputs.contains_key("oud_op_aanvraag"));

    let bekendmaking = at_stage(&service, "7", "BEKENDMAKING", Call::default());
    assert!(fired(&bekendmaking, "nieuw_op_bekendmaking"));
    assert!(!bekendmaking.outputs.contains_key("oud_op_besluit"));

    let aanvraag = at_stage(&service, "7", "AANVRAAG", Call::default());
    assert!(fired(&aanvraag, "oud_op_aanvraag"));
    assert!(!aanvraag.outputs.contains_key("nieuw_op_besluit"));
}

/// An old hook fires in a procedure whose stages name their act, at the
/// stage that performs the act its own stage came to: a hook on a
/// BESCHIKKING without a stage at the stage that performs the BESCHIKKING.
#[test]
fn an_old_hook_fires_at_the_stage_that_performs_its_act() {
    let mut service = LawExecutionService::new();
    service
        .load_law(&general_law("").replace(V0_10_0, ""))
        .unwrap();
    service
        .load_law(
            r#"
$id: wet_oude_eis
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Een oude eis bij de aanvraag.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {submission: AANVRAAG}
      execution:
        output:
          - {name: oud_op_aanvraag, type: boolean}
        actions:
          - {output: oud_op_aanvraag, value: true}
  - number: '2'
    text: Een oude eis bij de bekendmaking.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {legal_character: BESCHIKKING, stage: BEKENDMAKING}
      execution:
        output:
          - {name: oud_op_bekendmaking, type: boolean}
        actions:
          - {output: oud_op_bekendmaking, value: true}
"#,
        )
        .unwrap();
    service.load_law(SPECIAL_LAW).unwrap();
    assert!(fired(
        &at_stage(&service, "7", "INDIENING", Call::default()),
        "oud_op_aanvraag"
    ));
    assert!(fired(
        &at_stage(&service, "7", "BEKENDMAKING", Call::default()),
        "oud_op_bekendmaking"
    ));
    assert!(
        !at_stage(&service, "7", "BESLUIT", Call::default())
            .outputs
            .contains_key("oud_op_bekendmaking")
    );
}

/// An article that calls a decision with `source.article` runs it outside
/// the procedure, so no hook on the decision fires (RFC-062), also where a
/// stage of the procedure is called BESLUIT.
#[test]
fn a_decision_called_from_another_article_fires_no_hook() {
    // The hook asks a parameter nobody passes: were it to fire, the call
    // would fail.
    let mut service = service(&[r#"  - number: '1'
    text: Een eis bij een besluit.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {act: BESCHIKKING}
      execution:
        parameters:
          - {name: niet_gegeven, type: number, required: true}
        output:
          - {name: eis, type: number}
        actions:
          - {output: eis, value: $niet_gegeven}
"#
    .to_string()]);
    service
        .load_law(
            r#"
$id: wet_aanroeper
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Wie een vergunning heeft, mag.
    machine_readable:
      execution:
        input:
          - name: vergunning
            type: decision
            source: {article: 'wet_vergunning#6'}
        output:
          - {name: besluit, type: object}
        actions:
          - {output: besluit, value: $vergunning}
"#,
        )
        .unwrap();
    let result = service
        .evaluate_law_output("wet_aanroeper", "besluit", BTreeMap::new(), DATE)
        .unwrap();
    assert!(
        result.outputs.contains_key("besluit"),
        "{:?}",
        result.outputs
    );
    // The same hook fires when the decision is taken in the procedure.
    let error = service
        .execute_stage_in(
            "wet_vergunning",
            "6",
            "BESLUIT",
            None,
            BTreeMap::new(),
            Call::default(),
            DATE,
        )
        .unwrap_err()
        .to_string();
    assert!(error.contains("niet_gegeven"), "{error}");
}

/// A rulework on schema v0.10.0 whose article 6 grants a permit, and whose
/// article 9 asks article 6 for it across the rulework boundary.
fn new_special_law() -> String {
    format!(
        r#"{V0_10_0}
$id: wet_vergunning_nieuw
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '6'
    text: De vergunning wordt verleend.
    machine_readable:
      execution:
        produces:
          - {{type: BESCHIKKING, variant: TOEKENNING}}
        output:
          - {{name: verleend, type: boolean}}
        actions:
          - {{output: verleend, value: true}}
  - number: '9'
    text: Wie een vergunning heeft, mag parkeren.
    machine_readable:
      execution:
        input:
          - name: vergunning
            type: boolean
            source: {{regulation: wet_vergunning_nieuw, output: verleend}}
        output:
          - {{name: mag_parkeren, type: boolean}}
        actions:
          - {{output: mag_parkeren, value: $vergunning}}
"#
    )
}

/// A run that performs no act fires no hook (RFC-062): a bare evaluation of
/// a decision of a rulework on schema v0.10.0, a call for one of its
/// outputs, and a cross-law call into it. Only a stage of its procedure
/// performs the decision.
#[test]
fn a_run_outside_the_procedure_fires_no_hook() {
    let mut service = LawExecutionService::new();
    service
        .load_law(&general_law(&hook("1", "{act: BESCHIKKING}", "op_besluit")))
        .unwrap();
    service.load_law(&new_special_law()).unwrap();

    let bare = service
        .evaluate_law("wet_vergunning_nieuw", &["verleend"], BTreeMap::new(), DATE)
        .unwrap();
    assert!(fired(&bare, "verleend"));
    assert!(
        !bare.outputs.contains_key("op_besluit"),
        "{:?}",
        bare.outputs
    );

    let output = service
        .evaluate_law_output("wet_vergunning_nieuw", "verleend", BTreeMap::new(), DATE)
        .unwrap();
    assert!(
        !output.outputs.contains_key("op_besluit"),
        "{:?}",
        output.outputs
    );

    let across = service
        .evaluate_law_output(
            "wet_vergunning_nieuw",
            "mag_parkeren",
            BTreeMap::new(),
            DATE,
        )
        .unwrap();
    assert!(fired(&across, "mag_parkeren"), "{:?}", across.outputs);
    assert!(
        !across.outputs.contains_key("op_besluit"),
        "{:?}",
        across.outputs
    );

    let staged = service
        .execute_stage_in(
            "wet_vergunning_nieuw",
            "6",
            "BESLUIT",
            None,
            BTreeMap::new(),
            Call::default(),
            DATE,
        )
        .unwrap();
    assert!(fired(&staged, "op_besluit"), "{:?}", staged.outputs);
}

/// A rulework on schema v0.10.0 whose article 6 grants or refuses, as its
/// parameter `aanvaardbaar` says: the variant of the decision follows from
/// the output `verleend` (`variant: {output, cases}`), and that of article
/// 7 from the string output `soort` (`variant: $soort`).
fn variant_law() -> String {
    format!(
        r#"{V0_10_0}
$id: wet_variant
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '6'
    text: De vergunning wordt verleend of geweigerd.
    machine_readable:
      execution:
        produces:
          - type: BESCHIKKING
            variant:
              output: verleend
              cases: {{'true': TOEKENNING, 'false': AFWIJZING}}
        parameters:
          - {{name: aanvaardbaar, type: boolean}}
        output:
          - {{name: verleend, type: boolean}}
        actions:
          - {{output: verleend, value: $aanvaardbaar}}
  - number: '7'
    text: De ontheffing wordt verleend.
    machine_readable:
      execution:
        produces:
          - {{type: BESCHIKKING, variant: $soort}}
        output:
          - {{name: soort, type: string}}
        actions:
          - {{output: soort, value: ONTHEFFING}}
"#
    )
}

/// The variant of a decision may follow from an output (RFC-062): a hook
/// narrowed to TOEKENNING fires on a grant and not on a refusal, and the
/// record the hook reads has the variant the output gave.
#[test]
fn the_variant_of_a_decision_may_follow_from_an_output() {
    let mut service = LawExecutionService::new();
    service
        .load_law(&general_law(&hook(
            "1",
            "{act: BESCHIKKING, variant: TOEKENNING}",
            "op_toekenning",
        )))
        .unwrap();
    service.load_law(&variant_law()).unwrap();
    let run = |article: &str, aanvaardbaar: bool| {
        service
            .execute_stage_in(
                "wet_variant",
                article,
                "BESLUIT",
                None,
                BTreeMap::from([("aanvaardbaar".to_string(), Value::Bool(aanvaardbaar))]),
                Call::default(),
                DATE,
            )
            .unwrap()
    };
    let granted = run("6", true);
    assert!(fired(&granted, "op_toekenning"), "{:?}", granted.outputs);
    assert_eq!(
        string(&granted, "op_toekenning_variant"),
        Value::String("TOEKENNING".into())
    );
    let refused = run("6", false);
    assert!(
        !refused.outputs.contains_key("op_toekenning"),
        "{:?}",
        refused.outputs
    );
    let other = run("7", true);
    assert!(
        !other.outputs.contains_key("op_toekenning"),
        "{:?}",
        other.outputs
    );
}
