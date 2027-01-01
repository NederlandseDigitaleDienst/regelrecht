//! One small fictional regelwerk per construct, in the old form and with what
//! the migration makes of it.

use super::*;

const OLD: &str = "https://raw.githubusercontent.com/MinBZK/regelrecht/refs/tags/schema-v0.9.0/schema/v0.9.0/schema.json";

/// A regelwerk on `schema` with one article 1, whose model is
/// `machine_readable`, indented six spaces.
fn law_on(schema: &str, id: &str, machine_readable: &str) -> String {
    format!(
        "---
# Kop van het bestand.
$schema: {schema}
$id: {id}
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
bwb_id: BWBR0000001
url: https://example.org/wet
articles:
  - number: '1'
    text: >-
      De eerste zin.


      De tweede zin # geen commentaar.
    url: https://example.org/wet#Artikel1
    machine_readable:
{machine_readable}"
    )
}

fn law(machine_readable: &str) -> String {
    law_on(OLD, "vergunningwet", machine_readable)
}

/// The set the fixtures run in: a general act that declares the kinds.
fn declared() -> Declared {
    let mut declared = Declared::default();
    declared
        .add(&law_on(
            SCHEMA_URL,
            "algemene_wet",
            "      act_kinds:
        - kind: BESLUIT
          variants: [AFWIJZING]
        - kind: AANVRAAG
        - kind: BEKENDMAKING
      procedure_transitions:
        - {from: {kind: AANVRAAG}, to: {kind: BESLUIT}}
",
        ))
        .expect("a readable regelwerk");
    declared
}

fn migrated(yaml: &str) -> Migration {
    migrate(yaml, &declared()).expect("migrates")
}

/// The fields and needs of the blockers.
fn open_places(migration: &Migration) -> Vec<(&str, Needs)> {
    migration
        .blockers
        .iter()
        .map(|b| (b.field.as_str(), b.needs))
        .collect()
}

/// Migrate `old`, expect `new` and nothing left open, and expect a second run
/// to change nothing.
fn becomes(old: &str, new: &str) -> Migration {
    let migration = migrated(&law(old));
    assert_eq!(migration.yaml, law_on(SCHEMA_URL, "vergunningwet", new));
    assert_eq!(migration.blockers, []);
    assert!(migration.is_clean(), "{:?}", migration.schema_errors);
    assert!(migration.structural_changes);
    let again = migrated(&migration.yaml);
    assert_eq!(again.yaml, migration.yaml, "a second run changes nothing");
    assert_eq!(again.account.converted, 0);
    assert!(again.is_clean(), "{:?}", again.blockers);
    migration
}

mod schema_line {
    use super::*;

    fn bare(schema: &str) -> String {
        let model = law("      competent_authority: x\n");
        let end = model.find("    machine_readable:").expect("a model");
        model
            .get(..end)
            .expect("the text before it")
            .replace(&format!("$schema: {OLD}"), schema)
    }

    #[test]
    fn a_text_without_a_model_changes_in_its_schema_url_alone_and_keeps_its_form() {
        let old = "https://example.org/schema/v0.3.1/schema.json";
        for form in [
            "$schema: URL",
            "$schema: 'URL'  # bron",
            "$schema: >-\n  URL",
            "$schema: |2-\n  URL",
        ] {
            let yaml = bare(&form.replace("URL", old));
            let migration = migrated(&yaml);
            assert_eq!(migration.yaml, yaml.replace(old, SCHEMA_URL), "{form}");
            assert_eq!(migration.from_version, "v0.3.1");
            assert!(!migration.structural_changes);
            assert!(migration.is_clean(), "{:?}", migration.schema_errors);
            assert_eq!(migrated(&migration.yaml).yaml, migration.yaml);
        }
    }

    #[test]
    fn a_document_without_a_known_schema_is_refused() {
        for schema in ["$schema:", "$schema: https://example.org/s.json", "x: 1"] {
            let error = migrate(&bare(schema), &declared()).expect_err(schema);
            assert!(error.contains("$schema"), "{error}");
        }
    }
}

#[test]
fn only_a_version_after_the_target_is_newer() {
    for (version, newer) in [
        ("v0.9.0", false),
        (TARGET_VERSION, false),
        ("v0.11.0", true),
        ("?", false),
    ] {
        assert_eq!(is_newer_than_target(version), newer, "{version}");
    }
}

