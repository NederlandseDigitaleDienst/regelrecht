//! The game as the app plays it, one step at a time, on the repository's
//! corpus. In the browser the same steps run behind wasm-bindgen
//! (`src/wasm.rs`), one game per tab.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use chrono::NaiveDate;
use regelrecht_poc_chronolexografie::bundel::van_schijf;
use regelrecht_poc_chronolexografie::kern::Recording;
use regelrecht_poc_chronolexografie::spel::{Fout, Spel};
use serde_json::{Map, Value, json};

mod common;
use common::{Awb, indiening_van, repo};

fn spel() -> Spel {
    Spel::new(van_schijf(&repo()).unwrap())
}

/// A game with the case `id` chosen.
fn spel_met(id: &str) -> Spel {
    let mut spel = spel();
    spel.kiezen(id).unwrap();
    spel
}

fn dag(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

fn map(v: &Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

fn soorten(k: &Value) -> Vec<String> {
    k["grammen"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["kind"].as_str().unwrap().to_string())
        .collect()
}

/// The GGD examines `bsn` on `onderzocht` and records its advice, which
/// finds a long-term walking limitation or none.
fn advies(spel: &mut Spel, bsn: &str, onderzocht: &str, loopbeperking: bool) {
    let fact =
        "beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#5#geneeskundig_advies_uitgebracht";
    let mut fields = findings(onderzocht);
    fields.insert("bsn_aanvrager".into(), json!(bsn));
    fields.insert("langdurige_loopbeperking".into(), json!(loopbeperking));
    let recording = Recording::of(fact, &fields).by(Some("ggd_wilgendaal"));
    spel.record(recording, dag(onderzocht)).unwrap();
}

/// The BSN of the example application of `casus`.
fn voorbeeld_bsn(casus: &Value) -> &str {
    common::voorbeeld(casus, "aanvraag")["bsn_aanvrager"]
        .as_str()
        .unwrap()
}

/// The college orders the card the decision `besluit` granted on `datum`,
/// and hands it out the same day, with the judgments of art. 2 lid 2 of the
/// Regeling all false. Article 5 of the policy on issued cards says both can
/// follow the grant (`procedure_transitions`); neither is required. The
/// ordering is an act BESTELLING that refers to the decision, the handing
/// out an act AFGIFTE (BABW art. 51, RFC-062) that refers to the ordering.
/// The applicant and the date of the application come from the row of the
/// reduction of open procedures, as a work view would show them.
fn uitreiken(spel: &mut Spel, besluit: &str, datum: &str) -> Value {
    bestellen(spel, besluit, datum);
    let rij = open_procedure(spel, TO_ISSUE, besluit, datum).unwrap();
    afgeven(spel, &rij, datum)
}

/// The college records that it ordered the card the decision `besluit`
/// granted.
fn bestellen(spel: &mut Spel, besluit: &str, datum: &str) -> Value {
    let geen = Map::new();
    let recording = Recording::of(ORDERED, &geen)
        .by(Some("gemeente_wilgendaal"))
        .referring_to(Some(besluit));
    spel.record(recording, dag(datum)).unwrap()
}

/// The college records that it handed out the ordered card of the open
/// procedure `rij` (a row of [`TO_ISSUE`]).
fn afgeven(spel: &mut Spel, rij: &Value, datum: &str) -> Value {
    // The applicant and the date of the application come from the decision
    // the order refers to: article 2 of the regeling reads them down the
    // chain (`$act.refers_to.refers_to`).
    let velden = map(&json!({
        "geneeskundig_onderzoek_achterwege_gelaten": false,
        "bekend_dat_aanvrager_nog_steeds_voldoet": false,
        "keurende_instantie_oordeelt_dat_aanvrager_nog_steeds_voldoet": false,
    }));
    let recording = Recording::of(HANDED_OUT, &velden)
        .by(Some("gemeente_wilgendaal"))
        .referring_to(rij["bestelling"].as_str());
    spel.record(recording, dag(datum)).unwrap()
}

/// The answer `answer` of the municipality's cell to `parameters` on
/// `datum`, asked of the game as it stands (`Cell::give_answer`); null when
/// the cell is silent.
fn cel_antwoord(spel: &mut Spel, answer: &str, parameters: Value, datum: &str) -> Value {
    let bewaard = spel.bewaren().unwrap();
    let casussen = van_schijf(&repo()).unwrap();
    let corpus = casussen
        .iter()
        .find(|c| c.casus.id == "gehandicaptenparkeerkaart")
        .unwrap();
    let kronieken = serde_json::from_value(bewaard["kronieken"].clone()).unwrap();
    let cellen = corpus.herstellen(kronieken).unwrap();
    let parameters = serde_json::from_value(parameters).unwrap();
    cellen
        .eigen
        .give_answer(corpus.service().unwrap(), answer, &parameters, dag(datum))
        .unwrap()
        .map_or(Value::Null, |gegeven| gegeven.value.into())
}

/// The open procedures of `answer` on `datum`, from the reduction
/// `reductie_openstaande_gehandicaptenparkeerkaarten`: one row per decision.
fn open_procedures(spel: &mut Spel, answer: &str, datum: &str) -> Vec<Value> {
    cel_antwoord(spel, answer, json!({}), datum)
        .as_array()
        .expect("the answer is a list")
        .clone()
}

/// The row of the decision `besluit` among the open procedures of `answer`.
fn open_procedure(spel: &mut Spel, answer: &str, besluit: &str, datum: &str) -> Option<Value> {
    open_procedures(spel, answer, datum)
        .into_iter()
        .find(|rij| rij["id"] == json!(besluit))
}

#[test]
fn the_forms_come_from_the_chosen_case() {
    let mut spel = spel_met("vakantieverlof");
    let vormen = spel.vormen(dag("2026-10-14")).unwrap();
    assert_eq!(
        vormen["indieningen"]["leerplichtwet_1969#13a"]["basis"],
        json!("leerplichtwet_1969#13a")
    );
}

#[test]
fn a_refusal_gives_the_reason_and_reset_starts_from_the_school() {
    let mut spel = spel_met("vakantieverlof");
    let e = spel
        .aanvragen(
            &map(&json!({ "bestemming": "Lissabon" })),
            dag("2026-10-13"),
        )
        .unwrap_err();
    assert!(matches!(e, Fout::Cel(_)));
    assert!(e.to_string().contains("bestemming"), "{e}");

    spel.aanvragen(
        &map(&json!({ "bsn_jongere": "999990019" })),
        dag("2026-10-13"),
    )
    .unwrap();
    // The school's vestiging, and the application.
    assert_eq!(soorten(&spel.kroniek().unwrap()), ["VESTIGING", "AANVRAAG"]);
    // The log has the application on top; it is no decision.
    let logboek = spel.logboek().unwrap();
    let handelingen = logboek["handelingen"].as_array().unwrap();
    assert_eq!(handelingen.len(), 2);
    assert_eq!(handelingen[0]["gram"]["kind"], json!("AANVRAAG"));
    assert!(handelingen[0]["waarom"].is_null());
    // A reset starts from what the school recorded before the scenarios.
    let terug = spel.reset().unwrap();
    let vooraf = ["VESTIGING"];
    assert_eq!(soorten(&terug), vooraf);
    assert_eq!(soorten(&spel.kroniek().unwrap()), vooraf);
}

#[test]
fn without_a_chosen_case_a_step_is_refused_and_choosing_one_starts_its_cell() {
    let mut spel = spel();
    let lijst = spel.casussen().unwrap();
    assert!(lijst["gekozen"].is_null());
    let ids: Vec<&str> = lijst["casussen"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "bedrijfsparkeervergunning",
            "gehandicaptenparkeerkaart",
            "vakantieverlof"
        ]
    );

    for e in [spel.kroniek().unwrap_err(), spel.casus().unwrap_err()] {
        assert!(matches!(e, Fout::GeenCasus));
        assert!(e.to_string().contains("no case is chosen"), "{e}");
    }
    assert!(matches!(
        spel.kiezen("x").unwrap_err(),
        Fout::OnbekendeCasus(_)
    ));

    // Choosing a case gives what follows for it from the law.
    let casus = spel.kiezen("vakantieverlof").unwrap();
    assert_eq!(casus["besluit"], json!("leerplichtwet_1969#13a"));
    assert_eq!(
        indiening_van(&casus, "BEZWAAR")["besluit"],
        json!("algemene_wet_bestuursrecht#7:11")
    );
    assert_eq!(casus["rol"], json!("het hoofd"));
    assert_eq!(spel.casussen().unwrap()["gekozen"], json!("vakantieverlof"));
}

#[test]
fn two_games_are_apart_and_a_reset_touches_only_its_own() {
    // Two visitors, each with a game of their own: what one records and
    // resets stays out of the other's chronicle.
    let mut verlof = spel_met("vakantieverlof");
    let mut kaart = spel_met("gehandicaptenparkeerkaart");
    let mut tweede_verlof = spel_met("vakantieverlof");

    verlof
        .aanvragen(
            &map(&json!({ "bsn_jongere": "999990019" })),
            dag("2026-10-13"),
        )
        .unwrap();
    let casus = kaart.casus().unwrap();
    kaart
        .aanvragen(
            &map(common::voorbeeld(&casus, "aanvraag")),
            dag("2026-10-20"),
        )
        .unwrap();
    tweede_verlof
        .aanvragen(
            &map(&json!({ "bsn_jongere": "999990019" })),
            dag("2026-10-13"),
        )
        .unwrap();

    verlof.reset().unwrap();
    assert_eq!(soorten(&verlof.kroniek().unwrap()), ["VESTIGING"]);
    assert_eq!(
        soorten(&tweede_verlof.kroniek().unwrap()),
        ["VESTIGING", "AANVRAAG"]
    );
    assert_eq!(soorten(&kaart.kroniek().unwrap()), ["AANVRAAG"]);
}

#[test]
fn a_saved_game_plays_on_where_it_was() {
    let mut spel = spel_met("gehandicaptenparkeerkaart");
    let casus = spel.casus().unwrap();
    advies(&mut spel, voorbeeld_bsn(&casus), "2026-10-16", true);
    let aanvraag = spel
        .aanvragen(
            &map(common::voorbeeld(&casus, "aanvraag")),
            dag("2026-10-20"),
        )
        .unwrap();
    let bewaard = spel.bewaren().unwrap();
    assert_eq!(bewaard["casus"], json!("gehandicaptenparkeerkaart"));

    // A new tab, or the same one after a reload.
    let mut terug = self::spel();
    let hersteld = terug.herstellen(bewaard.clone()).unwrap();
    assert_eq!(hersteld["id"], json!("gehandicaptenparkeerkaart"));
    assert_eq!(terug.kroniek().unwrap(), spel.kroniek().unwrap());
    // And it plays on: the application is decided in the restored game.
    let besluit = terug
        .besluiten(
            aanvraag["id"].as_str().unwrap(),
            &map(common::voorbeeld(&casus, "bevindingen")),
            dag("2026-10-20"),
        )
        .unwrap();
    assert_eq!(
        besluit["besluit"]["outputs"][casus["uitkomst"].as_str().unwrap()],
        json!(true)
    );

    // A saved game the cell does not take back is an error, and the game
    // stays as it was.
    let mut kapot = bewaard.clone();
    kapot["kronieken"][0][0]["recording_actor"] = json!("iemand_anders");
    let e = terug.herstellen(kapot).unwrap_err();
    assert!(e.to_string().contains("was recorded by"), "{e}");
    // The application, the decision and its announcement. Ordering the card
    // is possible now, not done by itself (the policy on issued cards, art.
    // 5). The advice is in the GGD's chronicle only.
    assert_eq!(soorten(&terug.kroniek().unwrap()).len(), 3);
    let mut te_weinig = bewaard;
    te_weinig["kronieken"] = json!([[]]);
    assert!(terug.herstellen(te_weinig).is_err());
    assert!(terug.herstellen(json!({ "casus": 1 })).is_err());
}

#[test]
fn the_appeal_from_the_objection_to_the_decision_taken_again() {
    // The vakantieverlof scenario with the court, as the app plays it, on
    // the case's own example values.
    let mut spel = spel_met("vakantieverlof");
    let casus = spel.casus().unwrap();
    let beroep = indiening_van(&casus, "BEROEP");
    assert_eq!(beroep["artikel"], json!("algemene_wet_bestuursrecht#8:70"));
    assert_eq!(
        beroep["ontvangst"],
        json!("algemene_wet_bestuursrecht#8:79#TOEZENDING")
    );
    assert_eq!(beroep["cel"], json!("rechtbank_wilgendaal"));
    assert_eq!(beroep["cel_naam"], json!("Rechtbank Wilgendaal"));
    let aanvraag = spel
        .aanvragen(
            &map(common::voorbeeld(&casus, "aanvraag")),
            dag("2026-10-14"),
        )
        .unwrap();
    let besluit = spel
        .besluiten(
            aanvraag["id"].as_str().unwrap(),
            &map(&json!({ "specifieke_aard_beroep_ouder": false })),
            dag("2026-10-14"),
        )
        .unwrap();
    let mut bezwaar = common::voorbeeld(&casus, "bezwaar").clone();
    bezwaar["dagtekening_bezwaar_of_beroepschrift"] = json!("2026-11-01");
    let bezwaar = spel
        .bezwaren(
            besluit["besluit"]["id"].as_str().unwrap(),
            &map(&bezwaar),
            dag("2026-11-01"),
        )
        .unwrap();
    let ongegrond = spel
        .beslissen_op_bezwaar(
            bezwaar["id"].as_str().unwrap(),
            &common::ontvankelijk(&Map::new()),
            dag("2026-11-15"),
        )
        .unwrap();
    let mut beroep = common::voorbeeld(&casus, "beroep").clone();
    beroep["dagtekening_bezwaar_of_beroepschrift"] = json!("2026-12-01");
    let beroep = spel
        .beroep_instellen(
            ongegrond["beslissing"]["id"].as_str().unwrap(),
            &map(&beroep),
            dag("2026-12-01"),
        )
        .unwrap();
    let beroep = beroep["id"].as_str().unwrap();
    let bevindingen = map(common::voorbeeld(&casus, "uitspraak"));
    // The preview of a judgment is that judgment, and records nothing.
    let voorlopig = spel
        .voorvertoning_uitspraak(beroep, &bevindingen, dag("2027-01-11"))
        .unwrap();
    let gedaan = spel
        .uitspraak_doen(beroep, &bevindingen, dag("2027-01-11"))
        .unwrap();
    assert_eq!(
        voorlopig["voorlopig"]["uitspraak"]["outputs"],
        gedaan["uitspraak"]["outputs"]
    );
    let uitspraak = gedaan["uitspraak"]["id"].as_str().unwrap().to_string();
    spel.waarom_uitspraak(&uitspraak).unwrap();
    let ontvangst = spel.toezenden(&uitspraak, dag("2027-01-11")).unwrap();
    let ontvangst = ontvangst["id"].as_str().unwrap().to_string();
    let toets = spel
        .heroverweging_na_uitspraak(&ontvangst, &common::ontvankelijk(&Map::new()))
        .unwrap();
    assert_eq!(toets["bezwaar"], bezwaar["id"]);
    let bevindingen = map(&json!({ "specifieke_aard_beroep_ouder": true }));
    let voorlopig = spel
        .voorvertoning_na_uitspraak(
            &ontvangst,
            &common::ontvankelijk(&bevindingen),
            dag("2027-01-18"),
        )
        .unwrap();
    assert_eq!(
        voorlopig["voorlopig"]["nieuw_besluit"]["outputs"]["verlof_verleend"],
        json!(true)
    );
    let opnieuw = spel
        .opnieuw_beslissen_op_bezwaar(
            &ontvangst,
            &common::ontvankelijk(&bevindingen),
            dag("2027-01-18"),
        )
        .unwrap();
    assert_eq!(
        opnieuw["nieuw_besluit"]["outputs"]["verlof_verleend"],
        json!(true)
    );

    // Both chronicles: the court's is that of another cell of the case. A
    // reset empties it too.
    let kroniek = spel.kroniek().unwrap();
    // The school's twelve: each decision with its announcement, and the
    // grant taken again in the refusal's place as a decision of its own.
    assert_eq!(kroniek["grammen"].as_array().unwrap().len(), 12);
    let rechter = &kroniek["andere"][0];
    assert_eq!(rechter["cel"], json!("rechtbank_wilgendaal"));
    assert_eq!(rechter["cel_naam"], json!("Rechtbank Wilgendaal"));
    assert_eq!(soorten(rechter), ["BEROEP", "UITSPRAAK", "TOEZENDING"]);
    spel.reset().unwrap();
    assert_eq!(spel.kroniek().unwrap()["andere"][0]["grammen"], json!([]));

    // A judgment the court did not give is not sent.
    let e = spel.toezenden(&uitspraak, dag("2027-01-20")).unwrap_err();
    assert!(matches!(e, Fout::Cel(_)), "{e}");
}

#[test]
fn parkeerkaart_a_second_card_next_to_a_valid_one() {
    // Scenario 3 of the parkeerkaart, as the app plays it: the case's own
    // example values, two applications and two decisions.
    let mut spel = spel_met("gehandicaptenparkeerkaart");
    let casus = spel.casus().unwrap();
    assert_eq!(
        casus["rol"],
        json!("het college van burgemeester en wethouders")
    );
    // The other cells the case takes along (RFC-048), from the case file,
    // the court among them (RFC-053).
    let andere: Vec<&str> = casus["andere_cellen"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["cel"].as_str().unwrap())
        .collect();
    assert_eq!(andere, ["ggd_wilgendaal", "rechtbank_wilgendaal"]);
    assert_eq!(
        indiening_van(&casus, "BEROEP")["cel"],
        json!("rechtbank_wilgendaal")
    );
    let aanvraag = map(common::voorbeeld(&casus, "aanvraag"));
    let bevindingen = map(common::voorbeeld(&casus, "bevindingen"));
    let uitkomst = casus["uitkomst"].as_str().unwrap().to_string();

    advies(&mut spel, voorbeeld_bsn(&casus), "2026-10-16", true);
    let mut besluiten = Vec::new();
    for datum in ["2026-10-20", "2027-03-01"] {
        let gram = spel.aanvragen(&aanvraag, dag(datum)).unwrap();
        let besluit = spel
            .besluiten(gram["id"].as_str().unwrap(), &bevindingen, dag(datum))
            .unwrap();
        // The first card is handed out the day it is granted; from then on
        // it is valid (BABW art. 51).
        if besluiten.is_empty() {
            uitreiken(&mut spel, besluit["besluit"]["id"].as_str().unwrap(), datum);
        }
        besluiten.push(besluit);
    }
    assert_eq!(besluiten[0]["besluit"]["outputs"][&uitkomst], json!(true));
    assert_eq!(besluiten[1]["besluit"]["outputs"][&uitkomst], json!(false));
    let antwoord = besluiten[1]["waarom"]["antwoorden"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["begrip"] == json!("aanvrager_heeft_geldige_gehandicaptenparkeerkaart"))
        .unwrap();
    assert_eq!(antwoord["waarde"], json!(true));

    let id = besluiten[1]["besluit"]["id"].as_str().unwrap();
    let hoe = spel
        .hoe_beantwoord(id, "aanvrager_heeft_geldige_gehandicaptenparkeerkaart")
        .unwrap();
    let eerste = besluiten[0]["besluit"]["id"].as_str().unwrap();
    assert!(
        hoe["antwoorden"][0]["spoor"]
            .as_str()
            .unwrap()
            .contains(eerste)
    );
}

#[test]
fn the_preview_answers_a_refusal_as_a_state_and_records_nothing() {
    // The app asks for a preview after every change to a finding, also
    // while a finding is still wrong: the cell's refusal is then the
    // preview's answer, not an error. (For the example applicant the GGD's
    // advice fills every criterion, so no finding is missing.)
    let mut spel = spel_met("gehandicaptenparkeerkaart");
    let casus = spel.casus().unwrap();
    let datum = dag("2026-10-20");
    advies(&mut spel, voorbeeld_bsn(&casus), "2026-10-16", true);
    let aanvraag = spel
        .aanvragen(&map(common::voorbeeld(&casus, "aanvraag")), datum)
        .unwrap();
    let op = aanvraag["id"].as_str().unwrap();
    let voorlopig = spel
        .voorvertoning_besluit(op, &map(common::voorbeeld(&casus, "bevindingen")), datum)
        .unwrap();
    let uitkomst = casus["uitkomst"].as_str().unwrap();
    assert_eq!(
        voorlopig["voorlopig"]["besluit"]["outputs"][uitkomst],
        json!(true)
    );
    assert!(voorlopig["voorlopig"]["waarom"]["keten"].is_array());
    assert_eq!(voorlopig["stil"], json!([]));

    // A finding of the wrong type: the cell refuses it. Without an advice
    // the policy asks the college the criteria (art. 6 lid 2), so an
    // applicant the GGD did not examine is asked one.
    let mut zonder_advies = map(common::voorbeeld(&casus, "aanvraag"));
    zonder_advies.insert("bsn_aanvrager".into(), json!("999990032"));
    let zonder_advies = spel.aanvragen(&zonder_advies, datum).unwrap();
    let geweigerd = spel
        .voorvertoning_besluit(
            zonder_advies["id"].as_str().unwrap(),
            &map(&json!({
                "langdurige_loopbeperking_volgens_college": "ja",
                "continu_afhankelijk_van_hulp_bestuurder_volgens_college": false,
                "permanent_rolstoelgebonden_volgens_college": false,
                "ernstige_beperkingen_andere_dan_loopbeperkingen_volgens_college": false,
            })),
            datum,
        )
        .unwrap();
    assert!(
        geweigerd["geweigerd"].as_str().unwrap().contains("refused"),
        "{geweigerd}"
    );
    assert!(geweigerd.get("voorlopig").is_none());

    let kroniek = spel.kroniek().unwrap();
    // The applications; the advice is in the GGD's own chronicle, and in no
    // other.
    assert_eq!(soorten(&kroniek), ["AANVRAAG", "AANVRAAG"]);
    let ggd = &kroniek["andere"][0];
    assert_eq!(ggd["cel"], json!("ggd_wilgendaal"));
    assert_eq!(ggd["grammen"][0]["kind"], json!("EXECUTOGRAM"));
}

#[test]
fn the_ggd_records_an_examination_and_the_card_follows() {
    // Scenario "zonder onderzoek", continued: before the GGD records its
    // advice the preview grants nothing; with it the college issues the
    // card (RFC-048).
    let mut spel = spel_met("gehandicaptenparkeerkaart");
    let casus = spel.casus().unwrap();
    let mut aanvraag = map(common::voorbeeld(&casus, "aanvraag"));
    aanvraag.insert("bsn_aanvrager".into(), json!("999990032"));
    let bevindingen = map(common::voorbeeld(&casus, "bevindingen"));
    let ingediend = spel.aanvragen(&aanvraag, dag("2026-10-13")).unwrap();
    let op = ingediend["id"].as_str().unwrap().to_string();
    let voorlopig = spel
        .voorvertoning_besluit(&op, &Map::new(), dag("2026-10-20"))
        .unwrap();
    // The corpus BABW asks the criteria before whether the card may be
    // given (art. 49, with art. 2 of the Regeling last), and without an
    // advice the policy leaves them to the college (art. 6 lid 2). So the
    // preview asks the college a criterion and has no outcome yet.
    assert!(voorlopig.get("voorlopig").is_none(), "{voorlopig}");
    let stil = voorlopig["stil"].as_array().unwrap();
    assert!(!stil.is_empty());
    for veld in stil {
        assert_eq!(
            veld["basis"],
            json!("beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#6"),
            "{veld}"
        );
    }

    let vormen = spel.vormen(dag("2026-10-16")).unwrap();
    let ggd = &vormen["andere_cellen"][0];
    assert_eq!(ggd["cel"], json!("ggd_wilgendaal"));
    // The GGD records its advice (the municipality's fictitious policy, art.
    // 5), which also proves the examination. The application requested it
    // (art. 9), so it is open work of the GGD.
    let feit =
        "beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#5#geneeskundig_advies_uitgebracht";
    let feiten: Vec<&Value> = ggd["open_work"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| &h["feit"])
        .collect();
    assert!(feiten.contains(&&json!(feit)), "{feiten:?}");
    let fields = map(&json!({
        "bsn_aanvrager": "999990032",
        "datum_onderzoek": "2026-10-16",
        "langdurige_loopbeperking": true,
        "continu_afhankelijk_van_hulp_bestuurder": false,
        "permanent_rolstoelgebonden": false,
        "ernstige_beperkingen_andere_dan_loopbeperkingen": false,
    }));
    let recording = Recording::of(feit, &fields).by(Some("ggd_wilgendaal"));
    spel.record(recording, dag("2026-10-16")).unwrap();
    let genomen = spel
        .besluiten(&op, &bevindingen, dag("2026-10-20"))
        .unwrap();
    assert_eq!(
        genomen["besluit"]["outputs"]["gehandicaptenparkeerkaart_verstrekt"],
        json!(true)
    );
}

#[test]
fn parkeerkaart_a_card_granted_on_objection_is_ordered_and_issued() {
    // The refusal is revoked on objection and a grant takes its place (Awb
    // 7:11, second paragraph). The cell records that grant as a decision of
    // its own under BABW article 49, so article 5 of the policy on issued
    // cards lets the card be ordered and handed out after it, as after any
    // grant; the reduction of open procedures lists it. Announced with the
    // decision on the objection (Awb 7:12), ordered and handed out, the card
    // is valid, and a second application is refused.
    const BSN: &str = "999990068";
    let mut spel = spel_met("gehandicaptenparkeerkaart");
    let casus = spel.casus().unwrap();
    let uitkomst = casus["uitkomst"].as_str().unwrap().to_string();
    let mut aanvraag = map(common::voorbeeld(&casus, "aanvraag"));
    aanvraag.insert("bsn_aanvrager".into(), json!(BSN));
    let bevindingen = map(common::voorbeeld(&casus, "bevindingen"));

    let eerste = spel.aanvragen(&aanvraag, dag("2026-10-13")).unwrap();
    // The advice finds no criterion, so the card is refused.
    advies(&mut spel, BSN, "2026-10-16", false);
    let geweigerd = spel
        .besluiten(
            eerste["id"].as_str().unwrap(),
            &bevindingen,
            dag("2026-10-20"),
        )
        .unwrap();
    assert_eq!(geweigerd["besluit"]["outputs"][&uitkomst], json!(false));

    let mut bezwaar = common::voorbeeld(&casus, "bezwaar").clone();
    bezwaar["dagtekening_bezwaar_of_beroepschrift"] = json!("2026-11-01");
    let bezwaar = spel
        .bezwaren(
            geweigerd["besluit"]["id"].as_str().unwrap(),
            &map(&bezwaar),
            dag("2026-11-01"),
        )
        .unwrap();
    advies(&mut spel, BSN, "2026-11-10", true);
    let gegrond = spel
        .beslissen_op_bezwaar(
            bezwaar["id"].as_str().unwrap(),
            &common::ontvankelijk(&Map::new()),
            dag("2026-11-20"),
        )
        .unwrap();
    assert_eq!(
        gegrond["beslissing"]["outputs"]["bestreden_besluit_herroepen"],
        json!(true)
    );
    let beslissing = gegrond["beslissing"]["id"].as_str().unwrap();
    let grammen = spel.kroniek().unwrap()["grammen"].clone();
    let verstrekking = grammen
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["refers_to"] == json!(beslissing) && g["kind"] == json!("BESLUIT"))
        .unwrap()
        .clone();
    assert_eq!(verstrekking["basis"], geweigerd["besluit"]["basis"]);
    assert_eq!(verstrekking["outputs"][&uitkomst], json!(true));
    let verstrekking = verstrekking["id"].as_str().unwrap();
    // Announced together with the decision on the objection.
    assert!(
        grammen.as_array().unwrap().iter().any(|g| {
            g["refers_to"] == json!(verstrekking) && g["kind"] == json!("BEKENDMAKING")
        })
    );
    // The grant is open to be ordered; the refusal it replaced never was,
    // and nothing ordered the card by itself.
    assert!(records_fact(&mut spel, ORDERED).is_none());
    let te_bestellen: Vec<Value> = open_procedures(&mut spel, TO_ORDER, "2026-11-20")
        .iter()
        .map(|rij| rij["id"].clone())
        .collect();
    assert_eq!(te_bestellen, [json!(verstrekking)]);
    uitreiken(&mut spel, verstrekking, "2026-11-25");

    let tweede = spel.aanvragen(&aanvraag, dag("2027-03-01")).unwrap();
    let besluit = spel
        .besluiten(
            tweede["id"].as_str().unwrap(),
            &bevindingen,
            dag("2027-03-01"),
        )
        .unwrap();
    assert_eq!(besluit["besluit"]["outputs"][&uitkomst], json!(false));
}

