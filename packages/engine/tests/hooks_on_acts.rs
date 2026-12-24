//! Hooks fire on acts (RFC-062).
//!
//! The transitions between kinds of act order a procedure; each node
//! performs an act of its kind. A hook names the kind of act it fires on
//! (`applies_to.kind`), narrowed by `basis` to the act of one article and by
//! `legal_character` and `variant` to the record the act concerns, which for
//! an application is the decision the transitions lead it to. A hook that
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

/// The kinds of act and the transitions between them, as the general law
/// declares them: an application leads to a decision, and a decision to
/// its announcement. A decision nobody applied for starts at the decision.
fn general_law(hooks: &str) -> String {
    format!(
        r#"{V0_10_0}
$id: wet_procedure
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: soorten
    text: De soorten handeling en de overgangen ertussen.
    machine_readable:
      act_kinds:
        - kind: AANVRAAG
        - kind: BESLUIT
        - kind: BEKENDMAKING
      procedure_transitions:
        - {{from: {{kind: AANVRAAG}}, to: {{kind: BESLUIT}}}}
        - {{from: {{kind: BESLUIT}}, to: {{kind: BEKENDMAKING}}}}
{hooks}"#
    )
}

/// A hook article `number` on `applies_to` that gives `output` true, and
/// reads the act it fires on (`$act`) into `<output>_soort`,
/// `<output>_variant` and `<output>_grondslag`.
fn hook(number: &str, applies_to: &str, output: &str) -> String {
    format!(
        r#"  - number: '{number}'
    text: Een eis bij een handeling.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {applies_to}
      execution:
        output:
          - {{name: {output}, type: boolean}}
          - {{name: {output}_soort, type: string, nullable: true}}
          - {{name: {output}_variant, type: string, nullable: true}}
          - {{name: {output}_grondslag, type: string, nullable: true}}
        actions:
          - {{output: {output}, value: true}}
          - {{output: {output}_soort, value: $act.kind}}
          - {{output: {output}_variant, value: $act.variant}}
          - {{output: {output}_grondslag, value: $act.article}}
"#
    )
}

/// Article 4 establishes an application for the decision of article 6, a
/// TOEKENNING; article 7 takes an AFWIJZING on an application of its own;
/// article 8 decides without an application, so its procedure starts at the
/// decision.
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
        produces: {legal_character: BESCHIKKING}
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

/// A hook on an act fires at the node that performs it, and at no other.
#[test]
fn a_hook_on_an_act_fires_at_the_stage_that_performs_it() {
    let service = service(&[
        hook("1", "{kind: BESLUIT}", "op_besluit"),
        hook("2", "{kind: BEKENDMAKING}", "op_bekendmaking"),
    ]);
    let besluit = at_stage(&service, "6", "BESLUIT", Call::default());
    assert!(fired(&besluit, "op_besluit"), "{:?}", besluit.outputs);
    assert!(!besluit.outputs.contains_key("op_bekendmaking"));

    let bekendmaking = at_stage(&service, "6", "BEKENDMAKING", Call::default());
    assert!(fired(&bekendmaking, "op_bekendmaking"));
    assert!(!bekendmaking.outputs.contains_key("op_besluit"));
}

