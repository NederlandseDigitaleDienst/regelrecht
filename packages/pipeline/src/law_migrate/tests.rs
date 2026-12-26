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
    declared.add(&law_on(
        SCHEMA_URL,
        "algemene_wet",
        "      act_kinds:
        - kind: BESLUIT
          variants: [AFWIJZING]
        - kind: AANVRAAG
        - kind: BEKENDMAKING
",
    ));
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
    let again = migrated(&migration.yaml);
    assert_eq!(again.yaml, migration.yaml, "a second run changes nothing");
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

mod money {
    use super::*;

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

    #[test]
    fn a_hook_names_the_variant_its_own_regelwerk_declares_in_the_same_run() {
        let grants = hook(
            "
            legal_character: BESCHIKKING
            decision_type: TOEKENNING",
        )
        .replace(
            "        output:",
            "        produces:
          legal_character: BESCHIKKING
          decision_type: TOEKENNING
        output:",
        );
        let migration = migrated(&law(&grants));
        assert_eq!(migration.blockers, []);
        assert!(
            migration
                .yaml
                .contains("            variant: TOEKENNING\n      execution")
        );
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
        ));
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
        assert_eq!(unknown.blockers, []);
        assert_eq!(unknown.reviews.len(), 1);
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
        // `INFORMATIEF` beside a key no version of the schema has.
        let migration = migrated(&law("      onbekend: 1\n      competent_authority: '#x'\n"));
        assert_eq!(migration.blockers.len(), 1, "{:?}", migration.blockers);
        assert!(migration.blockers[0].reason.contains("onbekend"));
        assert_eq!(migration.blockers[0].article, "1");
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