#[test]
fn parkeerkaart_the_ggd_examines_after_the_application_and_the_card_follows() {
    // The first demo scenario, in the order of the law: the application,
    // then the examination and the advice of the GGD (Regeling art. 2 and 3),
    // then the decision.
    const BSN: &str = "999990032";
    let mut spel = spel_met("gehandicaptenparkeerkaart");
    let casus = spel.casus().unwrap();
    let mut aanvraag = map(common::voorbeeld(&casus, "aanvraag"));
    aanvraag.insert("bsn_aanvrager".into(), json!(BSN));
    let bevindingen = map(common::voorbeeld(&casus, "bevindingen"));
    let uitkomst = casus["uitkomst"].as_str().unwrap().to_string();

    let ingediend = spel.aanvragen(&aanvraag, dag("2026-10-13")).unwrap();
    advies(&mut spel, BSN, "2026-10-16", true);
    let besluit = spel
        .besluiten(
            ingediend["id"].as_str().unwrap(),
            &bevindingen,
            dag("2026-10-20"),
        )
        .unwrap();
    assert_eq!(besluit["besluit"]["outputs"][&uitkomst], json!(true));
    // The decision and its announcement are in the municipality's
    // chronicle, after the application. Nothing orders the card by itself:
    // the policy on issued cards (art. 5) says only that it can be ordered.
    // The advice stays in the GGD's chronicle: the decision asked the GGD's
    // cell for it.
    let kroniek = spel.kroniek().unwrap();
    assert_eq!(soorten(&kroniek), ["AANVRAAG", "BESLUIT", "BEKENDMAKING"]);
}