mod money {
    use super::*;

    #[test]
    fn a_eurocent_on_something_that_is_no_number_is_left_to_a_human() {
        let migration = migrated(&law("      definitions:
        tarief:
          value: veel
          type: string
          type_spec: {unit: eurocent}
"));
        assert_eq!(
            open_places(&migration),
            [("definitions.tarief.type_spec.unit", Needs::Modelling)]
        );
        assert!(migration.yaml.contains("unit: eurocent"));
    }

    #[test]
    fn a_unit_of_money_goes_and_a_number_with_one_becomes_an_amount() {
        let migration = becomes(
            "      definitions:
        # Bedrag per jaar.
        tarief:
          value: 1500
          type: amount
          type_spec:
            unit: eurocent # in centen
      execution:
        output:
          - name: bedrag
            type: number
            type_spec: {unit: eurocent, precision: 0}
        actions:
          - output: bedrag
            value: $tarief
",
            "      definitions:
        # Bedrag per jaar.
        tarief:
          value: 1500
          type: amount
          # in centen
      execution:
        output:
          - name: bedrag
            type: amount
            type_spec: {precision: 0}
        actions:
          - output: bedrag
            value: $tarief
",
        );
        assert_eq!(migration.dropped.len(), 2);
        assert_eq!(migration.dropped[0].field, "definitions.tarief.type_spec");
        assert_eq!(migration.dropped[0].value, "type_spec: unit: eurocent");
        assert_eq!(migration.account.dropped, 3);
    }

    #[test]
    fn a_unit_euro_is_left_to_a_human() {
        let migration = migrated(&law("      execution:
        output:
          - name: bedrag
            type: amount
            type_spec:
              unit: euro
        actions:
          - output: bedrag
            value: 15
"));
        assert_eq!(
            open_places(&migration),
            [("execution.output[0].type_spec.unit", Needs::Modelling)]
        );
        assert!(migration.yaml.contains("unit: euro"));
    }
}

mod produces {
    use super::*;

    const EXECUTION: &str = "        parameters:
          - name: oppervlakte
            type: number
        output:
          - name: verleend
            type: boolean
          - name: oppervlakte_klopt
            type: boolean
        actions:
          - output: oppervlakte_klopt
            value: true
          - output: verleend
            value: $oppervlakte_klopt
";

    fn with(produces: &str) -> String {
        format!("      execution:\n{produces}{EXECUTION}")
    }

    #[test]
    fn a_granting_decision_becomes_an_act_with_a_variant_of_its_own() {
        let migration = migrated(&law(&with(
            "        # Eerste lid.
        produces: # het besluit
          # Awb 1:3
          legal_character: BESCHIKKING
          decision_type: TOEKENNING
",
        )));
        let new = format!(
            "      act_kinds:
        - extends: algemene_wet#BESLUIT
          variants:
            - TOEKENNING
      execution:
        # Eerste lid.
        acts:
          # het besluit
          # Awb 1:3
          - kind: algemene_wet#BESLUIT
            legal_character: BESCHIKKING
            variant: TOEKENNING
            outputs:
              - verleend
              - oppervlakte_klopt
{EXECUTION}"
        );
        assert_eq!(migration.yaml, law_on(SCHEMA_URL, "vergunningwet", &new));
        assert!(migration.is_clean(), "{:?}", migration.blockers);
        // A refusal under this article would be called a grant.
        assert_eq!(migration.reviews.len(), 1);
        assert_eq!(
            migration.reviews[0].field,
            "execution.produces.decision_type"
        );
    }

    #[test]
    fn a_submission_and_its_decision_become_two_acts() {
        let migration = becomes(
            &with(
                "        produces:
          - type: AANVRAAG
            requests: vergunningwet#1 # dit artikel
            parameters:
              - oppervlakte
          - type: BESCHIKKING
            decision_type: AFWIJZING
            derived: [oppervlakte_klopt]
",
            ),
            &with(
                "        acts:
          - kind: algemene_wet#AANVRAAG
            # dit artikel
            parameters:
              - oppervlakte
          - kind: algemene_wet#BESLUIT
            legal_character: BESCHIKKING
            outputs:
              - verleend
            variant: algemene_wet#AFWIJZING
            derived: [oppervlakte_klopt]
",
            ),
        );
        assert_eq!(migration.dropped.len(), 1);
        assert_eq!(migration.dropped[0].value, "requests: vergunningwet#1");
    }

    #[test]
    fn a_label_goes_and_says_what_it_was() {
        for label in [
            "TOETS",
            "WAARDEBEPALING",
            "INFORMATIEF\n          decision_type: GEEN_BESLUIT",
        ] {
            let migration = becomes(
                &with(&format!(
                    "        produces:\n          legal_character: {label}\n"
                )),
                &with(""),
            );
            assert_eq!(migration.dropped.len(), 1);
            assert_eq!(migration.dropped[0].field, "execution.produces");
        }
    }

    #[test]
    fn what_the_text_has_to_say_is_a_legal_judgement_and_stays() {
        for (old, field) in [
            (
                "TOETS\n          decision_type: GOEDKEURING",
                "execution.produces",
            ),
            ("BESLUIT_VAN_ALGEMENE_STREKKING", "execution.produces"),
            (
                "BESCHIKKING\n          decision_type: AANSLAG",
                "execution.produces.decision_type",
            ),
            (
                "BESCHIKKING\n          decision_type: ANDERE_HANDELING",
                "execution.produces.decision_type",
            ),
        ] {
            let migration = migrated(&law(&with(&format!(
                "        produces:\n          legal_character: {old}\n"
            ))));
            assert_eq!(open_places(&migration), [(field, Needs::Legal)], "{old}");
            let last = old.rsplit(' ').next().expect("a value");
            assert!(migration.yaml.contains(last), "{old} vanished");
            assert!(!migration.schema_errors.is_empty(), "{old} validates");
        }
    }

    #[test]
    fn keys_without_a_counterpart_stay_and_are_reported() {
        let migration = migrated(&law(&with(
            "        produces:
          - type: AANVRAAG
            requests: andere_wet#2
          - type: BESCHIKKING
            procedure_id: kort
            moment:
              parameter: oppervlakte
              legal_basis: {law: vergunningwet, article: '1'}
            effects:
              - revokes: refers_to
              - revokes: oppervlakte
",
        )));
        assert_eq!(
            open_places(&migration),
            [
                ("execution.produces[0].requests", Needs::Modelling),
                ("execution.produces[1].procedure_id", Needs::Modelling),
                ("execution.produces[1].moment", Needs::Modelling),
                ("execution.produces[1].effects[0].revokes", Needs::Modelling),
            ]
        );
        for kept in ["requests: andere_wet#2", "procedure_id: kort", "moment:"] {
            assert!(migration.yaml.contains(kept), "{kept} vanished");
        }
        assert!(migration.yaml.contains("- revokes: $oppervlakte"));
        assert!(migration.blockers[0].decide.contains("andere_wet#2"));
    }

    #[test]
    fn a_submission_no_transition_orders_before_its_decision_is_a_blocker() {
        let mut set = Declared::default();
        set.add(&law_on(
            SCHEMA_URL,
            "algemene_wet",
            "      act_kinds: [{kind: BESLUIT}, {kind: AANVRAAG}]\n",
        ))
        .expect("a readable regelwerk");
        let yaml = law(&with(
            "        produces:
          - type: AANVRAAG
            requests: vergunningwet#1
          - type: BESCHIKKING
",
        ));
        let migration = migrate(&yaml, &set).expect("migrates");
        assert_eq!(
            open_places(&migration),
            [("execution.produces[0]", Needs::Set)]
        );
        assert!(migration.blockers[0].rerun);
    }

    #[test]
    fn a_label_beside_an_act_stays() {
        let migration = migrated(&law(&with(
            "        produces:
          - type: TOETS
          - type: AANVRAAG
",
        )));
        assert_eq!(
            open_places(&migration),
            [("execution.produces", Needs::Modelling)]
        );
        assert!(migration.yaml.contains("- type: TOETS"));
        assert!(migration.blockers[0].rerun);
    }

    #[test]
    fn a_decision_in_flow_style_becomes_an_act() {
        becomes(
            &with("        produces: {legal_character: BESCHIKKING}\n"),
            &with(
                "        acts:
          - kind: algemene_wet#BESLUIT
            legal_character: BESCHIKKING
            outputs:
              - verleend
              - oppervlakte_klopt
",
            ),
        );
    }

    #[test]
    fn what_the_one_decision_of_an_article_says_beside_its_name_stays() {
        let migration = migrated(&law(&with(
            "        produces:
          legal_character: BESCHIKKING
          procedure_id: kort
          eigen: 1
",
        )));
        assert_eq!(
            open_places(&migration),
            [
                ("execution.produces.procedure_id", Needs::Modelling),
                ("execution.produces.eigen", Needs::Modelling),
            ]
        );
        assert!(migration.blockers.iter().all(|b| b.rerun));
    }

    #[test]
    fn an_effect_on_a_value_that_is_already_marked_stays_as_it_is() {
        let migration = migrated(&law(&with(
            "        produces:
          - type: BESCHIKKING
            effects:
              - revokes: $oppervlakte
",
        )));
        assert!(migration.yaml.contains("- revokes: $oppervlakte"));
    }

    #[test]
    fn a_variant_nobody_declares_is_told_apart_from_one_that_is_none() {
        for (variant, why) in [
            ("ANDERE_HANDELING", "contradicts"),
            ("AANSLAG", "no single other regelwerk"),
        ] {
            let migration = migrated(&law(&with(&format!(
                "        produces:
          legal_character: BESCHIKKING
          decision_type: {variant}
"
            ))));
            assert!(migration.blockers[0].reason.contains(why), "{variant}");
            // The act itself is converted; only its variant is open.
            assert!(!migration.blockers[0].rerun, "{variant}");
        }
    }

    #[test]
    fn a_label_that_says_more_is_no_label() {
        let migration = migrated(&law(&with(
            "        produces:
          - type: TOETS
            outputs: [verleend]
            effects:
              - revokes: oppervlakte
",
        )));
        assert_eq!(
            open_places(&migration),
            [("execution.produces[0].effects", Needs::Modelling)]
        );
        assert_eq!(migration.dropped, []);
    }

    #[test]
    fn a_submission_without_a_decision_beside_it_keeps_what_it_requests() {
        let migration = migrated(&law(&with(
            "        produces:
          - type: AANVRAAG
            requests: vergunningwet#1
",
        )));
        assert_eq!(
            open_places(&migration),
            [("execution.produces[0].requests", Needs::Modelling)]
        );
    }

    #[test]
    fn an_item_in_flow_style_is_a_blocker() {
        for produces in [
            "        produces: [{type: AANVRAAG}, {type: BESCHIKKING}]\n",
            "        produces:\n          - {type: BESCHIKKING, outputs: [verleend]}\n",
        ] {
            let migration = migrated(&law(&with(produces)));
            assert_eq!(migration.blockers.len(), 1, "{produces}");
            assert!(migration.blockers[0].reason.contains("flow style"));
            assert!(migration.yaml.contains(produces), "{produces}");
        }
    }

    #[test]
    fn a_kind_no_regelwerk_of_the_set_declares_is_a_blocker() {
        let yaml = law(&with(
            "        produces:\n          legal_character: BESCHIKKING\n",
        ));
        let migration = migrate(&yaml, &Declared::default()).expect("migrates");
        assert_eq!(
            open_places(&migration),
            [("execution.produces", Needs::Set)]
        );
        assert!(migration.yaml.contains("legal_character: BESCHIKKING"));
    }
}

mod hooks_and_records {
    use super::*;

    fn hook(applies_to: &str) -> String {
        format!(
            "      hooks:
        - hook_point: post_actions
          applies_to:{applies_to}
      execution:
        output:
          - name: termijn
            type: number
        actions:
          - output: termijn
            value: 6
"
        )
    }

    #[test]
    fn a_hook_names_the_act_it_fires_on() {
        let i = "\n            ";
        for (old, new) in [
            (
                format!("{i}legal_character: BESCHIKKING"),
                format!("{i}kind: algemene_wet#BESLUIT{i}legal_character: BESCHIKKING"),
            ),
            (
                format!("{i}submission: AANVRAAG{i}established_by: vergunningwet#1"),
                format!("{i}kind: algemene_wet#AANVRAAG{i}article: '1'"),
            ),
            (
                format!("{i}legal_character: BESCHIKKING{i}stage: AANVRAAG"),
                format!(
                    "{i}kind: algemene_wet#AANVRAAG{i}leads_to:{i}  kind: algemene_wet#BESLUIT\
                     {i}  legal_character: BESCHIKKING"
                ),
            ),
            (
                format!(
                    "{i}legal_character: BESCHIKKING{i}stage: BEKENDMAKING{i}basis: andere_wet#3"
                ),
                format!(
                    "{i}kind: algemene_wet#BEKENDMAKING{i}refers_to:{i}  kind: algemene_wet#BESLUIT\
                     {i}  article: andere_wet#3{i}  legal_character: BESCHIKKING"
                ),
            ),
        ] {
            becomes(&hook(&old), &hook(&new));
        }
    }

    /// A hook on a grant, narrowed by `basis`, in an article that grants.
    fn on_a_grant(basis: &str) -> Migration {
        let filter = format!(
            "
            legal_character: BESCHIKKING
            decision_type: TOEKENNING{basis}"
        );
        migrated(&law(&hook(&filter).replace(
            "        output:",
            "        produces:
          legal_character: BESCHIKKING
          decision_type: TOEKENNING
        output:",
        )))
    }

    #[test]
    fn a_hook_names_the_grant_of_the_article_it_is_limited_to() {
        let migration = on_a_grant("\n            basis: vergunningwet#1");
        assert_eq!(migration.blockers, []);
        assert!(
            migration
                .yaml
                .contains("            variant: TOEKENNING\n      execution:"),
            "{}",
            migration.yaml
        );
    }

    #[test]
    fn a_hook_on_a_grant_under_any_law_is_a_blocker() {
        let migration = on_a_grant("");
        assert_eq!(
            open_places(&migration),
            [("hooks[0].applies_to", Needs::Modelling)]
        );
        assert!(migration.yaml.contains("decision_type: TOEKENNING"));
        // Another regelwerk that grants, but does not say so in the set.
        let elsewhere = on_a_grant("\n            basis: andere_wet#1");
        assert_eq!(
            open_places(&elsewhere),
            [("hooks[0].applies_to", Needs::Set)]
        );
        assert!(elsewhere.blockers[0].rerun);
    }

    #[test]
    fn a_hook_on_what_is_no_variant_is_a_legal_judgement() {
        let migration = migrated(&law(&hook(
            "\n            legal_character: BESCHIKKING\n            decision_type: GEEN_BESLUIT",
        )));
        assert_eq!(
            open_places(&migration),
            [("hooks[0].applies_to", Needs::Legal)]
        );
    }

    #[test]
    fn a_hook_on_a_grant_of_an_article_that_does_not_grant_is_a_blocker() {
        let migration = migrated(&law(&hook(
            "
            legal_character: BESCHIKKING
            decision_type: TOEKENNING
            basis: vergunningwet#1",
        )));
        assert_eq!(
            open_places(&migration),
            [("hooks[0].applies_to", Needs::Modelling)]
        );
        assert!(migration.blockers[0].reason.contains("this regelwerk"));
    }

    #[test]
    fn the_note_on_a_legal_character_goes_with_one_that_stays() {
        let mut set = declared();
        set.add(&law_on(
            SCHEMA_URL,
            "rechtspraakwet",
            "      act_kinds:\n        - kind: UITSPRAAK\n",
        ))
        .expect("a readable regelwerk");
        for (character, notes) in [("BESCHIKKING", 1), ("UITSPRAAK", 0)] {
            let yaml = law(&hook(&format!(
                "\n            legal_character: {character}"
            )));
            let migration = migrate(&yaml, &set).expect("migrates");
            assert_eq!(migration.blockers, []);
            assert_eq!(migration.reviews.len(), notes, "{character}");
        }
    }

    #[test]
    fn a_filter_with_a_key_that_does_not_go_with_the_rest_is_a_blocker() {
        for filter in [
            "{submission: AANVRAAG, stage: BESLUIT}",
            "{legal_character: BESCHIKKING, established_by: vergunningwet#1}",
        ] {
            let migration = migrated(&law(&hook(&format!(" {filter}"))));
            assert_eq!(
                open_places(&migration),
                [("hooks[0].applies_to", Needs::Modelling)]
            );
            assert!(migration.yaml.contains(filter));
        }
    }

    #[test]
    fn a_kind_only_another_version_of_the_regelwerk_declares_is_a_blocker() {
        let yaml = law_on(
            OLD,
            "algemene_wet",
            &hook("\n            legal_character: BESCHIKKING"),
        );
        let migration = migrated(&yaml);
        assert_eq!(
            open_places(&migration),
            [("hooks[0].applies_to", Needs::Legal)]
        );
    }

    #[test]
    fn a_filling_of_an_open_term_that_is_gone_stays_open_after_a_second_run() {
        let filling = |term: &str| {
            law(&format!(
                "      implements:
        - law: algemene_wet
          article: '1'
          open_term: {term}
"
            ))
        };
        let mut set = declared();
        set.add(&law_on(
            SCHEMA_URL,
            "algemene_wet",
            "      open_terms:\n        - {id: termijn, type: number}\n",
        ))
        .expect("a readable regelwerk");
        let known = migrate(&filling("termijn"), &set).expect("migrates");
        assert_eq!(known.blockers, []);
        let gone = migrate(&filling("dag"), &set).expect("migrates");
        assert_eq!(open_places(&gone), [("implements[0]", Needs::Modelling)]);
        assert!(gone.schema_errors.is_empty(), "{:?}", gone.schema_errors);
        assert!(gone.yaml.contains(OPEN_MARK));

        let again = migrate(&gone.yaml, &set).expect("migrates");
        assert_eq!(again.yaml, gone.yaml);
        assert_eq!(again.blockers.len(), 1);
        assert!(again.blockers[0].field.starts_with("line "));
    }

    #[test]
    fn a_parameter_of_an_article_that_overrides_a_hook_is_a_blocker() {
        let mut set = declared();
        set.add(&law_on(
            SCHEMA_URL,
            "termijnenwet",
            "      hooks:
        - hook_point: post_actions
          applies_to: {kind: algemene_wet#BESLUIT}
",
        ))
        .expect("a readable regelwerk");
        let old = "      overrides:
        - {law: termijnenwet, article: '1', output: termijn}
      execution:
        parameters:
          - name: besluit
            type: date
        output:
          - name: termijn
            type: number
        actions:
          - output: termijn
            value: 4
";
        let migration = migrate(&law(old), &set).expect("migrates");
        assert_eq!(
            open_places(&migration),
            [("execution.parameters[0]", Needs::Modelling)]
        );
        // The set does not hold the article, so nobody knows that it is a hook.
        let unknown = migrated(&law(old));
        assert_eq!(
            open_places(&unknown),
            [("execution.parameters", Needs::Set)]
        );
    }

    #[test]
    fn a_hook_on_a_stage_nobody_declares_is_a_blocker() {
        let migration = migrated(&law(&hook(
            " {legal_character: BESCHIKKING, stage: BEHANDELING}",
        )));
        assert_eq!(
            open_places(&migration),
            [("hooks[0].applies_to", Needs::Set)]
        );
        assert!(migration.yaml.contains("stage: BEHANDELING"));
    }

    #[test]
    fn a_parameter_of_a_hook_is_a_blocker() {
        let yaml = hook("\n            legal_character: BESCHIKKING").replace(
            "        output:",
            "        parameters:\n          - name: datum\n            type: date\n        output:",
        );
        let migration = migrated(&law(&yaml));
        assert_eq!(
            open_places(&migration),
            [("execution.parameters[0]", Needs::Modelling)]
        );
        assert!(migration.blockers[0].decide.contains("$act.datum"));
    }

    #[test]
    fn a_hook_already_on_the_target_version_is_left_alone() {
        let yaml = law_on(
            SCHEMA_URL,
            "vergunningwet",
            &hook(" {kind: algemene_wet#BESLUIT}").replace(
                "        output:",
                "        parameters:\n          - name: datum\n            type: date\n        output:",
            ),
        );
        let migration = migrated(&yaml);
        assert_eq!(migration.blockers, []);
        assert_eq!(migration.yaml, yaml);
    }

    #[test]
    fn a_record_in_flow_style_is_a_blocker_and_one_in_block_style_is_not() {
        for (projection, field) in [
            (" {per: vergunningwet#1#AANVRAAG}", Some("projection.per")),
            ("\n        per: vergunningwet#1#AANVRAAG", None),
            (
                "\n        steps:\n          - {record: vergunningwet#1#AANVRAAG}",
                Some("projection.steps[0].record"),
            ),
        ] {
            let migration = migrated(&law(&format!("      projection:{projection}\n")));
            let flow: Vec<&str> = migration
                .blockers
                .iter()
                .filter(|b| b.reason.contains("flow style"))
                .map(|b| b.field.as_str())
                .collect();
            assert_eq!(flow, field.into_iter().collect::<Vec<_>>(), "{projection}");
            assert_eq!(migration.blockers.iter().any(|b| b.rerun), field.is_some());
            assert_eq!(
                migration.yaml.contains("kind: algemene_wet#AANVRAAG"),
                field.is_none()
            );
        }
    }

    #[test]
    fn a_record_of_a_declared_kind_the_article_does_not_give_is_no_fact() {
        let migration = migrated(&law(
            "      projection:\n        per: andere_wet#3#BEKENDMAKING\n",
        ));
        let reason = &migration.blockers[0].reason;
        assert!(
            reason.contains("gives no BEKENDMAKING of its own"),
            "{reason}"
        );
    }

    #[test]
    fn the_record_of_a_reduction_becomes_an_address_in_full() {
        let old = "      projection:
        steps:
          # Het besluit.
          - record: vergunningwet#1#BESCHIKKING
            actions:
              - output: verleend
                value: $record.verleend
          - record: vergunningwet#1#gekeurd
            actions:
              - output: verleend
                value: false
";
        let migration = migrated(&law(old));
        assert!(
            migration.yaml.contains(
                "          - record:
              kind: algemene_wet#BESLUIT
              article: vergunningwet#1
            actions:"
            ),
            "{}",
            migration.yaml
        );
        let open = open_places(&migration);
        assert!(
            open.contains(&("projection.steps[1].record", Needs::Modelling)),
            "{open:?}"
        );
        assert!(migration.yaml.contains("record: vergunningwet#1#gekeurd"));
    }
}

mod notes {
    use super::*;

    const COMPLETE: &str = "      untranslatables:
        - construct: afronden op hele euro's
          kind: engine_operation
          reason: de afronding ontbreekt
          suggestion: een bewerking # later
          blocks: []
          legal_text_excerpt: de eerste zin
          accepted: false
";

    #[test]
    fn a_complete_untranslatable_becomes_a_marking() {
        becomes(
            COMPLETE,
            "      markings:
        - about: afronden op hele euro's
          resolution: operation
          reason: de afronding ontbreekt
          resolved_by: een bewerking # later
          target: []
          legal_text_excerpt: de eerste zin
          accepted: false
",
        );
    }

    #[test]
    fn each_field_an_untranslatable_lacks_is_a_blocker() {
        for (line, field) in [
            ("kind", "resolution"),
            ("reason", "reason"),
            ("suggestion", "resolved_by"),
            ("blocks", "target"),
            ("legal_text_excerpt", "legal_text_excerpt"),
        ] {
            let without: String = COMPLETE
                .split_inclusive('\n')
                .filter(|l| !l.trim_start().starts_with(line))
                .collect();
            let migration = migrated(&law(&without));
            let place = format!("untranslatables[0].{field}");
            assert_eq!(
                open_places(&migration),
                [(place.as_str(), Needs::Modelling)]
            );
            assert!(!migration.schema_errors.is_empty(), "{line}");
        }
    }

    #[test]
    fn a_kind_of_untranslatable_nobody_knows_is_a_blocker() {
        let migration = migrated(&law(&COMPLETE.replace("engine_operation", "anders")));
        assert_eq!(
            open_places(&migration),
            [("untranslatables[0].resolution", Needs::Modelling)]
        );
        assert!(migration.yaml.contains("anders"));
    }

    #[test]
    fn a_norm_gap_stays_for_a_human_to_name() {
        let migration = migrated(&law("      norm_gaps:\n        - norm: redelijkerwijs\n"));
        assert_eq!(
            open_places(&migration),
            [("norm_gaps[0]", Needs::Modelling)]
        );
        assert!(migration.yaml.contains("norm: redelijkerwijs"));
    }

    #[test]
    fn a_list_no_version_reads_goes_with_its_content_in_the_report() {
        let old = "      enables:
        - subject: de gemeente
      competent_authority:
        name: het college
        type: CATEGORY
";
        let (_, new) = old.split_once("gemeente\n").expect("the rest");
        let migration = becomes(old, new);
        assert_eq!(
            migration.dropped[0].value,
            "enables: - subject: de gemeente"
        );
    }
}

mod facts_and_procedures {
    use super::*;

    #[test]
    fn a_required_fact_is_a_blocker() {
        let migration = migrated(&law("      requires:
        - fact: gekeurd
          parameters: [oordeel]
        - law: andere_wet
"));
        assert_eq!(
            open_places(&migration),
            [
                ("requires[0]", Needs::Modelling),
                ("requires[1]", Needs::Modelling)
            ]
        );
        assert!(migration.yaml.contains("fact: gekeurd"));
    }

    #[test]
    fn a_procedure_block_is_a_legal_judgement() {
        let yaml = law("      definitions: {x: 1}\n").replace(
            "articles:",
            "procedure:
  - id: kort
    applies_to: {legal_character: BESCHIKKING}
    stages: [{name: BESLUIT}]
articles:",
        );
        let migration = migrated(&yaml);
        assert_eq!(migration.blockers[0].article, "-");
        assert_eq!(open_places(&migration), [("procedure[0]", Needs::Legal)]);
        assert!(migration.yaml.contains("id: kort"));
    }
}

mod whole {
    use super::*;

    #[test]
    fn what_no_rule_foresaw_is_a_blocker_and_not_a_clean_result() {
        let migration = migrated(&law("      onbekend: 1\n      competent_authority: '#x'\n"));
        assert_eq!(migration.blockers.len(), 1, "{:?}", migration.blockers);
        assert!(migration.blockers[0].reason.contains("onbekend"));
        assert_eq!(migration.blockers[0].article, "1");
    }

    #[test]
    fn what_the_engine_refuses_is_a_blocker() {
        let migration = migrated(&law("      execution:
        output:
          - name: verleend
            type: boolean
        actions:
          - output: verleend
            value: 5
"));
        assert!(migration.schema_errors.is_empty());
        assert_eq!(migration.blockers.len(), 1, "{:?}", migration.blockers);
        assert!(migration.blockers[0].reason.contains("refuses it"));
    }

    #[test]
    fn a_schema_error_under_a_key_that_is_a_number_names_that_key() {
        let migration = migrated(&law("      definitions:
        2024:
          value: 5
          eigen: 1
"));
        assert_eq!(migration.blockers[0].field, "definitions.2024");
    }

    #[test]
    fn a_file_with_blockers_written_down_does_not_change_in_a_second_run() {
        let migration = migrated(&law("      untranslatables:\n        - construct: iets\n"));
        assert!(!migration.is_clean());
        let again = migrated(&migration.yaml);
        assert_eq!(again.yaml, migration.yaml);
        assert!(!again.is_clean());
    }

    #[test]
    fn two_drops_in_one_mapping_leave_no_empty_mapping() {
        let migration = migrated(&law("      enables: []\n      legal_basis_for: []\n"));
        assert_eq!(migration.dropped.len(), 1);
        assert_eq!(
            open_places(&migration),
            [("legal_basis_for", Needs::Modelling)]
        );
    }

    #[test]
    fn of_two_drops_in_one_flow_mapping_one_is_a_blocker() {
        let migration = migrated(&law(
            "      {enables: [], definitions: {x: 1}, legal_basis_for: []}\n",
        ));
        assert_eq!(migration.dropped.len(), 1);
        assert_eq!(
            open_places(&migration),
            [("legal_basis_for", Needs::Modelling)]
        );
        assert!(migration.blockers[0].decide.contains("flow style"));
    }

    #[test]
    fn a_key_that_is_a_number_is_accounted_for() {
        let migration = migrated(&law("      definitions:
        2024:
          value: 5
          type: amount
          type_spec: {unit: eurocent}
"));
        assert_eq!(migration.dropped.len(), 1);
    }

    #[test]
    fn an_alias_in_a_model_is_refused() {
        let error = migrate(
            &law("      definitions: {x: &een 1, y: *een}\n"),
            &declared(),
        )
        .expect_err("an alias");
        assert!(error.contains("anchor or alias"), "{error}");
    }

    #[test]
    fn windows_line_breaks_stay() {
        let yaml = law("      enables: []\n      definitions: {x: 1}\n").replace('\n', "\r\n");
        let migration = migrated(&yaml);
        assert!(!migration.yaml.replace("\r\n", "").contains('\n'));
        assert!(!migration.yaml.contains("enables"));
    }
}