/// A decision nobody applied for starts its own procedure at the decision,
/// so no hook on an application fires in its run. A decision an application
/// leads to has that node, and fires the hook there.
#[test]
fn a_decision_in_a_procedure_without_an_application_fires_no_hook_on_one() {
    let service = service(&[
        hook("1", "{kind: AANVRAAG}", "op_aanvraag"),
        hook("2", "{kind: BESLUIT}", "op_besluit"),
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
        "AANVRAAG",
        None,
        BTreeMap::new(),
        Call::default(),
        DATE,
    );
    let error = no_stage.unwrap_err().to_string();
    assert!(error.contains("AANVRAAG"), "{error}");

    assert!(fired(
        &at_stage(&service, "6", "AANVRAAG", Call::default()),
        "op_aanvraag"
    ));
}

/// `article` narrows a hook to the act performed under one article.
#[test]
fn article_narrows_a_hook_to_the_act_of_one_article() {
    let service = service(&[hook(
        "1",
        "{kind: BESLUIT, article: 'wet_vergunning#7'}",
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

/// `leads_to` narrows a hook on a submission to the decision it leads to,
/// by legal character and variant: the decision it requests, also in another
/// article, or for a submission in the article of its decision, that
/// decision.
#[test]
fn the_narrowing_of_a_submission_follows_what_it_requests() {
    let service = service(&[
        DECISION_VARIANTS.to_string(),
        hook(
            "1",
            "{kind: AANVRAAG, leads_to: {kind: BESLUIT, legal_character: BESCHIKKING, variant: TOEKENNING}}",
            "voor_toekenning",
        ),
        hook(
            "2",
            "{kind: AANVRAAG, leads_to: {kind: BESLUIT, variant: AFWIJZING}}",
            "voor_afwijzing",
        ),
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

    let in_its_own_article = at_stage(&service, "7", "AANVRAAG", Call::default());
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
            "{kind: AANVRAAG, leads_to: {kind: BESLUIT, legal_character: BESCHIKKING}}",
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
        hook("1", "{kind: BESLUIT}", "op_besluit"),
        hook("2", "{kind: AANVRAAG}", "op_aanvraag"),
    ]);
    let besluit = at_stage(&service, "6", "BESLUIT", Call::default());
    assert_eq!(
        string(&besluit, "op_besluit_soort"),
        Value::String("BESLUIT".into())
    );
    assert_eq!(
        string(&besluit, "op_besluit_variant"),
        Value::String("TOEKENNING".into())
    );
    assert_eq!(
        string(&besluit, "op_besluit_grondslag"),
        Value::String("wet_vergunning#6".into())
    );

    let aanvraag = at_stage(&service, "7", "AANVRAAG", Call::default());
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
    let alleen_besluit = at_stage(&service, "6", "AANVRAAG", Call::default());
    assert_eq!(
        string(&alleen_besluit, "op_aanvraag_soort"),
        Value::String("AANVRAAG".into())
    );
    assert_eq!(string(&alleen_besluit, "op_aanvraag_variant"), Value::Null);
}

/// A decision refers to the submission it is taken on (`$act.refers_to`),
/// when the caller says which.
#[test]
fn a_record_names_the_submission_a_decision_is_taken_on() {
    let reads_taken_on = |number: &str, act: &str, output: &str| {
        format!(
            r#"  - number: '{number}'
    text: Een eis bij een handeling.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {{kind: {act}}}
      execution:
        output:
          - {{name: {output}, type: string, nullable: true}}
        actions:
          - {{output: {output}, value: $act.refers_to.article}}
"#
        )
    };
    let service = service(&[reads_taken_on("1", "BESLUIT", "genomen_op")]);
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

/// A submission refers to the record the caller names (`$act.refers_to`):
/// a hook on it reads what that record and its announcement hold by name,
/// beside its `article`. It gives no `basis`: a rulework names the article
/// as `article`, as an act does. A value the record does not hold is
/// unknown, and so is every value when the submission refers to nothing.
#[test]
fn a_submission_reads_what_the_record_it_refers_to_holds() {
    let reads = r#"  - number: '1'
    text: Een eis bij een handeling.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {kind: AANVRAAG}
      execution:
        output:
          - {name: termijn, type: date, nullable: true}
          - {name: bestreden, type: string, nullable: true}
          - {name: onbekend, type: string, nullable: true}
          - {name: basis, type: string, nullable: true}
        actions:
          - {output: termijn, value: $act.refers_to.termijn_einde}
          - {output: bestreden, value: $act.refers_to.article}
          - {output: onbekend, value: $act.refers_to.niet_gegeven}
          - {output: basis, value: $act.refers_to.basis}
"#;
    let service = service(&[reads.to_string()]);
    let outputs = BTreeMap::from([("opgelegd".to_string(), Value::Bool(true))]);
    let mut held = outputs.clone();
    held.insert(
        "termijn_einde".to_string(),
        Value::String("2026-07-13".into()),
    );
    let call = Call {
        refers_to: Some(regelrecht_engine::Concerning {
            basis: "wet_vergunning#8",
            outputs: &outputs,
            held: &held,
            variant: None,
        }),
        ..Call::default()
    };
    let aanvraag = at_stage(&service, "4", "AANVRAAG", call);
    assert!(
        matches!(string(&aanvraag, "termijn"), Value::Date(d) if d.to_string() == "2026-07-13"),
        "{:?}",
        aanvraag.outputs
    );
    assert_eq!(
        string(&aanvraag, "bestreden"),
        Value::String("wet_vergunning#8".into())
    );
    assert!(
        matches!(string(&aanvraag, "onbekend"), Value::Unknown(_)),
        "{:?}",
        aanvraag.outputs
    );
    assert!(
        matches!(string(&aanvraag, "basis"), Value::Unknown(_)),
        "{:?}",
        aanvraag.outputs
    );

    let zonder = at_stage(&service, "4", "AANVRAAG", Call::default());
    assert!(
        matches!(string(&zonder, "termijn"), Value::Unknown(_)),
        "{:?}",
        zonder.outputs
    );
}

/// A hook reads the act it fires on only as `$act`: a field the act does
/// not carry is unknown, and a parameter of type `decision` is no longer
/// filled with the decision the act concerns (RFC-062).
#[test]
fn a_hook_reads_its_act_as_act_and_nothing_else_fills_it() {
    let reads = r#"  - number: '1'
    text: Een eis bij een handeling.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {kind: BESLUIT}
      execution:
        parameters:
          - {name: vastlegging, type: decision, required: false, nullable: true}
        output:
          - {name: ontbrekend_veld, type: string, nullable: true}
          - {name: vastlegging_gekregen, type: boolean}
        actions:
          - {output: ontbrekend_veld, value: $act.niet_vastgelegd}
          - output: vastlegging_gekregen
            value: {operation: NOT, value: {operation: EQUALS, subject: $vastlegging, value: null}}
"#;
    let service = service(&[reads.to_string()]);
    let besluit = at_stage(&service, "6", "BESLUIT", Call::default());
    assert!(
        matches!(string(&besluit, "ontbrekend_veld"), Value::Unknown(_)),
        "{:?}",
        besluit.outputs
    );
    assert!(
        !matches!(string(&besluit, "vastlegging_gekregen"), Value::Bool(true)),
        "{:?}",
        besluit.outputs
    );
}

/// From schema v0.10.0 a hook names its act; one that does not, or names a
/// stage beside it, is refused when its regelwerk loads.
#[test]
fn a_hook_of_schema_v0_10_0_names_its_act() {
    for (applies_to, message) in [
        (
            "{legal_character: BESCHIKKING}",
            "hook names no act; give applies_to.kind",
        ),
        (
            "{kind: BESLUIT, stage: BESLUIT}",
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
            hook("1", "{kind: BESLUIT}", "nieuw_op_besluit"),
            hook("2", "{kind: BEKENDMAKING}", "nieuw_op_bekendmaking"),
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

/// An old hook fires in a procedure the transitions order, at the node that
/// performs the act its own stage came to: a hook on an application at the
/// application, one at the stage BEKENDMAKING at the announcement.
#[test]
fn an_old_hook_fires_at_the_stage_that_performs_its_act() {
    let mut service = LawExecutionService::new();
    service.load_law(&general_law("")).unwrap();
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
        &at_stage(&service, "7", "AANVRAAG", Call::default()),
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
          applies_to: {kind: BESLUIT}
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
      act_kinds:
        - extends: wet_procedure#BESLUIT
          variants: [TOEKENNING]
      execution:
        acts:
          - {{kind: wet_procedure#BESLUIT, variant: TOEKENNING, outputs: [verleend]}}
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
        .load_law(&general_law(&hook("1", "{kind: BESLUIT}", "op_besluit")))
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

/// The variants of a decision the general law declares: a grant and a
/// refusal.
const DECISION_VARIANTS: &str = r#"  - number: varianten
    text: Een besluit is een toekenning of een afwijzing.
    machine_readable:
      act_kinds:
        - extends: BESLUIT
          variants: [TOEKENNING, AFWIJZING]
"#;

/// A rulework on schema v0.10.0 whose article 6 grants or refuses, as its
/// parameter `aanvaardbaar` says: the variant of the decision follows from
/// the string output `soort_besluit` (`variant: $soort_besluit`), which an
/// `IF` derives from `verleend`, and that of article 7 from the string
/// output `soort`. The grant and the refusal are the variants of the
/// general law ([`DECISION_VARIANTS`]), named in full; the exemption is a
/// variant of its own.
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
        acts:
          - {{kind: wet_procedure#BESLUIT, variant: $soort_besluit, outputs: [verleend, soort_besluit]}}
        parameters:
          - {{name: aanvaardbaar, type: boolean}}
        output:
          - {{name: verleend, type: boolean}}
          - {{name: soort_besluit, type: string}}
        actions:
          - {{output: verleend, value: $aanvaardbaar}}
          - output: soort_besluit
            value:
              operation: IF
              cases:
                - {{when: $verleend, then: wet_procedure#TOEKENNING}}
              default: wet_procedure#AFWIJZING
  - number: '7'
    text: De ontheffing wordt verleend.
    machine_readable:
      act_kinds:
        - extends: wet_procedure#BESLUIT
          variants: [ONTHEFFING]
      execution:
        acts:
          - {{kind: wet_procedure#BESLUIT, variant: $soort, outputs: [soort]}}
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
        .load_law(&general_law(&format!(
            "{DECISION_VARIANTS}{}",
            hook("1", "{kind: BESLUIT, variant: TOEKENNING}", "op_toekenning")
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
        Value::String("wet_procedure#TOEKENNING".into())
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

/// `$act.variant` and `$act.refers_to.variant` give the variant by its full
/// name, `<law>#<VARIANT>` (RFC-062): a hook that reads the value knows
/// which rulework declares the variant, also one a rulework adds to a kind
/// of another with `extends`.
#[test]
fn the_variant_an_act_reads_is_its_full_name() {
    let refers_to = r#"  - number: '3'
    text: Een eis bij een bekendmaking.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {kind: BEKENDMAKING}
      execution:
        output:
          - {name: bekendgemaakte_variant, type: string, nullable: true}
        actions:
          - {output: bekendgemaakte_variant, value: $act.refers_to.variant}
"#;
    let mut service = LawExecutionService::new();
    service
        .load_law(&general_law(&format!(
            "{DECISION_VARIANTS}{}{refers_to}",
            hook("1", "{kind: BESLUIT}", "op_besluit")
        )))
        .unwrap();
    service.load_law(&variant_law()).unwrap();
    let run = |article: &str, stage: &str| {
        service
            .execute_stage_in(
                "wet_variant",
                article,
                stage,
                None,
                BTreeMap::from([("aanvaardbaar".to_string(), Value::Bool(true))]),
                Call::default(),
                DATE,
            )
            .unwrap()
    };
    assert_eq!(
        string(&run("6", "BESLUIT"), "op_besluit_variant"),
        Value::String("wet_procedure#TOEKENNING".into())
    );
    assert_eq!(
        string(&run("7", "BESLUIT"), "op_besluit_variant"),
        Value::String("wet_variant#ONTHEFFING".into())
    );
    assert_eq!(
        string(&run("6", "BEKENDMAKING"), "bekendgemaakte_variant"),
        Value::String("wet_procedure#TOEKENNING".into())
    );
}

/// A `pre_actions` hook fires before the actions of the decision ran, so
/// before an output gave its variant: one narrowed by `variant` on such a
/// decision cannot tell whether it applies, and the run says so instead of
/// guessing (RFC-062).
#[test]
fn a_pre_actions_hook_cannot_narrow_on_a_variant_not_known_yet() {
    let mut service = LawExecutionService::new();
    let pre = hook(
        "1",
        "{kind: BESLUIT, variant: TOEKENNING}",
        "voor_toekenning",
    )
    .replace("hook_point: post_actions", "hook_point: pre_actions");
    service
        .load_law(&general_law(&format!("{DECISION_VARIANTS}{pre}")))
        .unwrap();
    service.load_law(&variant_law()).unwrap();
    let run = service.execute_stage_in(
        "wet_variant",
        "6",
        "BESLUIT",
        None,
        BTreeMap::from([("aanvaardbaar".to_string(), Value::Bool(true))]),
        Call::default(),
        DATE,
    );
    let error = run.unwrap_err().to_string();
    assert!(error.contains("pre_actions"), "{error}");
}

/// A rulework on schema v0.10.0 that declares a kind BEKENDMAKING of its
/// own, apart from the one of the general law, with a hook on it in
/// article 2, and whose article 6 takes a decision.
fn law_with_a_kind_of_the_same_name() -> String {
    format!(
        r#"{V0_10_0}
$id: wet_eigen_bekendmaking
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Een bekendmaking in de zin van deze wet is een vermelding in het register.
    machine_readable:
      act_kinds:
        - kind: BEKENDMAKING
          fields:
            - {{name: vermeld_op, type: date, act_date: true}}
{hook}  - number: '6'
    text: De vergunning wordt verleend.
    machine_readable:
      execution:
        acts:
          - {{kind: wet_procedure#BESLUIT, outputs: [verleend]}}
        output:
          - {{name: verleend, type: boolean}}
        actions:
          - {{output: verleend, value: true}}
"#,
        hook = hook("2", "{kind: BEKENDMAKING}", "op_eigen_bekendmaking"),
    )
}

/// The announcement after a decision is the node a transition of the
/// general law leads to, so it is the general law's BEKENDMAKING, also in
/// a rulework that declares a kind of that short name for something else.
/// The hook on the general law's kind fires there; the rulework's own hook
/// on its own BEKENDMAKING does not.
#[test]
fn a_node_has_the_kind_of_the_regelwerk_whose_transition_leads_to_it() {
    let mut service = LawExecutionService::new();
    let general = general_law(&hook("1", "{kind: BEKENDMAKING}", "op_bekendmaking")).replace(
        "        - kind: BEKENDMAKING\n",
        "        - kind: BEKENDMAKING\n          fields:\n            - {name: bekendmaking_datum, type: date, act_date: true}\n",
    );
    service.load_law(&general).unwrap();
    service
        .load_law(&law_with_a_kind_of_the_same_name())
        .unwrap();
    let result = service
        .execute_stage_in(
            "wet_eigen_bekendmaking",
            "6",
            "BEKENDMAKING",
            None,
            BTreeMap::from([(
                "bekendmaking_datum".to_string(),
                Value::Date(DATE.parse().unwrap()),
            )]),
            Call::default(),
            DATE,
        )
        .unwrap();
    assert!(fired(&result, "op_bekendmaking"), "{:?}", result.outputs);
    assert!(
        !result.outputs.contains_key("op_eigen_bekendmaking"),
        "{:?}",
        result.outputs
    );

    // The stage paths read the node's kind as the general law means it,
    // and what the engine gives out keeps the kind as the transition
    // writes it.
    let stage = service
        .procedure_stage("wet_eigen_bekendmaking", "6", "BEKENDMAKING", DATE)
        .unwrap();
    assert_eq!(stage.act_date, ["bekendmaking_datum"]);
    assert_eq!(
        service
            .stage_performing(
                "wet_eigen_bekendmaking",
                "6",
                "wet_procedure#BEKENDMAKING",
                DATE
            )
            .unwrap(),
        "BEKENDMAKING"
    );
    let article = service
        .resolver()
        .get_law_for_date("wet_eigen_bekendmaking", Some(DATE.parse().unwrap()))
        .and_then(|law| law.find_article_by_number("6"))
        .unwrap();
    let procedure = service
        .procedure_of(
            "wet_eigen_bekendmaking",
            article,
            Some(DATE.parse().unwrap()),
        )
        .unwrap()
        .unwrap();
    assert!(
        procedure.stages.iter().all(|stage| !stage
            .kind
            .as_deref()
            .unwrap_or_default()
            .contains('#')),
        "{:?}",
        procedure.stages
    );
}

/// A rulework on schema v0.10.0 `id` whose article 6 grants: with the
/// variant TOEKENNING it declares itself when `declared_by` is `id`, and
/// else with that of `declared_by`, named in full.
fn granting_law(id: &str, declared_by: &str) -> String {
    let (variants, variant) = if declared_by == id {
        (
            "      act_kinds:\n        - extends: wet_procedure#BESLUIT\n          variants: [TOEKENNING]\n",
            "TOEKENNING".to_string(),
        )
    } else {
        ("", format!("{declared_by}#TOEKENNING"))
    };
    format!(
        r#"{V0_10_0}
$id: {id}
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '6'
    text: De vergunning wordt verleend.
    machine_readable:
{variants}      execution:
        acts:
          - {{kind: wet_procedure#BESLUIT, variant: {variant}, outputs: [verleend]}}
        output:
          - {{name: verleend, type: boolean}}
        actions:
          - {{output: verleend, value: true}}
"#
    )
}

/// A variant no statute defines may be declared by several ruleworks, each
/// for its own grants (RFC-062). The ground of a grant is the declaration in
/// its own rulework; a rulework that declares none names the variant of
/// another in full, and is grounded on that declaration alone.
#[test]
fn a_variant_its_own_rulework_declares_is_grounded_there() {
    let mut service = LawExecutionService::new();
    service.load_law(&general_law("")).unwrap();
    for (id, declared_by) in [
        ("wet_een", "wet_een"),
        ("wet_twee", "wet_twee"),
        ("wet_drie", "wet_een"),
    ] {
        service.load_law(&granting_law(id, declared_by)).unwrap();
    }
    let declared_in = |id: &str| {
        let mut articles = service
            .procedure_stage(id, "6", "BESLUIT", DATE)
            .unwrap()
            .grounds
            .variant_declared_in;
        articles.sort();
        articles
    };
    assert_eq!(declared_in("wet_een"), ["wet_een#6"]);
    assert_eq!(declared_in("wet_twee"), ["wet_twee#6"]);
    assert_eq!(declared_in("wet_drie"), ["wet_een#6"]);
}

/// The articles that ground an act are those that declare it: its kind,
/// its variant and the transition that leads to it (RFC-062). The stage
/// names them, and so does a node per article in its trace, anchored there.
#[test]
fn a_stage_names_the_articles_that_declare_its_act() {
    let variants = r#"  - number: varianten
    text: De varianten van een besluit.
    machine_readable:
      act_kinds:
        - extends: BESLUIT
          variants: [AFWIJZING]
"#;
    // A second article that leads to the decision twice: it is named once.
    let again = r#"  - number: herhaling
    text: Na een aanvraag volgt een besluit.
    machine_readable:
      procedure_transitions:
        - {from: {kind: AANVRAAG}, to: {kind: BESLUIT}}
        - {from: [{kind: AANVRAAG}], to: {kind: BESLUIT}}
"#;
    let service = service(&[variants.to_string(), again.to_string()]);
    let stage = service
        .procedure_stage("wet_vergunning", "7", "BESLUIT", DATE)
        .unwrap();
    assert_eq!(
        stage.grounds.kind_declared_in.as_deref(),
        Some("wet_procedure#soorten")
    );
    assert_eq!(stage.grounds.variant.as_deref(), Some("AFWIJZING"));
    assert_eq!(
        stage.grounds.variant_declared_in,
        ["wet_procedure#varianten"]
    );
    assert_eq!(
        stage.grounds.led_by,
        ["wet_procedure#soorten", "wet_procedure#herhaling"]
    );

    // The start of a procedure is led to by no transition.
    let start = service
        .procedure_stage("wet_vergunning", "7", "AANVRAAG", DATE)
        .unwrap();
    assert!(start.grounds.led_by.is_empty(), "{:?}", start.grounds);
    assert_eq!(
        start.grounds.kind_declared_in.as_deref(),
        Some("wet_procedure#soorten")
    );

    let traced = service
        .execute_stage_with_trace_in(
            "wet_vergunning",
            "7",
            "BESLUIT",
            None,
            BTreeMap::new(),
            Call::default(),
            DATE,
        )
        .unwrap();
    let trace = traced.trace.unwrap();
    let grounded = |name: &str| {
        trace
            .children
            .iter()
            .find(|c| c.name == name)
            .and_then(|c| c.anchor.as_ref())
            .and_then(|a| a.article.clone())
            .unwrap_or_else(|| panic!("no node {name} anchored at an article: {trace:#?}"))
    };
    assert_eq!(grounded("act kind BESLUIT"), "soorten");
    assert_eq!(grounded("act variant AFWIJZING"), "varianten");
    assert_eq!(grounded("transition to BESLUIT"), "soorten");
}

/// `$act.refers_to.<name>` reads the one record an act refers to. A path
/// down `refers_to` again (`$act.refers_to.refers_to.<name>`) is refused
/// when the law loads, also where the path ends at the second `refers_to`.
#[test]
fn a_read_down_refers_to_twice_is_refused() {
    for path in [
        "$act.refers_to.refers_to.aanvrager",
        "$act.refers_to.refers_to",
    ] {
        let reads = format!(
            r#"  - number: '1'
    text: Een eis bij een handeling.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {{kind: AANVRAAG}}
      execution:
        output:
          - {{name: aanvrager, type: string, nullable: true}}
        actions:
          - {{output: aanvrager, value: {path}}}
"#
        );
        let mut service = LawExecutionService::new();
        let refused = service
            .load_law(&general_law(&reads))
            .expect_err("a read down `refers_to` twice loads");
        let message = refused.to_string();
        assert!(
            message.contains(&format!("reads `{path}`"))
                && message.contains("the one record the act refers to"),
            "{message}"
        );
    }
}

/// A rulework on schema v0.10.0 with a decision in article 2 and one in
/// article 3, and an objection in article 5 that leads on to the decision
/// on it in the same article.
fn objection_law(hooks: &str) -> String {
    format!(
        r#"{V0_10_0}
$id: wet_bezwaar_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: soorten
    text: De soorten handeling.
    machine_readable:
      act_kinds:
        - kind: BEZWAAR
        - kind: BESLUIT
  - number: '2'
    text: De vergunning wordt verleend.
    machine_readable:
      execution:
        acts:
          - {{kind: BESLUIT, outputs: [verleend]}}
        output:
          - {{name: verleend, type: boolean}}
        actions:
          - {{output: verleend, value: true}}
  - number: '3'
    text: De heffing wordt opgelegd.
    machine_readable:
      execution:
        acts:
          - {{kind: BESLUIT, outputs: [opgelegd]}}
        output:
          - {{name: opgelegd, type: boolean}}
        actions:
          - {{output: opgelegd, value: true}}
  - number: '5'
    text: Op het bezwaar beslist het bestuursorgaan.
    machine_readable:
      procedure_transitions:
        - from: {{kind: BEZWAAR}}
          to: {{kind: BESLUIT, article: '5'}}
      execution:
        acts:
          - {{kind: BEZWAAR}}
          - {{kind: BESLUIT, outputs: [herzien]}}
        output:
          - {{name: herzien, type: boolean}}
        actions:
          - {{output: herzien, value: true}}
{hooks}"#
    )
}

/// `refers_to` narrows a hook on a submission that leads on, such as an
/// objection, to the record the caller says it refers to (`Call::refers_to`):
/// the decision contested. It does not fire on an objection against
/// another decision, nor on one that refers to nothing.
#[test]
fn refers_to_narrows_a_hook_on_a_submission_to_the_record_it_refers_to() {
    let mut service = LawExecutionService::new();
    service
        .load_law(&objection_law(&hook(
            "10",
            "{kind: BEZWAAR, refers_to: {kind: BESLUIT, article: '2'}}",
            "op_bezwaar",
        )))
        .unwrap();
    let outputs = BTreeMap::new();
    let held = BTreeMap::new();
    let objection = |basis: Option<&'static str>| {
        let call = Call {
            refers_to: basis.map(|basis| regelrecht_engine::Concerning {
                basis,
                outputs: &outputs,
                held: &held,
                variant: None,
            }),
            ..Call::default()
        };
        service
            .execute_stage_in(
                "wet_bezwaar_fictief",
                "5",
                "BEZWAAR",
                None,
                BTreeMap::new(),
                call,
                DATE,
            )
            .unwrap_or_else(|e| panic!("{e}"))
    };
    let contested = objection(Some("wet_bezwaar_fictief#2"));
    assert!(fired(&contested, "op_bezwaar"), "{:?}", contested.outputs);
    let other = objection(Some("wet_bezwaar_fictief#3"));
    assert!(
        !other.outputs.contains_key("op_bezwaar"),
        "{:?}",
        other.outputs
    );
    let nothing = objection(None);
    assert!(
        !nothing.outputs.contains_key("op_bezwaar"),
        "{:?}",
        nothing.outputs
    );
    // Before any call the record is not known yet, so the listing of the
    // stage names the hook as one that may take part.
    let stage = service
        .procedure_stage("wet_bezwaar_fictief", "5", "BEZWAAR", DATE)
        .unwrap();
    assert!(
        stage
            .articles
            .iter()
            .any(|a| a.article_number == "10" && a.hook_point.is_some()),
        "{:?}",
        stage.articles
    );
}

/// `refers_to` narrows a hook on a decision to the submission it is taken
/// on, the record `$act.refers_to` reads (`Call::taken_on`). It does not
/// fire on a decision taken on an article that establishes no such
/// submission, nor on one the caller names no submission for.
#[test]
fn refers_to_narrows_a_hook_on_a_decision_to_the_submission_it_is_taken_on() {
    let mut service = LawExecutionService::new();
    service
        .load_law(&objection_law(&hook(
            "10",
            "{kind: BESLUIT, refers_to: {kind: BEZWAAR, article: '5'}}",
            "op_beslissing",
        )))
        .unwrap();
    let decision = |taken_on: Option<&str>| {
        let call = Call {
            taken_on: taken_on.map(str::to_string),
            ..Call::default()
        };
        service
            .execute_stage_in(
                "wet_bezwaar_fictief",
                "5",
                "BESLUIT",
                None,
                BTreeMap::new(),
                call,
                DATE,
            )
            .unwrap_or_else(|e| panic!("{e}"))
    };
    let on_objection = decision(Some("wet_bezwaar_fictief#5"));
    assert!(
        fired(&on_objection, "op_beslissing"),
        "{:?}",
        on_objection.outputs
    );
    for taken_on in [Some("wet_bezwaar_fictief#2"), None] {
        let other = decision(taken_on);
        assert!(
            !other.outputs.contains_key("op_beslissing"),
            "{taken_on:?}: {:?}",
            other.outputs
        );
    }
}

/// A record the caller names under an article that is not loaded cannot be
/// found, yet a hook narrowed to another article cannot match it whatever it
/// is: the run goes on without it. Only a hook narrowed to that article, or
/// to none, cannot be matched, and that is an error.
#[test]
fn a_record_under_an_article_not_loaded_matches_no_narrowing_to_another_article() {
    let mut service = LawExecutionService::new();
    service
        .load_law(&objection_law(&format!(
            "{}{}",
            hook(
                "10",
                "{kind: BESLUIT, refers_to: {kind: BEZWAAR, article: '5'}}",
                "op_beslissing",
            ),
            hook(
                "11",
                "{kind: BEZWAAR, refers_to: {kind: BESLUIT, article: '2'}}",
                "op_bezwaar",
            ),
        )))
        .unwrap();
    let run = |stage: &str, call: Call<'_>| {
        service.execute_stage_in(
            "wet_bezwaar_fictief",
            "5",
            stage,
            None,
            BTreeMap::new(),
            call,
            DATE,
        )
    };
    let decision = run(
        "BESLUIT",
        Call {
            taken_on: Some("wet_elders_fictief#9".into()),
            ..Call::default()
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        !decision.outputs.contains_key("op_beslissing"),
        "{:?}",
        decision.outputs
    );

    let outputs = BTreeMap::new();
    let held = BTreeMap::new();
    let objection = run(
        "BEZWAAR",
        Call {
            refers_to: Some(regelrecht_engine::Concerning {
                basis: "wet_elders_fictief#9",
                outputs: &outputs,
                held: &held,
                variant: None,
            }),
            ..Call::default()
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        !objection.outputs.contains_key("op_bezwaar"),
        "{:?}",
        objection.outputs
    );

    // A narrowing to the article that is not loaded could match the record,
    // so the run cannot tell.
    let mut naming_it = LawExecutionService::new();
    naming_it
        .load_law(&objection_law(&hook(
            "10",
            "{kind: BESLUIT, refers_to: {kind: BEZWAAR, article: 'wet_elders_fictief#9'}}",
            "op_beslissing",
        )))
        .unwrap();
    let error = naming_it
        .execute_stage_in(
            "wet_bezwaar_fictief",
            "5",
            "BESLUIT",
            None,
            BTreeMap::new(),
            Call {
                taken_on: Some("wet_elders_fictief#9".into()),
                ..Call::default()
            },
            DATE,
        )
        .unwrap_err()
        .to_string();
    assert!(error.contains("no article in force"), "{error}");
}