/// The answer of the cell's sphere to `begrip` in the reasons of `besluit`.
fn antwoord<'a>(besluit: &'a Value, begrip: &str) -> &'a Value {
    &besluit["waarom"]["antwoorden"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["begrip"] == json!(begrip))
        .expect(begrip)["waarde"]
}

/// Apply for a permit for the company `kvk` with the case's example values,
/// on `datum`, and decide on `beslist`.
fn bedrijf_vraagt(spel: &mut Spel, kvk: &str, kenteken: &str, datum: &str, beslist: &str) -> Value {
    bedrijf_vraagt_met(spel, kvk, kenteken, datum, beslist, &Map::new())
}

/// The college's judgement under the hardship clause (article 6 of the
/// fictitious ordinance), which the decision asks only at the maximum.
const HARDHEID: &str = "toepassing_leidt_tot_onaanvaardbare_gevolgen";

/// The college's findings with its judgement under the hardship clause.
fn hardheid(oordeel: bool) -> Map<String, Value> {
    map(&json!({ HARDHEID: oordeel }))
}

/// As [`bedrijf_vraagt`], with the college's `bevindingen`.
fn bedrijf_vraagt_met(
    spel: &mut Spel,
    kvk: &str,
    kenteken: &str,
    datum: &str,
    beslist: &str,
    bevindingen: &Map<String, Value>,
) -> Value {
    let casus = spel.casus().unwrap();
    let mut aanvraag = map(common::voorbeeld(&casus, "aanvraag"));
    aanvraag.insert("kvk_nummer".into(), json!(kvk));
    aanvraag.insert("kenteken".into(), json!(kenteken));
    aanvraag.insert("dagtekening".into(), json!(datum));
    let ingediend = spel.aanvragen(&aanvraag, dag(datum)).unwrap();
    spel.besluiten(ingediend["id"].as_str().unwrap(), bevindingen, dag(beslist))
        .unwrap()
}

