//! An invulhulp of a UI spec (`assist`, src/ui_spec/invulhulp.rs) played as
//! the invulhulp poc plays it in the browser: the source of
//! `corpus-poc/invulhulp/bron.yaml`, the forms of its screens and executing
//! the article of a screen, with what it gives bound to the next screen.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;

use chrono::NaiveDate;
use regelrecht_poc_chronolexografie::bundel::{Bron, BronStand, met_bronnen};
use regelrecht_poc_chronolexografie::kern;
use regelrecht_poc_chronolexografie::spel::Spel;
use regelrecht_poc_chronolexografie::ui_spec;
use serde_json::{Map, Value, json};

mod common;
use common::repo;

const MANIFEST: &str = "corpus-poc/invulhulp/bron.yaml";
const CASUS: &str = "gehandicaptenparkeerkaart";
const CRITERIA: &str = "regeling_gehandicaptenparkeerkaart#1";

fn dag() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 10, 13).unwrap()
}

/// The files of the poc's source, with its UI spec swapped for `spec` when
/// given.
fn bestanden(spec: Option<&str>) -> BTreeMap<String, String> {
    let mut b = regelrecht_corpus::source_manifest::lokaal(&repo().join(MANIFEST))
        .unwrap_or_else(|e| panic!("{e}"));
    if let Some(spec) = spec {
        b.insert("ui_spec.yaml".into(), spec.into());
    }
    b
}

/// The cases of the source, on an empty bundle as the poc loads them, and
/// what became of the source.
fn laden(spec: Option<&str>) -> (Vec<kern::Corpus>, BronStand) {
    let bron = Bron {
        naam: "invulhulp".into(),
        bestanden: bestanden(spec),
        ..Bron::default()
    };
    let (alle, mut standen) = met_bronnen(BTreeMap::new(), vec![bron]).unwrap();
    (alle, standen.remove(0))
}

fn spel() -> Spel {
    let (alle, stand) = laden(None);
    assert_eq!(stand.fout, None, "{stand:?}");
    assert!(stand.fouten.is_empty(), "{stand:?}");
    let mut spel = Spel::met_bronnen(alle, vec![stand]);
    spel.kiezen(CASUS).unwrap();
    spel
}

fn map(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        v => panic!("no object: {v}"),
    }
}

#[test]
fn the_ui_spec_of_the_poc_holds_against_the_law() {
    let (alle, _) = laden(None);
    let corpus = alle.iter().find(|c| c.casus.id == CASUS).unwrap();
    assert_eq!(
        kern::ui_spec_zonder_grond(corpus).unwrap(),
        Vec::<String>::new()
    );
}

#[test]
fn each_screen_asks_what_the_law_asks_and_an_article_shows_its_outputs() {
    let vormen = spel().vormen(dag()).unwrap();
    let hulp = &vormen["invulhulpen"][0];
    assert_eq!(hulp["id"], "HULP");
    let criteria = &hulp["schermen"][0];
    assert_eq!(criteria["artikel"], CRITERIA);
    let velden: Vec<&str> = criteria["velden"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["naam"].as_str().unwrap())
        .collect();
    assert_eq!(
        velden,
        [
            "langdurige_loopbeperking",
            "continu_afhankelijk_van_hulp_bestuurder",
            "permanent_rolstoelgebonden",
            "ernstige_beperkingen_andere_dan_loopbeperkingen"
        ]
    );
    let uitvoer: Vec<&str> = criteria["uitvoer"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["naam"].as_str().unwrap())
        .collect();
    assert_eq!(
        uitvoer,
        [
            "komt_in_aanmerking_als_bestuurder",
            "komt_in_aanmerking_als_passagier"
        ]
    );
    // The application form: the fields of the submission, the bound one among them.
    let aanvraag = &hulp["schermen"][1];
    assert_eq!(
        aanvraag["indiening"],
        "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw#49"
    );
    assert_eq!(
        aanvraag["koppelingen"]["kaart_als_bestuurder"],
        "regeling_gehandicaptenparkeerkaart#1#komt_in_aanmerking_als_bestuurder"
    );
    assert!(
        aanvraag["velden"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["naam"] == "kaart_als_bestuurder")
    );
}

