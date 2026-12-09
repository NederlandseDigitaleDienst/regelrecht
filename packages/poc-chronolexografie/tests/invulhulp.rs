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
            datum_afgifte: {{from: {CRITERIA}#bestaat_niet}}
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