#[test]
fn bedrijfsparkeervergunning_a_company_in_the_city_centre_gets_a_permit() {
    // The first scenario: the example values, a company the Chamber of
    // Commerce registered in the city centre, and a decision a week later.
    let mut spel = spel_met("bedrijfsparkeervergunning");
    let casus = spel.casus().unwrap();
    assert_eq!(
        casus["rol"],
        json!("het college van burgemeester en wethouders")
    );
    assert_eq!(
        indiening_van(&casus, "BEROEP")["cel"],
        json!("rechtbank_wilgendaal")
    );
    let besluit = bedrijf_vraagt(
        &mut spel,
        "99990011",
        "ZZ-001-Z",
        "2026-10-13",
        "2026-10-20",
    );
    let uit = &besluit["besluit"]["outputs"];
    assert_eq!(
        uit["bedrijfsparkeervergunning_verleend"],
        json!(true),
        "{besluit}"
    );
    assert_eq!(uit["vergunning_geldig_tot"], json!("2027-10-19"));
    assert_eq!(
        antwoord(&besluit, "postcode_vestiging_volgens_handelsregister"),
        &json!("7711 AB")
    );
    assert_eq!(
        antwoord(&besluit, "aantal_geldige_bedrijfsparkeervergunningen"),
        &json!(0)
    );
    // The registration is in the Chamber's own chronicle (RFC-051 §2),
    // beside the others of its begin and the correction of one of them.
    let kroniek = spel.kroniek().unwrap();
    assert_eq!(soorten(&kroniek), ["AANVRAAG", "BESLUIT", "BEKENDMAKING"]);
    assert_eq!(kroniek["andere"][0]["cel"], json!("kamer_van_koophandel"));
    assert_eq!(
        soorten(&kroniek["andere"][0]),
        [
            "INSCHRIJVING",
            "INSCHRIJVING",
            "INSCHRIJVING",
            "INSCHRIJVING",
            "INSCHRIJVING",
            "CORRECTIE",
            "INSCHRIJVING",
            "INSCHRIJVING"
        ]
    );
}

const INSCHRIJVING: &str = "beleid_handelsregister_kamer_van_koophandel#1#INSCHRIJVING";

/// The Chamber of Commerce registers the establishment of `kvk` anew on
/// `datum`, under a trade name and a visiting address made up from them.
fn kvk_schrijft_in(spel: &mut Spel, kvk: &str, postcode: &str, personen: u32, datum: &str) {
    let fields = map(&json!({
        "kvk_nummer": kvk,
        "handelsnaam": format!("Bedrijf {kvk}"),
        "bezoekadres": format!("Singel 1, {postcode} Wilgendaal"),
        "postcode": postcode,
        "aantal_werkzame_personen": personen,
        "datum_inschrijving": datum,
    }));
    let recording = Recording::of(INSCHRIJVING, &fields).by(Some("kamer_van_koophandel"));
    spel.record(recording, dag(datum)).unwrap();
}

#[test]
fn bedrijfsparkeervergunning_the_maximum_in_the_ring_and_a_permit_on_objection() {
    // One person works at the company, so it gets one permit and a second is
    // refused. After the objection the Chamber registers two, the refusal is
    // revoked and a permit takes its place (Awb 7:11). At the third
    // application the municipality counts that permit and the first; the
    // revoked refusal does not count (the effect of Awb 7:11).
    const KVK: &str = "99990022";
    let mut spel = spel_met("bedrijfsparkeervergunning");
    let casus = spel.casus().unwrap();
    let uitkomst = casus["uitkomst"].as_str().unwrap().to_string();

    let eerste = bedrijf_vraagt(&mut spel, KVK, "ZZ-001-Z", "2026-10-13", "2026-10-20");
    assert_eq!(eerste["besluit"]["outputs"][&uitkomst], json!(true));
    let geweigerd = bedrijf_vraagt_met(
        &mut spel,
        KVK,
        "ZZ-002-Z",
        "2026-10-21",
        "2026-10-22",
        &hardheid(false),
    );
    assert_eq!(geweigerd["besluit"]["outputs"][&uitkomst], json!(false));
    assert_eq!(
        antwoord(
            &geweigerd,
            "aantal_werkzame_personen_volgens_handelsregister"
        ),
        &json!(1)
    );
    assert_eq!(
        antwoord(&geweigerd, "aantal_geldige_bedrijfsparkeervergunningen"),
        &json!(1)
    );

    let mut bezwaar = common::voorbeeld(&casus, "bezwaar").clone();
    bezwaar["dagtekening_bezwaar_of_beroepschrift"] = json!("2026-11-01");
    let bezwaar = spel
        .bezwaren(
            geweigerd["besluit"]["id"].as_str().unwrap(),
            &map(&bezwaar),
            dag("2026-11-01"),
        )
        .unwrap();
    kvk_schrijft_in(&mut spel, KVK, "7713 AA", 2, "2026-11-10");
    let gegrond = spel
        .beslissen_op_bezwaar(
            bezwaar["id"].as_str().unwrap(),
            &common::ontvankelijk(&Map::new()),
            dag("2026-11-20"),
        )
        .unwrap();
    assert_eq!(
        gegrond["beslissing"]["outputs"]["bestreden_besluit_herroepen"],
        json!(true),
        "{gegrond}"
    );
    let beslissing = gegrond["beslissing"]["id"].as_str().unwrap().to_string();

    let derde = bedrijf_vraagt_met(
        &mut spel,
        KVK,
        "ZZ-003-Z",
        "2026-12-01",
        "2026-12-01",
        &hardheid(false),
    );
    assert_eq!(derde["besluit"]["outputs"][&uitkomst], json!(false));
    assert_eq!(
        antwoord(&derde, "aantal_geldige_bedrijfsparkeervergunningen"),
        &json!(2)
    );
    let hoe = spel
        .hoe_beantwoord(
            derde["besluit"]["id"].as_str().unwrap(),
            "aantal_geldige_bedrijfsparkeervergunningen",
        )
        .unwrap();
    // The refusal does not count: the decision on the objection revokes it.
    // The decision it put in the refusal's place is a decision of its own,
    // an aggregate of its own that rests on the decision on the objection.
    // The first permit is an aggregate of its own. Each has its last valid
    // day.
    let spoor = hoe["antwoorden"][0]["spoor"].as_str().unwrap();
    let refusal = geweigerd["besluit"]["id"].as_str().unwrap();
    let eerste = eerste["besluit"]["id"].as_str().unwrap();
    let verlening = spel.kroniek().unwrap()["grammen"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["refers_to"] == json!(beslissing) && g["kind"] == json!("BESLUIT"))
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    for aggregaat in [refusal, eerste, verlening.as_str()] {
        assert!(
            spoor.contains(&format!("the aggregate of {aggregaat}")),
            "{aggregaat}: {spoor}"
        );
    }
    assert!(spoor.contains(&format!("{refusal}: revoked by")), "{spoor}");
    // Each aggregate holds its decision and the record it rests on: the
    // application for the first permit, the decision on the objection for
    // the permit in the refusal's place ($record.refers_to, schema
    // v0.8.17), so a suspension of that decision reaches it.
    assert!(
        spoor.contains(&format!("besluit_dat_verleent: null -> {eerste}")),
        "{spoor}"
    );
    assert!(
        spoor.contains(&format!("{verlening}: berust_op: null -> {beslissing}")),
        "{spoor}"
    );
}