#[test]
fn executing_a_screen_gives_every_output_and_records_nothing() {
    let mut spel = spel();
    let voor = spel.kroniek().unwrap();
    let velden = map(json!({
        "langdurige_loopbeperking": true,
        "continu_afhankelijk_van_hulp_bestuurder": false,
        "permanent_rolstoelgebonden": false,
        "ernstige_beperkingen_andere_dan_loopbeperkingen": false,
    }));
    let uit = spel.invullen(CRITERIA, &velden, dag()).unwrap();
    assert_eq!(uit["komt_in_aanmerking_als_bestuurder"]["waarde"], true);
    assert_eq!(uit["komt_in_aanmerking_als_passagier"]["waarde"], false);
    assert_eq!(
        spel.kroniek().unwrap(),
        voor,
        "an invulhulp records nothing"
    );
}

#[test]
fn a_missing_input_leaves_the_output_empty_with_the_reason() {
    let uit = spel().invullen(CRITERIA, &Map::new(), dag()).unwrap();
    let bestuurder = &uit["komt_in_aanmerking_als_bestuurder"];
    assert_eq!(bestuurder["waarde"], Value::Null);
    assert!(bestuurder["fout"].is_string(), "{bestuurder}");
}

#[test]
fn an_article_no_screen_executes_is_refused() {
    let e = spel()
        .invullen(
            "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw#51",
            &Map::new(),
            dag(),
        )
        .unwrap_err();
    assert!(
        e.to_string().contains("no screen of an invulhulp executes"),
        "{e}"
    );
}