#[test]
fn bedrijfsparkeervergunning_outside_the_area_and_after_the_move_inside() {
    // The scenario "Buiten het gebied, en na de verhuizing erin": the
    // Chamber answers with the registration that holds on the day of each
    // decision, and the old one stays in its chronicle.
    const KVK: &str = "99990033";
    let mut spel = spel_met("bedrijfsparkeervergunning");
    let buiten = bedrijf_vraagt(&mut spel, KVK, "ZZ-001-Z", "2026-10-13", "2026-10-20");
    let uit = &buiten["besluit"]["outputs"];
    assert_eq!(uit["bedrijfsparkeervergunning_verleend"], json!(false));
    assert_eq!(uit["vergunning_geldig_tot"], json!(null));
    assert_eq!(
        antwoord(&buiten, "postcode_vestiging_volgens_handelsregister"),
        &json!("7720 BC")
    );

    kvk_schrijft_in(&mut spel, KVK, "7711 AC", 3, "2026-11-01");
    let binnen = bedrijf_vraagt(&mut spel, KVK, "ZZ-001-Z", "2026-11-02", "2026-11-02");
    assert_eq!(
        binnen["besluit"]["outputs"]["bedrijfsparkeervergunning_verleend"],
        json!(true)
    );
    assert_eq!(
        antwoord(&binnen, "postcode_vestiging_volgens_handelsregister"),
        &json!("7711 AC")
    );
    let kvk = &spel.kroniek().unwrap()["andere"][0];
    assert_eq!(soorten(kvk).len(), 9);
}

#[test]
fn bedrijfsparkeervergunning_a_company_the_register_does_not_know_is_refused() {
    // Without a registration the Chamber is silent, so it does not appear
    // from the register that the company is established in an area.
    let mut spel = spel_met("bedrijfsparkeervergunning");
    let besluit = bedrijf_vraagt(
        &mut spel,
        "99990099",
        "ZZ-001-Z",
        "2026-10-13",
        "2026-10-20",
    );
    assert_eq!(
        besluit["besluit"]["outputs"]["bedrijfsparkeervergunning_verleend"],
        json!(false)
    );
}

#[test]
fn bedrijfsparkeervergunning_two_permits_in_the_city_centre_and_no_third() {
    // Article 3, first paragraph, of the fictitious implementing decision:
    // at most two in the city centre, whatever the number of people. Every
    // decision gets the college's judgement under the hardship clause; only
    // the third reaches the maximum and uses it, and an unasked finding
    // changes nothing.
    let mut spel = spel_met("bedrijfsparkeervergunning");
    let mut verleend = Vec::new();
    for (i, datum) in ["2026-10-13", "2026-10-14", "2026-10-15"]
        .iter()
        .enumerate()
    {
        let besluit = bedrijf_vraagt_met(
            &mut spel,
            "99990011",
            &format!("ZZ-00{}-Z", i + 1),
            datum,
            datum,
            &hardheid(false),
        );
        verleend.push(besluit["besluit"]["outputs"]["bedrijfsparkeervergunning_verleend"].clone());
    }
    assert_eq!(verleend, [json!(true), json!(true), json!(false)]);
}

/// The home care company in the city centre, which drives to its clients.
const THUISZORG: &str = "99990044";

/// The first steps of the scenario "Het maximum in de binnenstad, en de
/// hardheidsclausule na bezwaar": two permits, a third refused at the
/// maximum, and an objection that names the special circumstance. Gives
/// the refusal and the objection.
fn thuiszorg_tot_bezwaar(spel: &mut Spel) -> (Value, Value) {
    let casus = spel.casus().unwrap();
    let uitkomst = casus["uitkomst"].as_str().unwrap().to_string();
    for (kenteken, datum, beslist) in [
        ("ZZ-001-Z", "2026-10-13", "2026-10-20"),
        ("ZZ-002-Z", "2026-10-21", "2026-10-22"),
    ] {
        let besluit = bedrijf_vraagt(spel, THUISZORG, kenteken, datum, beslist);
        assert_eq!(
            besluit["besluit"]["outputs"][&uitkomst],
            json!(true),
            "{besluit}"
        );
        // Below the maximum the decision asks no judgement under the
        // hardship clause: the condition stops at the first true.
        assert!(
            besluit["besluit"]["fields"].get(HARDHEID).is_none(),
            "{besluit}"
        );
    }

    // The third application reaches the maximum. Only now the preview
    // shows that the decision asks the college's judgement.
    let mut aanvraag = map(common::voorbeeld(&casus, "aanvraag"));
    aanvraag.insert("kvk_nummer".into(), json!(THUISZORG));
    aanvraag.insert("kenteken".into(), json!("ZZ-003-Z"));
    aanvraag.insert("dagtekening".into(), json!("2026-10-23"));
    let derde = spel.aanvragen(&aanvraag, dag("2026-10-23")).unwrap();
    let derde = derde["id"].as_str().unwrap().to_string();
    let vooraf = spel
        .voorvertoning_besluit(&derde, &Map::new(), dag("2026-10-27"))
        .unwrap();
    let gevraagd: Vec<&str> = vooraf["stil"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["naam"].as_str().unwrap())
        .collect();
    assert_eq!(gevraagd, [HARDHEID], "{vooraf}");
    assert_eq!(
        vooraf["stil"][0]["basis"],
        json!("parkeerverordening_gemeente_wilgendaal#6")
    );
    let geweigerd = spel
        .besluiten(&derde, &hardheid(false), dag("2026-10-27"))
        .unwrap();
    assert_eq!(geweigerd["besluit"]["outputs"][&uitkomst], json!(false));
    assert_eq!(
        antwoord(&geweigerd, "aantal_geldige_bedrijfsparkeervergunningen"),
        &json!(2)
    );
    // The decision records the college's judgement as a given.
    assert_eq!(geweigerd["besluit"]["fields"][HARDHEID], json!(false));

    let mut bezwaar = common::voorbeeld(&casus, "bezwaar").clone();
    bezwaar["dagtekening_bezwaar_of_beroepschrift"] = json!("2026-11-01");
    bezwaar["gronden_bezwaar_of_beroep"] =
        json!("de wijkverpleging rijdt dagelijks met drie auto's naar cliënten");
    let bezwaar = spel
        .bezwaren(
            geweigerd["besluit"]["id"].as_str().unwrap(),
            &map(&bezwaar),
            dag("2026-11-01"),
        )
        .unwrap();
    // At the reconsideration the college judges anew; the form gives what
    // it judged before.
    let toets = spel
        .heroverweging(
            bezwaar["id"].as_str().unwrap(),
            &common::ontvankelijk(&Map::new()),
            dag("2026-11-20"),
        )
        .unwrap();
    assert_eq!(toets["ontvankelijk"], json!(true), "{toets}");
    let opnieuw: Vec<(&str, &Value)> = toets["bevindingen"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| (v["naam"].as_str().unwrap(), &v["eerder"]))
        .collect();
    assert_eq!(opnieuw, [(HARDHEID, &json!(false))], "{toets}");
    (geweigerd, bezwaar)
}

#[test]
fn bedrijfsparkeervergunning_the_hardship_clause_on_objection_grants_a_third_permit() {
    // The scenario "Het maximum in de binnenstad, en de hardheidsclausule na
    // bezwaar". The facts stay the same; on reconsideration (Awb 7:11) the
    // college judges that the maximum leads to unacceptable consequences
    // (article 6 of the fictitious ordinance, after article 13 of the
    // Deventer ordinance). The refusal is revoked, a new decision grants the
    // permit, and the next application counts three permits.
    let mut spel = spel_met("bedrijfsparkeervergunning");
    let (geweigerd, bezwaar) = thuiszorg_tot_bezwaar(&mut spel);
    let gegrond = spel
        .beslissen_op_bezwaar(
            bezwaar["id"].as_str().unwrap(),
            &common::ontvankelijk(&hardheid(true)),
            dag("2026-11-20"),
        )
        .unwrap();
    assert_eq!(
        gegrond["beslissing"]["outputs"]["bestreden_besluit_herroepen"],
        json!(true),
        "{gegrond}"
    );
    let nieuw = &gegrond["nieuw_besluit"];
    assert_eq!(
        nieuw["outputs"]["bedrijfsparkeervergunning_verleend"],
        json!(true),
        "{gegrond}"
    );
    assert_eq!(
        nieuw["outputs"]["vergunning_geldig_tot"],
        json!("2027-11-19")
    );
    // The new decision records the judgement that carries it.
    assert_eq!(nieuw["findings"][HARDHEID], json!(true), "{nieuw}");

    let vierde = bedrijf_vraagt_met(
        &mut spel,
        THUISZORG,
        "ZZ-004-Z",
        "2026-12-01",
        "2026-12-01",
        &hardheid(false),
    );
    assert_eq!(
        vierde["besluit"]["outputs"]["bedrijfsparkeervergunning_verleend"],
        json!(false)
    );
    assert_eq!(
        antwoord(&vierde, "aantal_geldige_bedrijfsparkeervergunningen"),
        &json!(3)
    );
    let hoe = spel
        .hoe_beantwoord(
            vierde["besluit"]["id"].as_str().unwrap(),
            "aantal_geldige_bedrijfsparkeervergunningen",
        )
        .unwrap();
    // The refusal does not count: the decision on the objection revokes it.
    let spoor = hoe["antwoorden"][0]["spoor"].as_str().unwrap();
    let refusal = geweigerd["besluit"]["id"].as_str().unwrap();
    assert!(spoor.contains(&format!("{refusal}: revoked by")), "{spoor}");
}

#[test]
fn bedrijfsparkeervergunning_the_hardship_clause_not_applied_leaves_the_refusal() {
    // The same objection, and the college judges again that the maximum
    // leads to no unacceptable consequences: unfounded, no new decision, and
    // the next application counts two permits.
    let mut spel = spel_met("bedrijfsparkeervergunning");
    let (_, bezwaar) = thuiszorg_tot_bezwaar(&mut spel);
    let ongegrond = spel
        .beslissen_op_bezwaar(
            bezwaar["id"].as_str().unwrap(),
            &common::ontvankelijk(&hardheid(false)),
            dag("2026-11-20"),
        )
        .unwrap();
    assert_eq!(
        ongegrond["beslissing"]["outputs"]["bestreden_besluit_herroepen"],
        json!(false),
        "{ongegrond}"
    );
    assert_eq!(ongegrond["nieuw_besluit"], json!(null));
    let vierde = bedrijf_vraagt_met(
        &mut spel,
        THUISZORG,
        "ZZ-004-Z",
        "2026-12-01",
        "2026-12-01",
        &hardheid(false),
    );
    assert_eq!(
        antwoord(&vierde, "aantal_geldige_bedrijfsparkeervergunningen"),
        &json!(2)
    );
}

#[test]
fn bedrijfsparkeervergunning_the_ordinance_sets_a_term_of_four_weeks() {
    // Article 4 of the fictitious ordinance replaces the reasonable term of
    // Awb 4:13 (eight weeks) with four weeks, only for its own applications.
    let mut spel = spel_met("bedrijfsparkeervergunning");
    let casus = spel.casus().unwrap();
    let aanvraag = spel
        .aanvragen(
            &map(common::voorbeeld(&casus, "aanvraag")),
            dag("2026-10-13"),
        )
        .unwrap();
    // The chronolexogram holds what was submitted; the term follows from it
    // and the cell computes it when asked.
    assert!(aanvraag.get("outputs").is_none());
    let id = aanvraag["id"].as_str().unwrap();
    assert_eq!(
        spel.wat_volgt(id).unwrap()["redelijke_beslistermijn_einddatum"],
        json!("2026-11-10")
    );
    let mut kaart = spel_met("gehandicaptenparkeerkaart");
    let casus = kaart.casus().unwrap();
    let aanvraag = kaart
        .aanvragen(
            &map(common::voorbeeld(&casus, "aanvraag")),
            dag("2026-10-13"),
        )
        .unwrap();
    let id = aanvraag["id"].as_str().unwrap();
    assert_eq!(
        kaart.wat_volgt(id).unwrap()["redelijke_beslistermijn_einddatum"],
        json!("2026-12-08")
    );
}

#[test]
fn bedrijfsparkeervergunning_an_objection_against_a_permit_at_the_cap_does_not_count_it() {
    // A company in the city centre holds two permits and objects against
    // the second. The reconsideration leaves the contested decision out, so
    // that permit does not count against itself: the objection is unfounded.
    let mut spel = spel_met("bedrijfsparkeervergunning");
    let casus = spel.casus().unwrap();
    bedrijf_vraagt(
        &mut spel,
        "99990011",
        "ZZ-001-Z",
        "2026-10-13",
        "2026-10-13",
    );
    let tweede = bedrijf_vraagt(
        &mut spel,
        "99990011",
        "ZZ-002-Z",
        "2026-10-14",
        "2026-10-14",
    );
    assert_eq!(
        tweede["besluit"]["outputs"]["bedrijfsparkeervergunning_verleend"],
        json!(true)
    );
    let mut bezwaar = common::voorbeeld(&casus, "bezwaar").clone();
    bezwaar["dagtekening_bezwaar_of_beroepschrift"] = json!("2026-11-01");
    let bezwaar = spel
        .bezwaren(
            tweede["besluit"]["id"].as_str().unwrap(),
            &map(&bezwaar),
            dag("2026-11-01"),
        )
        .unwrap();
    let beslissing = spel
        .beslissen_op_bezwaar(
            bezwaar["id"].as_str().unwrap(),
            &common::ontvankelijk(&Map::new()),
            dag("2026-11-20"),
        )
        .unwrap();
    assert_eq!(
        beslissing["beslissing"]["outputs"]["bestreden_besluit_herroepen"],
        json!(false),
        "{beslissing}"
    );
}

#[test]
fn bedrijfsparkeervergunning_a_permit_granted_on_29_february_runs_to_28_february() {
    // Article 3 of the fictitious ordinance: a year from the day of granting.
    let mut spel = spel_met("bedrijfsparkeervergunning");
    let besluit = bedrijf_vraagt(
        &mut spel,
        "99990011",
        "ZZ-001-Z",
        "2028-02-29",
        "2028-02-29",
    );
    assert_eq!(
        besluit["besluit"]["outputs"]["vergunning_geldig_tot"],
        json!("2029-02-28")
    );
}

#[test]
fn every_case_shows_the_reductions_of_its_cell() {
    // The tab Reductie lists every reduction the cell's catalogue names, with
    // the decisions each reads: for a reduction that plays the chronicle, those
    // under the article its step names. The municipality's catalogue serves two
    // cases, so in each case one of its reductions reads the decisions under
    // the other case's article: that article has to be in the case too.
    for id in [
        "bedrijfsparkeervergunning",
        "gehandicaptenparkeerkaart",
        "vakantieverlof",
    ] {
        let mut spel = spel_met(id);
        let stand = spel.reducties(dag("2026-12-01"));
        assert!(stand.is_ok(), "{id}: {}", stand.unwrap_err());
        let stand = stand.unwrap();
        assert!(!stand["reducties"].as_array().unwrap().is_empty(), "{id}");
    }
}