#[test]
fn a_binding_the_law_gives_no_ground_for_is_named() {
    let spec = format!(
        "elements:
  - id: HULP
    assist:
      screens:
        - id: een
          article: {CRITERIA}
        - id: twee
          article: besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw#51
          fill:
            dag_van_afgifte: {{from: {CRITERIA}#bestaat_niet}}
            niet_gevraagd: {{from: {CRITERIA}#komt_in_aanmerking_als_bestuurder}}
"
    );
    // The UI spec itself reads; only the law refuses it.
    assert!(ui_spec::lees(&spec).is_ok());
    // Loading the source refuses the case on it, with the reason.
    let (alle, stand) = laden(Some(&spec));
    assert!(alle.iter().all(|c| c.casus.id != CASUS), "the case loaded");
    let tekst = stand.fouten.join("\n");
    assert!(tekst.contains("has no output 'bestaat_niet'"), "{tekst}");
    assert!(tekst.contains("`fill` gives 'niet_gevraagd'"), "{tekst}");
}

#[test]
fn a_form_of_no_submission_of_the_case_is_named() {
    let spec = format!(
        "elements:
  - id: HULP
    assist:
      screens:
        - id: formulier
          submission: {CRITERIA}
"
    );
    let (alle, stand) = laden(Some(&spec));
    assert!(alle.iter().all(|c| c.casus.id != CASUS), "the case loaded");
    let tekst = stand.fouten.join("\n");
    assert!(tekst.contains("is no submission of this case"), "{tekst}");
}

const WBSO: &str = "s_en_o_verklaring";
const WET: &str = "wet_vermindering_afdracht_loonbelasting_en_premie_voor_de_volksverzekeringen";

/// The case with a UI spec of its own in the source, chosen.
fn spel_eigen_spec() -> Spel {
    spel_eigen_spec_met(|spec| spec)
}

/// The source loaded with the WBSO case's own UI spec rewritten by `wijzig`.
fn laden_met(wijzig: impl FnOnce(String) -> String) -> (Vec<kern::Corpus>, BronStand) {
    let mut b = bestanden(None);
    let pad = format!("casussen/{WBSO}/ui_spec.yaml");
    let spec = b.remove(&pad).unwrap();
    b.insert(pad, wijzig(spec));
    let bron = Bron {
        naam: "invulhulp".into(),
        bestanden: b,
        ..Bron::default()
    };
    let (alle, mut standen) = met_bronnen(BTreeMap::new(), vec![bron]).unwrap();
    (alle, standen.remove(0))
}

/// [`spel_eigen_spec`], with the case's own UI spec rewritten by `wijzig`.
fn spel_eigen_spec_met(wijzig: impl FnOnce(String) -> String) -> Spel {
    let (alle, stand) = laden_met(wijzig);
    assert!(stand.fouten.is_empty(), "{stand:?}");
    let mut spel = Spel::met_bronnen(alle, vec![stand]);
    spel.kiezen(WBSO).unwrap();
    spel
}

/// The fields of the amount screen, apart from the inputs it binds.
fn bedrag_velden() -> Map<String, Value> {
    map(json!({
        "voornemens_s_en_o_te_verrichten": true,
        "aantal_uren": 1000,
        "kiest_forfaitaire_kosten": true,
        "heeft_s_en_o_verklaring_in_referentiejaar": false,
        "som_eerdere_perioden_kalenderjaar": 0,
        "uren_eerdere_perioden_kalenderjaar": 0,
        "was_geen_inhoudingsplichtige_in_vijf_voorafgaande_jaren": false,
        "jaren_met_s_en_o_verklaring_in_die_periode": 0,
    }))
}

#[test]
fn a_case_with_its_own_ui_spec_in_the_source_shows_that_one() {
    let vormen = spel_eigen_spec().vormen(dag()).unwrap();
    let hulpen = vormen["invulhulpen"].as_array().unwrap();
    assert_eq!(hulpen.len(), 1);
    assert_eq!(hulpen[0]["schermen"][0]["artikel"], format!("{WET}#1"));
    // The other case of the source keeps the source's UI spec.
    let vormen = spel().vormen(dag()).unwrap();
    assert_eq!(vormen["invulhulpen"][0]["schermen"][0]["artikel"], CRITERIA);
}

#[test]
fn an_input_a_screen_binds_is_a_field_of_it_and_takes_the_earlier_output() {
    let mut spel = spel_eigen_spec();
    let vormen = spel.vormen(dag()).unwrap();
    let bedrag = &vormen["invulhulpen"][0]["schermen"][1];
    let invoer: Vec<&str> = bedrag["velden"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v["invoer"] == true)
        .map(|v| v["naam"].as_str().unwrap())
        .collect();
    assert_eq!(
        invoer,
        [
            "is_s_en_o_inhoudingsplichtige",
            "is_speur_en_ontwikkelingswerk"
        ]
    );
    let werk = spel
        .invullen(
            &format!("{WET}#1"),
            &map(json!({
                "is_inhoudingsplichtige": true,
                "drijft_onderneming": true,
                "is_publieke_kennisinstelling": false,
                "is_s_en_o_belastingplichtige": false,
                "werk_systematisch_georganiseerd": true,
                "werk_verricht_in_lidstaat_eu": true,
                "werk_gericht_op_technisch_wetenschappelijk_onderzoek": false,
                "werk_gericht_op_technisch_nieuwe_ontwikkeling": true,
                "werk_valt_onder_vierde_lid": false,
            })),
            dag(),
        )
        .unwrap();
    let mut velden = bedrag_velden();
    for naam in invoer {
        velden.insert(naam.into(), werk[naam]["waarde"].clone());
    }
    let uit = spel.invullen(&format!("{WET}#23"), &velden, dag()).unwrap();
    assert_eq!(uit["verstrekt_s_en_o_verklaring"]["waarde"], true, "{uit}");
    assert_eq!(uit["s_en_o_afdrachtvermindering"]["waarde"], json!(1404000));
}

#[test]
fn a_value_given_for_an_input_no_screen_binds_does_not_stand_for_it() {
    let binding = format!(
        "            is_s_en_o_inhoudingsplichtige:\n              from: {WET}#1#is_s_en_o_inhoudingsplichtige\n"
    );
    let mut spel = spel_eigen_spec_met(|spec| {
        assert!(
            spec.contains(&binding),
            "the case's UI spec binds the input"
        );
        spec.replace(&binding, "")
    });
    let mut velden = bedrag_velden();
    velden.insert("is_s_en_o_inhoudingsplichtige".into(), json!(true));
    velden.insert("is_speur_en_ontwikkelingswerk".into(), json!(true));
    let uit = spel.invullen(&format!("{WET}#23"), &velden, dag()).unwrap();
    let bedrag = &uit["s_en_o_afdrachtvermindering"];
    assert_eq!(bedrag["waarde"], Value::Null, "{uit}");
    assert!(bedrag["fout"].is_string(), "{uit}");
}

const ZORGTOESLAG: &str = "zorgtoeslag";

#[test]
fn an_input_a_screen_asks_is_a_field_and_its_value_stands_for_its_source() {
    let (alle, stand) = laden(None);
    assert!(stand.fouten.is_empty(), "{stand:?}");
    let mut spel = Spel::met_bronnen(alle, vec![stand]);
    spel.kiezen(ZORGTOESLAG).unwrap();
    let d = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
    let vormen = spel.vormen(d).unwrap();
    let toeslag = &vormen["invulhulpen"][0]["schermen"][1];
    let velden: Vec<(&str, bool)> = toeslag["velden"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| (v["naam"].as_str().unwrap(), v["invoer"] == true))
        .collect();
    // Asked inputs are fields to fill in, the bound one is known, and the
    // parameter with a fixed value is no field at all.
    assert!(
        velden.contains(&("heeft_toeslagpartner", false)),
        "{velden:?}"
    );
    assert!(velden.contains(&("toetsingsinkomen", true)), "{velden:?}");
    assert!(!velden.iter().any(|(n, _)| *n == "bsn"), "{velden:?}");
    // A toetsingsinkomen of 30.000 euro for someone without a partner. The
    // partner's income is asked and left empty, so it is never looked up.
    let uit = spel
        .invullen(
            "wet_op_de_zorgtoeslag#2",
            &map(json!({
                "toetsingsinkomen": 3000000,
                "is_verzekerde": true,
                "heeft_toeslagpartner": false,
                "vermogen_onder_grens": true,
            })),
            d,
        )
        .unwrap();
    assert_eq!(uit["heeft_recht_op_zorgtoeslag"]["waarde"], true, "{uit}");
    assert_eq!(uit["hoogte_zorgtoeslag"]["waarde"], json!(133084), "{uit}");
}

/// Every amount on an article screen of each invulhulp of the source, a field
/// or a value shown, that the UI spec does not give in euros (`format:
/// euro`), and every yes-or-no field it leaves without a `widget`, so neither
/// a checkbox nor a question with yes and no.
fn zonder_euro_of_widget() -> Vec<String> {
    let (alle, stand) = laden(None);
    assert!(stand.fouten.is_empty(), "{stand:?}");
    let mut spel = Spel::met_bronnen(alle, vec![stand]);
    let mut uit = Vec::new();
    for (casus, d) in [
        (CASUS, dag()),
        (WBSO, NaiveDate::from_ymd_opt(2026, 3, 2).unwrap()),
        (
            "prijsplafond_energie",
            NaiveDate::from_ymd_opt(2026, 6, 1).unwrap(),
        ),
        (ZORGTOESLAG, NaiveDate::from_ymd_opt(2026, 6, 1).unwrap()),
    ] {
        spel.kiezen(casus).unwrap();
        let vormen = spel.vormen(d).unwrap();
        for s in vormen["invulhulpen"][0]["schermen"].as_array().unwrap() {
            if s["artikel"].is_null() {
                continue;
            }
            let gebonden = s["koppelingen"].as_object().cloned().unwrap_or_default();
            let velden = s["velden"].as_array().into_iter().flatten();
            for v in velden.chain(s["uitvoer"].as_array().into_iter().flatten()) {
                let naam = v["naam"].as_str().unwrap();
                match v["type"].as_str() {
                    Some("amount") if vormen["veldvorm"][naam] != "euro" => {
                        uit.push(format!("{casus}: {naam} without format: euro"));
                    }
                    Some("boolean")
                        if v.get("mag_leeg").is_some()
                            && !gebonden.contains_key(naam)
                            && vormen["teksten"][naam]["widget"].is_null() =>
                    {
                        uit.push(format!("{casus}: {naam} without widget"));
                    }
                    _ => {}
                }
            }
        }
    }
    uit
}

#[test]
fn every_invulhulp_shows_amounts_in_euros_and_chooses_how_it_asks_a_yes_or_no() {
    let uit = zonder_euro_of_widget();
    assert!(uit.is_empty(), "{uit:#?}");
}

#[test]
fn euros_on_a_field_the_law_does_not_count_in_eurocent_are_refused() {
    // `aantal_uren` is a number of hours: there is no eurocent to show in euros.
    let (_, stand) = laden_met(|spec| {
        spec.replacen(
            "      - name: aantal_uren\n",
            "      - name: aantal_uren\n        format: euro\n",
            1,
        )
    });
    assert!(
        stand
            .fouten
            .iter()
            .any(|f| f.contains("'aantal_uren' has `format: euro`")
                && f.contains("`unit: eurocent`")),
        "{:?}",
        stand.fouten
    );
}

#[test]
fn euros_on_a_name_no_screen_shows_are_refused() {
    // A misspelt name would otherwise convert nothing, without a word.
    let (_, stand) = laden_met(|spec| {
        spec.replacen(
            "    fields:\n",
            "    fields:\n      - name: aantal_urne\n        format: euro\n",
            1,
        )
    });
    assert!(
        stand.fouten.iter().any(|f| f.contains(
            "'aantal_urne' (`format: euro`): no article screen of an invulhulp shows such a field"
        )),
        "{:?}",
        stand.fouten
    );
}

#[test]
fn a_text_that_names_a_value_of_the_law_gets_that_value_with_its_unit() {
    let (alle, stand) = laden(None);
    assert!(stand.fouten.is_empty(), "{stand:?}");
    let mut spel = Spel::met_bronnen(alle, vec![stand]);
    spel.kiezen(ZORGTOESLAG).unwrap();
    let vormen = spel
        .vormen(NaiveDate::from_ymd_opt(2026, 6, 1).unwrap())
        .unwrap();
    // The label of the question on the capital names the limits of article 3;
    // the screen writes an amount in eurocent in euros, as for a field.
    assert_eq!(
        vormen["wetswaarden"]["wet_op_de_zorgtoeslag#3#vermogensgrens_verzekerde"],
        json!({"waarde": 14_189_600, "eenheid": "eurocent"})
    );
    assert_eq!(
        vormen["wetswaarden"]["wet_op_de_zorgtoeslag#3#vermogensgrens_gezamenlijk"]["waarde"],
        json!(17_942_900)
    );
}

#[test]
fn a_text_that_names_a_value_the_law_does_not_define_is_refused() {
    let (_, stand) = laden_met(|spec| {
        spec.replacen(
            "label: Hoeveel uur besteden uw werknemers er naar verwachting aan?",
            "label: Meer dan {wet_vermindering_afdracht_loonbelasting_en_premie_voor_de_volksverzekeringen#23#geen_grens} uur?",
            1,
        )
    });
    assert!(
        stand.fouten.iter().any(|f| f.contains(
            "the UI spec names {wet_vermindering_afdracht_loonbelasting_en_premie_voor_de_volksverzekeringen#23#geen_grens}: \
             wet_vermindering_afdracht_loonbelasting_en_premie_voor_de_volksverzekeringen#23 defines no 'geen_grens'"
        )),
        "{:?}",
        stand.fouten
    );
}