#[test]
fn the_log_holds_the_facts_the_other_cells_recorded() {
    // The registrations of the Chamber of Commerce are facts the decisions
    // read: the log shows them beside the municipality's own steps, those
    // from the case file and one recorded during play, merged by day. So
    // are the authentications of the accredited service, from the case
    // file, recorded the day before the first scenario.
    let mut spel = spel_met("bedrijfsparkeervergunning");
    bedrijf_vraagt(
        &mut spel,
        "99990033",
        "ZZ-001-Z",
        "2026-10-13",
        "2026-10-20",
    );
    kvk_schrijft_in(&mut spel, "99990033", "7711 AC", 3, "2026-11-01");
    let logboek = spel.logboek().unwrap();
    let stappen: Vec<(String, String)> = logboek["handelingen"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| {
            (
                h["gram"]["recording_actor"].as_str().unwrap().to_string(),
                h["gram"]["kind"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let kvk = |kind: &str| ("kamer_van_koophandel".to_string(), kind.to_string());
    let eigen = |kind: &str| ("gemeente_wilgendaal".to_string(), kind.to_string());
    let dienst = (
        "erkende_dienst_inlogmiddel".to_string(),
        "AUTHENTICATIE".to_string(),
    );
    let mut verwacht = vec![
        kvk("INSCHRIJVING"),
        eigen("BEKENDMAKING"),
        eigen("BESLUIT"),
        eigen("AANVRAAG"),
    ];
    verwacht.extend(std::iter::repeat_n(dienst, 8));
    verwacht.extend(std::iter::repeat_n(kvk("INSCHRIJVING"), 2));
    verwacht.push(kvk("CORRECTIE"));
    verwacht.extend(std::iter::repeat_n(kvk("INSCHRIJVING"), 5));
    assert_eq!(stappen, verwacht);
}

const KVK: &str = "kamer_van_koophandel";
const CORRECTIE: &str = "beleid_handelsregister_kamer_van_koophandel#2#CORRECTIE";

/// The chronicle of the Chamber of Commerce in the game.
fn kroniek_kvk(spel: &mut Spel) -> Vec<Value> {
    let k = spel.kroniek().unwrap();
    k["andere"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["cel"] == json!(KVK))
        .unwrap()["grammen"]
        .as_array()
        .unwrap()
        .clone()
}

/// The registration of the print shop the case names
/// `inschrijving_drukkerij`, and the correction in its begin.
fn drukkerij(grammen: &[Value]) -> (&Value, &Value) {
    let van = |kvk: &str| {
        grammen
            .iter()
            .find(|g| g["fields"]["kvk_nummer"] == json!(kvk))
            .unwrap()
    };
    let inschrijving = van("99990066");
    let correctie = grammen
        .iter()
        .find(|g| g["fact"] == json!("CORRECTIE"))
        .unwrap();
    (inschrijving, correctie)
}

#[test]
fn a_fact_refers_to_a_record_of_the_begin_by_its_kenmerk() {
    let mut spel = spel_met("bedrijfsparkeervergunning");
    let (inschrijving, begin) = {
        let grammen = kroniek_kvk(&mut spel);
        let (i, c) = drukkerij(&grammen);
        (i.clone(), c.clone())
    };
    assert_eq!(begin["refers_to"], inschrijving["id"]);
    let velden = map(&json!({ "postcode": "7713 AB", "aantal_werkzame_personen": 3 }));
    let gram = spel
        .record(
            Recording::of(CORRECTIE, &velden)
                .by(Some(KVK))
                .referring_to(Some("inschrijving_drukkerij")),
            dag("2026-11-02"),
        )
        .unwrap();
    assert_eq!(gram["refers_to"], inschrijving["id"]);
    // Without a kenmerk the fact refers to nothing, as before.
    let gram = spel
        .record(
            Recording::of(CORRECTIE, &velden).by(Some(KVK)),
            dag("2026-11-03"),
        )
        .unwrap();
    assert!(gram.get("refers_to").is_none_or(Value::is_null), "{gram}");
}

#[test]
fn a_fact_that_refers_to_an_unknown_kenmerk_is_refused() {
    let mut spel = spel_met("bedrijfsparkeervergunning");
    let velden = map(&json!({ "postcode": "7713 AB", "aantal_werkzame_personen": 3 }));
    let e = spel
        .record(
            Recording::of(CORRECTIE, &velden)
                .by(Some(KVK))
                .referring_to(Some("onbekend")),
            dag("2026-11-02"),
        )
        .unwrap_err();
    assert!(
        matches!(&e, Fout::Cel(_))
            && e.to_string()
                .contains("'onbekend' is no record in the chronicle"),
        "{e}"
    );
}

#[test]
fn a_reference_survives_a_saved_game() {
    let bewaard = spel_met("bedrijfsparkeervergunning").bewaren().unwrap();
    let mut terug = spel();
    terug.herstellen(bewaard).unwrap();
    let velden = map(&json!({ "postcode": "7713 AB", "aantal_werkzame_personen": 3 }));
    let gram = terug
        .record(
            Recording::of(CORRECTIE, &velden)
                .by(Some(KVK))
                .referring_to(Some("inschrijving_drukkerij")),
            dag("2026-11-02"),
        )
        .unwrap();
    let grammen = kroniek_kvk(&mut terug);
    let (inschrijving, _) = drukkerij(&grammen);
    assert_eq!(gram["refers_to"], inschrijving["id"]);
}

#[test]
fn a_reference_into_a_chronicle_of_another_begin_is_refused() {
    // A game saved before the case's begin changed: at the place of the
    // registration the kenmerk names, the Chamber's chronicle holds a
    // registration of the same fact for another company. The correction
    // must not attach to it.
    let mut bewaard = spel_met("bedrijfsparkeervergunning").bewaren().unwrap();
    let kvk = bewaard["kronieken"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|k| k[0]["recording_actor"] == json!(KVK))
        .unwrap()
        .as_array_mut()
        .unwrap();
    kvk[4]["fields"]["kvk_nummer"] = json!("99990077");
    let mut terug = spel();
    terug.herstellen(bewaard).unwrap();
    let velden = map(&json!({ "postcode": "7713 AB", "aantal_werkzame_personen": 3 }));
    let e = terug
        .record(
            Recording::of(CORRECTIE, &velden)
                .by(Some(KVK))
                .referring_to(Some("inschrijving_drukkerij")),
            dag("2026-11-02"),
        )
        .unwrap_err();
    assert!(
        e.to_string().contains("does not start with its begin"),
        "{e}"
    );
}

/// The policy article of the fictional parking permit that reads the trade
/// register through the answer of the cell of the Kamer van Koophandel.
const HANDELSREGISTER: &str = "beleid_bedrijfsparkeervergunning_gemeente_wilgendaal#1";

/// What the sources give for the application fields of `prefill`
/// (`<field>` to `<output>` of [`HANDELSREGISTER`]), for the company
/// `kvk_nummer`, as known on `datum`.
fn voorinvullen(spel: &mut Spel, prefill: &[(&str, &str)], kvk_nummer: &str, datum: &str) -> Value {
    let bronnen: Map<String, Value> = prefill
        .iter()
        .map(|(veld, uitvoer)| {
            (
                (*veld).to_string(),
                json!(format!("{HANDELSREGISTER}#{uitvoer}")),
            )
        })
        .collect();
    spel.voorinvullen(
        &bronnen,
        &map(&json!({ "kvk_nummer": kvk_nummer })),
        dag(datum),
    )
    .unwrap()
}

#[test]
fn a_prefill_takes_the_value_from_the_cell_that_answers_and_records_nothing() {
    let mut spel = spel_met("bedrijfsparkeervergunning");
    let voor = spel.kroniek().unwrap();
    let ingevuld = voorinvullen(
        &mut spel,
        &[
            ("postcode", "postcode_vestiging_volgens_handelsregister"),
            (
                "werkzame_personen",
                "aantal_werkzame_personen_volgens_handelsregister",
            ),
        ],
        "99990011",
        "2026-10-13",
    );
    assert_eq!(ingevuld["postcode"]["waarde"], json!("7711 AB"));
    assert_eq!(ingevuld["werkzame_personen"]["waarde"], json!(4));
    assert_eq!(
        ingevuld["werkzame_personen"]["bron"],
        json!(format!(
            "{HANDELSREGISTER}#aantal_werkzame_personen_volgens_handelsregister"
        ))
    );
    // Where the value comes from: the cell that answered, with its answer
    // and the reduction it answered from.
    let herkomst = &ingevuld["werkzame_personen"]["herkomst"];
    assert_eq!(herkomst.as_array().unwrap().len(), 1);
    assert_eq!(herkomst[0]["door"], json!("kamer_van_koophandel"));
    assert_eq!(herkomst[0]["antwoord"], json!("aantal_werkzame_personen"));
    assert_eq!(
        herkomst[0]["reductie"],
        json!("reductie_vestiging_in_handelsregister")
    );
    assert_eq!(
        herkomst[0]["artikel"],
        json!("vestiging_in_handelsregister")
    );
    // Asking records nothing, in any cell.
    assert_eq!(spel.kroniek().unwrap(), voor);
}

#[test]
fn a_prefill_reads_the_chronicle_as_the_cell_knows_it_on_the_day() {
    let mut spel = spel_met("bedrijfsparkeervergunning");
    let prefill = [(
        "werkzame_personen",
        "aantal_werkzame_personen_volgens_handelsregister",
    )];
    // The printer was registered on 23 February, but the Kamer recorded it
    // only on 2 March: on 25 February its cell does not know it yet.
    let eerder = voorinvullen(&mut spel, &prefill, "99990066", "2026-02-25");
    assert_eq!(eerder["werkzame_personen"]["waarde"], Value::Null);
    // From 2 March it knows the registration, with the correction to two
    // persons it recorded the same day.
    let later = voorinvullen(&mut spel, &prefill, "99990066", "2026-03-02");
    assert_eq!(later["werkzame_personen"]["waarde"], json!(2));
}

#[test]
fn a_prefill_without_what_a_source_needs_leaves_that_field_empty() {
    let mut spel = spel_met("bedrijfsparkeervergunning");
    let bronnen = map(&json!({
        "postcode": format!("{HANDELSREGISTER}#postcode_vestiging_volgens_handelsregister"),
    }));
    // No number yet: the applicant has not logged in.
    let leeg = spel
        .voorinvullen(&bronnen, &Map::new(), dag("2026-10-13"))
        .unwrap();
    assert_eq!(leeg["postcode"]["waarde"], Value::Null);
    assert_eq!(leeg["postcode"]["herkomst"], json!([]));
    assert!(
        leeg["postcode"]["fout"]
            .as_str()
            .unwrap()
            .contains("kvk_nummer")
    );
}

#[test]
fn a_prefill_for_a_number_the_register_does_not_know_is_empty_without_origin() {
    let mut spel = spel_met("bedrijfsparkeervergunning");
    let leeg = voorinvullen(
        &mut spel,
        &[(
            "werkzame_personen",
            "aantal_werkzame_personen_volgens_handelsregister",
        )],
        "12345678",
        "2026-10-13",
    );
    assert_eq!(leeg["werkzame_personen"]["waarde"], Value::Null);
    assert_eq!(leeg["werkzame_personen"]["herkomst"], json!([]));
}

#[test]
fn a_prefill_from_a_source_that_is_no_output_of_its_article_leaves_its_field_empty() {
    let mut spel = spel_met("bedrijfsparkeervergunning");
    let velden = map(&json!({ "kvk_nummer": "99990011" }));
    // A source that is no text is the caller's mistake: refused.
    let bronnen = map(&json!({ "postcode": 42 }));
    let e = spel
        .voorinvullen(&bronnen, &velden, dag("2026-10-13"))
        .unwrap_err();
    assert!(
        e.to_string()
            .contains("not '<regelwerk>#<article>#<output>'"),
        "{e}"
    );
    // A source the cell refuses leaves its own field empty, with the reason,
    // and the other fields filled.
    for (bron, waarom) in [
        ("geen_bron", "is no <regulation>#<article>#<fact>"),
        ("a#1", "is no <regulation>#<article>#<fact>"),
        ("a##x", "is no <regulation>#<article>#<fact>"),
        ("a#1#x#y", "is no <regulation>#<article>#<fact>"),
        (
            "beleid_bedrijfsparkeervergunning_gemeente_wilgendaal#1#bestaat_niet",
            "has no output 'bestaat_niet'",
        ),
        (
            "beleid_bedrijfsparkeervergunning_gemeente_wilgendaal#9#postcode_vestiging_volgens_handelsregister",
            "has no article 9 in force",
        ),
    ] {
        let bronnen = map(&json!({
            "postcode": bron,
            "werkzame_personen": format!("{HANDELSREGISTER}#aantal_werkzame_personen_volgens_handelsregister"),
        }));
        let ingevuld = spel
            .voorinvullen(&bronnen, &velden, dag("2026-10-13"))
            .unwrap();
        assert_eq!(ingevuld["postcode"]["waarde"], Value::Null, "{bron}");
        let fout = ingevuld["postcode"]["fout"].as_str().unwrap();
        assert!(fout.contains(waarom), "{bron}: {fout}");
        assert_eq!(ingevuld["werkzame_personen"]["waarde"], json!(4), "{bron}");
    }
}

/// The advice article 9 of the municipality's policy requires when an
/// application comes in (`requires[].when`, by reference to article 5).
const ADVICE: &str =
    "beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#5#geneeskundig_advies_uitgebracht";
/// Ordering and handing out a card, which article 5 of the policy on
/// issued cards makes possible after a grant (`procedure_transitions`).
const ORDERED: &str =
    "beleid_verstrekte_gehandicaptenparkeerkaarten_gemeente_wilgendaal#5#BESTELLING";
const HANDED_OUT: &str =
    "beleid_verstrekte_gehandicaptenparkeerkaarten_gemeente_wilgendaal#5#AFGIFTE";
/// The open procedures the municipality's reduction derives: a grant not
/// yet ordered, and an ordered card not yet handed out.
const TO_ORDER: &str = "te_bestellen_gehandicaptenparkeerkaarten";
const TO_ISSUE: &str = "uit_te_reiken_gehandicaptenparkeerkaarten";

/// The open work the forms offer `cell` (`vormen`).
fn open_work(forms: &Value, cell: &str) -> Vec<Value> {
    let own = std::iter::once(&forms["eigen"]);
    let others = forms["andere_cellen"].as_array().unwrap().iter();
    own.chain(others).find(|c| c["cel"] == json!(cell)).unwrap()["open_work"]
        .as_array()
        .unwrap()
        .clone()
}

/// What the advice holds beside what it takes from the application.
fn findings(examined: &str) -> Map<String, Value> {
    map(&json!({
        "datum_onderzoek": examined,
        "langdurige_loopbeperking": true,
        "continu_afhankelijk_van_hulp_bestuurder": false,
        "permanent_rolstoelgebonden": false,
        "ernstige_beperkingen_andere_dan_loopbeperkingen": false,
    }))
}

/// Whether the case's chronicle holds a record of the fact `fact`.
fn records_fact(spel: &mut Spel, fact: &str) -> Option<Value> {
    spel.kroniek().unwrap()["grammen"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| {
            format!(
                "{}#{}",
                g["basis"].as_str().unwrap(),
                g["fact"].as_str().unwrap_or("")
            ) == fact
        })
        .cloned()
}

#[test]
fn a_fact_another_authority_establishes_is_its_work_while_the_requiring_cell_waits() {
    let mut spel = spel_met("gehandicaptenparkeerkaart");
    let casus = spel.casus().unwrap();
    let bsn = voorbeeld_bsn(&casus).to_string();
    let submitted = spel
        .aanvragen(
            &map(common::voorbeeld(&casus, "aanvraag")),
            dag("2026-10-13"),
        )
        .unwrap();
    let application = submitted["id"].as_str().unwrap();

    // The municipality waits for the GGD; the GGD has it on its work list,
    // with the applicant taken from the application, so the form does not
    // ask it.
    let forms = spel.vormen(dag("2026-10-13")).unwrap();
    let waiting = forms["eigen"]["waiting_for"].as_array().unwrap();
    assert_eq!(waiting.len(), 1, "{waiting:?}");
    assert_eq!(waiting[0]["fact"], json!(ADVICE));
    assert_eq!(waiting[0]["record"], json!(application));
    assert_eq!(waiting[0]["cell"], json!("ggd_wilgendaal"));
    assert!(open_work(&forms, "gemeente_wilgendaal").is_empty());
    let work = open_work(&forms, "ggd_wilgendaal");
    assert_eq!(work.len(), 1, "{work:?}");
    assert_eq!(work[0]["feit"], json!(ADVICE));
    assert_eq!(work[0]["record"], json!(application));
    assert_eq!(work[0]["from"], json!("gemeente_wilgendaal"));
    assert_eq!(work[0]["given"]["bsn_aanvrager"], json!(bsn));
    assert!(
        work[0]["velden"]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| v["naam"] != json!("bsn_aanvrager"))
    );

    // An advice about another applicant does not answer this request: the
    // applicant comes from the application, and the cell refuses another one.
    let mut other = findings("2026-10-16");
    other.insert("bsn_aanvrager".into(), json!("999990099"));
    let recording = Recording::of(ADVICE, &other)
        .by(Some("ggd_wilgendaal"))
        .referring_to(Some(application));
    let e = spel.record(recording, dag("2026-10-16")).unwrap_err();
    assert!(e.to_string().contains("comes from the record"), "{e}");
    let forms = spel.vormen(dag("2026-10-16")).unwrap();
    assert_eq!(open_work(&forms, "ggd_wilgendaal").len(), 1);

    // The GGD answers it: in its own chronicle, holding the application as
    // what it received. A form that shows the applicant may send it along.
    let mut fields = findings("2026-10-16");
    fields.insert("bsn_aanvrager".into(), json!(bsn));
    let recording = Recording::of(ADVICE, &fields)
        .by(Some("ggd_wilgendaal"))
        .referring_to(Some(application));
    let gram = spel.record(recording, dag("2026-10-16")).unwrap();
    assert_eq!(gram["recording_actor"], json!("ggd_wilgendaal"));
    assert_eq!(gram["received"]["from"], json!("gemeente_wilgendaal"));
    assert_eq!(gram["received"]["id"], json!(application));
    assert_eq!(gram["fields"]["bsn_aanvrager"], json!(bsn));

    // Answered once: nobody waits, and nothing is left to do.
    let forms = spel.vormen(dag("2026-10-16")).unwrap();
    assert!(forms["eigen"]["waiting_for"].as_array().unwrap().is_empty());
    assert!(open_work(&forms, "ggd_wilgendaal").is_empty());
}

#[test]
fn an_application_without_the_value_a_requirement_needs_requires_nothing() {
    let mut spel = spel_met("gehandicaptenparkeerkaart");
    let casus = spel.casus().unwrap();
    let mut application = map(common::voorbeeld(&casus, "aanvraag"));
    application.remove("bsn_aanvrager");
    spel.aanvragen(&application, dag("2026-10-13")).unwrap();
    let forms = spel.vormen(dag("2026-10-13")).unwrap();
    assert!(forms["eigen"]["waiting_for"].as_array().unwrap().is_empty());
    assert!(open_work(&forms, "ggd_wilgendaal").is_empty());
}

#[test]
fn a_granted_card_is_open_to_order_then_to_hand_out_until_it_is_handed_out() {
    // Article 5 of the policy on issued cards says when the card can be
    // ordered and handed out (`procedure_transitions`), and requires neither.
    // What is still open, the reduction of open procedures derives from the
    // chronicle: a grant without an order, an order without an issue.
    let mut spel = spel_met("gehandicaptenparkeerkaart");
    let casus = spel.casus().unwrap();
    let bsn = voorbeeld_bsn(&casus).to_string();
    let submitted = spel
        .aanvragen(
            &map(common::voorbeeld(&casus, "aanvraag")),
            dag("2026-10-13"),
        )
        .unwrap();
    advies(&mut spel, &bsn, "2026-10-16", true);
    assert!(open_procedures(&mut spel, TO_ORDER, "2026-10-16").is_empty());
    let decided = spel
        .besluiten(
            submitted["id"].as_str().unwrap(),
            &map(common::voorbeeld(&casus, "bevindingen")),
            dag("2026-10-20"),
        )
        .unwrap();
    let decision = decided["besluit"]["id"].as_str().unwrap().to_string();

    // After the grant the card is to be ordered, with the applicant from the
    // decision. Nothing is required, so the forms hold no open work; the
    // two acts are offered on their own.
    let rij = open_procedure(&mut spel, TO_ORDER, &decision, "2026-10-20").unwrap();
    assert_eq!(rij["bsn_aanvrager"], json!(bsn));
    assert!(open_procedures(&mut spel, TO_ISSUE, "2026-10-20").is_empty());
    let forms = spel.vormen(dag("2026-10-20")).unwrap();
    assert!(open_work(&forms, "gemeente_wilgendaal").is_empty());
    let offered: Vec<&Value> = forms["eigen"]["handelingen"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| &h["feit"])
        .filter(|f| **f == json!(ORDERED) || **f == json!(HANDED_OUT))
        .collect();
    assert_eq!(offered.len(), 2, "{offered:?}");

    // Ordering moves it on: an act BESTELLING that refers to the decision,
    // dated the day it is recorded.
    let order = bestellen(&mut spel, &decision, "2026-10-21");
    assert_eq!(order["kind"], json!("BESTELLING"), "{order}");
    assert_eq!(order["refers_to"], json!(decision));
    assert!(open_procedures(&mut spel, TO_ORDER, "2026-10-21").is_empty());
    let rij = open_procedure(&mut spel, TO_ISSUE, &decision, "2026-10-21").unwrap();
    assert_eq!(rij["bestelling"], order["id"]);
    // An ordered card is not handed out, so it is not valid yet (BABW art.
    // 51 counts from the day of issue).
    let geldig = cel_antwoord(
        &mut spel,
        "aanvrager_heeft_geldige_gehandicaptenparkeerkaart",
        json!({"bsn_aanvrager": bsn, "peildatum": "2026-10-21"}),
        "2026-10-21",
    );
    assert_eq!(geldig, json!(false));

    // Handing it out closes it. It is an act AFGIFTE, on which article 51 of
    // the BABW computes the end of the card's validity.
    let issue = afgeven(&mut spel, &rij, "2026-10-22");
    assert_eq!(issue["kind"], json!("AFGIFTE"), "{issue}");
    assert_eq!(issue["refers_to"], order["id"]);
    assert!(open_procedures(&mut spel, TO_ISSUE, "2026-10-22").is_empty());
    assert!(open_procedures(&mut spel, TO_ORDER, "2026-10-22").is_empty());
    let geldig = cel_antwoord(
        &mut spel,
        "aanvrager_heeft_geldige_gehandicaptenparkeerkaart",
        json!({"bsn_aanvrager": bsn, "peildatum": "2027-10-22"}),
        "2026-10-22",
    );
    assert_eq!(geldig, json!(true));
}

#[test]
fn a_decision_outside_the_condition_of_a_requirement_requires_nothing() {
    let mut spel = spel_met("gehandicaptenparkeerkaart");
    let casus = spel.casus().unwrap();
    let bsn = voorbeeld_bsn(&casus).to_string();
    let submitted = spel
        .aanvragen(
            &map(common::voorbeeld(&casus, "aanvraag")),
            dag("2026-10-13"),
        )
        .unwrap();
    // The advice finds no criterion, so the decision grants no card.
    advies(&mut spel, &bsn, "2026-10-16", false);
    let decided = spel
        .besluiten(
            submitted["id"].as_str().unwrap(),
            &map(common::voorbeeld(&casus, "bevindingen")),
            dag("2026-10-20"),
        )
        .unwrap();
    assert_eq!(
        decided["besluit"]["outputs"]["gehandicaptenparkeerkaart_verstrekt"],
        json!(false),
        "{decided}"
    );
    assert!(records_fact(&mut spel, ORDERED).is_none());
    let forms = spel.vormen(dag("2026-10-20")).unwrap();
    assert!(open_work(&forms, "gemeente_wilgendaal").is_empty());
    // A refusal is never open to order or to hand out.
    assert!(open_procedures(&mut spel, TO_ORDER, "2026-10-20").is_empty());
    assert!(open_procedures(&mut spel, TO_ISSUE, "2026-10-20").is_empty());
}

#[test]
fn a_fact_that_matches_two_requests_names_the_one_it_answers() {
    let mut spel = spel_met("gehandicaptenparkeerkaart");
    let casus = spel.casus().unwrap();
    let bsn = voorbeeld_bsn(&casus).to_string();
    let application = map(common::voorbeeld(&casus, "aanvraag"));
    spel.aanvragen(&application, dag("2026-10-13")).unwrap();
    let second = spel.aanvragen(&application, dag("2026-10-14")).unwrap();
    let mut fields = findings("2026-10-16");
    fields.insert("bsn_aanvrager".into(), json!(bsn));
    let recording = Recording::of(ADVICE, &fields).by(Some("ggd_wilgendaal"));
    let e = spel.record(recording, dag("2026-10-16")).unwrap_err();
    assert!(e.to_string().contains("name the record it is for"), "{e}");
    let recording = recording.referring_to(second["id"].as_str());
    let gram = spel.record(recording, dag("2026-10-16")).unwrap();
    assert_eq!(gram["received"]["id"], second["id"]);
    let work = open_work(&spel.vormen(dag("2026-10-16")).unwrap(), "ggd_wilgendaal");
    assert_eq!(work.len(), 1, "{work:?}");
}
