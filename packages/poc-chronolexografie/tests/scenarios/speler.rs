//! The player: one scenario of a case, played as the guide plays it, step by
//! step, with the values of its step (`invoer`) over the case's `voorbeeld`
//! for the article it acts under, and checked against what the step expects
//! (`uitkomst`, `uitvoer`, `antwoorden`).
//!
//! The player names no step of a procedure. A step submits under an article
//! (`indienen`), decides on the submission it refers to (`beslissen`),
//! decides ex officio, sends a copy, records a fact, logs in or checks
//! answers; what kind of submission it makes is the law's (`produces`). A
//! step refers to the record of an earlier step by its `kenmerk`.
//!
//! The player does not stop at the first step that goes wrong: it writes
//! what happened in a [`Verslag`], and [`Verslag::fouten`] says per step what
//! differed. A step as text (a line of the guide, not an action) is noted
//! and skipped. A field the form asks and the step leaves out is noted in
//! `leeg_gelaten`; on a form of a submission it is sent empty (`null`), as
//! the page sends it.
//!
//! The report is the shape the documentation describes
//! (`docs/src/content/docs/components/poc-portal.md`), so a source
//! that measured its scenarios with a runner of its own keeps its reports.

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use regelrecht_law_model::stored;
use regelrecht_poc_chronolexografie::casus::kenmerk_van;
use regelrecht_poc_chronolexografie::inlogstap::WACHTWOORD;
use regelrecht_poc_chronolexografie::kern::{Establishes, Recording};
use regelrecht_poc_chronolexografie::spel::Spel;
use serde::Serialize;
use serde_json::{Map, Value, json};

/// What one scenario came to.
#[derive(Serialize)]
pub struct Verslag {
    pub casus: String,
    pub scenario: String,
    pub index: usize,
    /// How many steps went wrong.
    pub fouten: usize,
    pub stappen: Vec<Value>,
    /// Per step, what was added to the chronicles, with `waarom` for a
    /// decision and `wat_volgt` for a submission; only when asked for.
    pub metingen: Vec<Value>,
    /// The ids of the grams the chronicles held before the first step (the
    /// case's `begin`): the world every scenario starts from.
    #[serde(skip)]
    pub vooraf: HashSet<Value>,
}

impl Verslag {
    /// Per step that went wrong: where, and what differed.
    pub fn fouten(&self) -> Vec<String> {
        self.stappen
            .iter()
            .filter_map(|s| {
                let fout = s.get("fout")?.as_str()?;
                Some(format!(
                    "{}, '{}', step {}: {fout}",
                    self.casus, self.scenario, s["nr"]
                ))
            })
            .collect()
    }

    /// The steps that are actions, not text.
    pub fn handelingen(&self) -> impl Iterator<Item = &Value> {
        self.stappen.iter().filter(|s| s["soort"] != "tekst")
    }
}

/// What a scenario has done so far, to find what a step acts on.
#[derive(Default)]
struct Stand {
    /// Per kenmerk a step gave, the id of the record it made.
    kenmerken: HashMap<String, String>,
    /// Per submission by its id, the article it was submitted under and
    /// whether it refers to a decision, as an objection does.
    ingediend: HashMap<String, (String, bool)>,
}

/// How often the system's sources are asked again when one reads another,
/// as the form asks them (`MAX_OP_ELKAAR` in AanvragerTab.vue).
const MAX_OP_ELKAAR: usize = 5;

/// Plays one scenario on one game.
struct Speler<'a> {
    spel: &'a mut Spel,
    /// The case as the game describes it, for the articles of its
    /// submissions.
    casus: Value,
    voorbeeld: Value,
    /// The output of a decision that says the application is granted.
    uitkomst: String,
    stand: Stand,
    /// The claims of the last login step that got in, as the browser keeps
    /// them in its session; none before a login step, or after one the
    /// service refused.
    sessie: Option<Map<String, Value>>,
}

/// The scenario `index` of the case `casus_id`, played on `spel` from the
/// start of that case. With `metingen`, the report holds what each step
/// added to the chronicles.
///
/// # Errors
///
/// When the case cannot be chosen or has no such scenario.
pub fn speel(
    spel: &mut Spel,
    casus_id: &str,
    index: usize,
    metingen: bool,
) -> Result<Verslag, String> {
    spel.kiezen(casus_id).map_err(|e| e.to_string())?;
    let casus = spel.casus().map_err(|e| e.to_string())?;
    let scenario = casus["scenarios"]
        .get(index)
        .ok_or_else(|| format!("{casus_id} has no scenario {index}"))?;
    let mut gezien = gram_ids(spel)?;
    let mut verslag = Verslag {
        casus: casus_id.to_string(),
        scenario: scenario["naam"].as_str().unwrap_or_default().to_string(),
        index,
        fouten: 0,
        stappen: Vec::new(),
        metingen: Vec::new(),
        vooraf: gezien.clone(),
    };
    let mut datum = dag(&casus["speeldatum"])?;
    let mut speler = Speler {
        spel,
        casus: casus.clone(),
        voorbeeld: casus["voorbeeld"].clone(),
        uitkomst: casus["uitkomst"].as_str().unwrap_or_default().to_string(),
        stand: Stand::default(),
        sessie: None,
    };
    let stappen = scenario["stappen"].as_array().cloned().unwrap_or_default();
    for (i, stap) in stappen.iter().enumerate() {
        let nr = i + 1;
        if let Some(tekst) = stap.as_str() {
            verslag
                .stappen
                .push(json!({"nr": nr, "soort": "tekst", "tekst": tekst}));
            continue;
        }
        if let Some(d) = stap.get("datum") {
            datum = dag(d)?;
        }
        let mut rij = json!({
            "nr": nr,
            "soort": stap["stap"],
            "datum": datum.to_string(),
            "verhaal": stap.get("verhaal"),
            "verwacht": stap.get("uitkomst"),
        });
        let voor = lengths(speler.spel)?;
        if let Err(fout) = speler.stap(stap, datum, &mut rij) {
            rij["fout"] = json!(fout);
        }
        if let Some(fout) = written_to_several(&voor, &lengths(speler.spel)?) {
            // A step's own error comes first; this one follows it.
            rij["fout"] = match rij.get("fout").and_then(Value::as_str) {
                Some(eigen) => json!(format!("{eigen}; {fout}")),
                None => json!(fout),
            };
        }
        if let Some(fout) = uitvoer_wijkt_af(&rij) {
            rij["fout"] = json!(fout);
        }
        if rij.get("fout").is_some() {
            verslag.fouten += 1;
        }
        if metingen {
            meet(speler.spel, &mut gezien, &rij, &mut verslag.metingen)?;
        }
        verslag.stappen.push(rij);
    }
    Ok(verslag)
}

impl Speler<'_> {
    /// Play `stap` on `datum`, and note in `rij` what came of it.
    fn stap(&mut self, stap: &Value, datum: NaiveDate, rij: &mut Value) -> Result<(), String> {
        let soort = stap["stap"].as_str().ok_or("a step without 'stap'")?;
        // The forms per article.
        let vormen = self.spel.vormen(datum).map_err(|e| e.to_string())?;
        let gespeeld = match soort {
            "indienen" => self.indienen(stap, &vormen, datum, rij),
            "beslissen" => self.beslissen(stap, &vormen, datum, rij),
            "ambtshalve" | "afschrift" => self.ambtshalve_of_afschrift(stap, soort, datum, rij),
            "vastleggen" => self.vastleggen(stap, &vormen, datum, rij),
            "inloggen" => self.inloggen(stap, datum, rij),
            // Nothing to do: the answers below are the step.
            "toetsen" => Ok(()),
            andere => Err(format!("unknown step '{andere}'")),
        };
        gespeeld?;
        self.antwoorden(stap, datum, rij)?;
        ongetoetst(stap, soort, rij)
    }

    /// Per answer the step expects of a cell (`antwoorden`): what the cell
    /// answers on `datum`, and whether it is the value expected. An answer
    /// the cell refuses counts as `null`, with the reason.
    fn antwoorden(
        &mut self,
        stap: &Value,
        datum: NaiveDate,
        rij: &mut Value,
    ) -> Result<(), String> {
        let Some(verwacht) = stap.get("antwoorden").and_then(Value::as_array) else {
            return Ok(());
        };
        let mut uit = Vec::new();
        for a in verwacht {
            let bron = a["bron"].as_str().ok_or("an answer without 'bron'")?;
            let cel = a["cel"].as_str();
            let invoer = self.met_records(&a["invoer"])?;
            let gegeven = self.spel.antwoord(cel, bron, &invoer, datum);
            let (kreeg, mut fout) = match gegeven {
                Ok(g) => (g["waarde"].clone(), None),
                Err(e) => (Value::Null, Some(e.to_string())),
            };
            // As the engine's EQUALS: two decimals by their value, whatever
            // their scale; an integer against a decimal is no match.
            let klopt = fout.is_none()
                && stored::same(&kreeg, &a["verwacht"]).unwrap_or_else(|e| {
                    fout = Some(e.to_string());
                    false
                });
            let mut regel = json!({
                "bron": bron,
                "cel": cel.or_else(|| self.casus["cel"].as_str()),
                "verwacht": a["verwacht"],
                "kreeg": kreeg,
                "klopt": klopt,
            });
            if let Some(f) = fout {
                regel["fout"] = json!(f);
            }
            uit.push(regel);
        }
        rij["antwoorden"] = json!(uit);
        Ok(())
    }

    /// A login step: log in through the case's login step with the user
    /// name of the step, and keep what it asserts as the session. A refused
    /// login leaves no session.
    fn inloggen(&mut self, stap: &Value, datum: NaiveDate, rij: &mut Value) -> Result<(), String> {
        let invoer = &stap["invoer"];
        let gebruikersnaam = invoer["gebruikersnaam"]
            .as_str()
            .ok_or("a login step without 'gebruikersnaam'")?;
        let wachtwoord = invoer["wachtwoord"].as_str().unwrap_or(WACHTWOORD);
        let inlog = self
            .spel
            .inloggen(gebruikersnaam, wachtwoord, invoer["dienst"].as_str(), datum)
            .map_err(|e| e.to_string())?;
        self.sessie = None;
        let kreeg = match inlog["uitkomst"].as_str() {
            Some("ingelogd") => {
                self.sessie = Some(map(&inlog["claims"]));
                "ingelogd"
            }
            Some("geweigerd") => {
                rij["geweigerd"] = inlog["reden"].clone();
                "geweigerd"
            }
            _ => return Err(format!("a login came to {inlog}")),
        };
        rij["kreeg"] = json!(kreeg);
        match stap["uitkomst"].as_str() {
            Some(v) if v != kreeg => Err(format!("expected {v}, got {kreeg}")),
            None if kreeg == "geweigerd" => Err(format!(
                "the login of '{gebruikersnaam}' was refused ({}), where the step expects it to \
                 get in",
                inlog["reden"]
            )),
            _ => Ok(()),
        }
    }

    /// With a login step in the case, the application takes who is logged
    /// in from the session, as the form does: the claim `sleutel` goes into
    /// the login field, and a claim named after a field of the application
    /// fills that field. The example values never fill the login field. A
    /// step without a session may name it itself: a submission that did not
    /// come through the login, such as one on paper. A step with a session
    /// may not: the session says who submits.
    fn uit_sessie(
        &self,
        aanvraag: &Value,
        stap: &Value,
        velden: &mut Map<String, Value>,
    ) -> Result<(), String> {
        let inloggen = &aanvraag["inloggen"];
        if inloggen["inlogstap"].is_null() {
            return Ok(());
        }
        let veld = inloggen["veld"].as_str().ok_or("a login without 'veld'")?;
        let uit_stap = stap["invoer"].get(veld).cloned();
        velden.remove(veld);
        let Some(claims) = &self.sessie else {
            if let Some(waarde) = uit_stap {
                velden.insert(veld.to_string(), waarde);
            }
            return Ok(());
        };
        if uit_stap.is_some() {
            return Err(format!(
                "the step fills '{veld}', which the session of the login before it fills"
            ));
        }
        let gevraagd = namen(&aanvraag["velden"]);
        for (naam, waarde) in claims {
            if gevraagd.contains(naam) {
                velden.insert(naam.clone(), waarde.clone());
            }
        }
        if let Some(sleutel) = inloggen["sleutel"].as_str().and_then(|s| claims.get(s)) {
            velden.insert(veld.to_string(), sleutel.clone());
        }
        Ok(())
    }

    /// The fields the UI spec has the system fill (`systeem`), as the form
    /// fills them. A value the system knows goes in as it is. A source goes in
    /// as the cell answers it on what the application holds so far. Those
    /// values go over the case's example. A source that gives nothing, or an
    /// unknown value, leaves the field empty. A step may not name such a
    /// field: the applicant does not type it.
    ///
    /// The login fills its own fields ([`Speler::uit_sessie`]). A field the
    /// UI spec leaves to the login stays empty when the login gives it
    /// nothing. In a case with a login step, an application without a session
    /// did not come through the form, as one on paper. The system then fills
    /// nothing, and the step names what the application holds.
    fn door_het_systeem(
        &mut self,
        aanvraag: &Value,
        stap: &Value,
        datum: NaiveDate,
        velden: &mut Map<String, Value>,
    ) -> Result<(), String> {
        let Some(systeem) = aanvraag["systeem"].as_object() else {
            return Ok(());
        };
        if !aanvraag["inloggen"]["inlogstap"].is_null() && self.sessie.is_none() {
            return Ok(());
        }
        if let Some(veld) = systeem
            .keys()
            .find(|v| stap["invoer"].get(v.as_str()).is_some())
        {
            return Err(format!("the step fills '{veld}', which the system fills"));
        }
        // What the login fills: its field, and each claim of the session.
        let door_inloggen = |veld: &str| {
            aanvraag["inloggen"]["veld"].as_str() == Some(veld)
                || self.sessie.as_ref().is_some_and(|c| c.contains_key(veld))
        };
        let mut bronnen = Map::new();
        for (veld, hoe) in systeem {
            match (hoe.get("waarde"), hoe.get("bron")) {
                (Some(Value::Null), _) => {
                    velden.remove(veld);
                }
                (Some(waarde), _) => {
                    velden.insert(veld.clone(), waarde.clone());
                }
                (None, Some(bron)) => {
                    velden.remove(veld);
                    bronnen.insert(veld.clone(), bron.clone());
                }
                (None, None) if !door_inloggen(veld) => {
                    velden.remove(veld);
                }
                (None, None) => {}
            }
        }
        if bronnen.is_empty() {
            return Ok(());
        }
        // A source may read another field the system fills: ask again with
        // what the sources gave until nothing changes, as the form does.
        // The first call, and as many again as the form allows.
        for _ in 0..=MAX_OP_ELKAAR {
            let gegeven = self
                .spel
                .voorinvullen(&bronnen, velden, datum)
                .map_err(|e| e.to_string())?;
            let mut veranderd = false;
            for veld in bronnen.keys() {
                // An unknown value is no value, as the form leaves the field (RFC-036).
                let waarde = &gegeven[veld]["waarde"];
                let nieuw = (!waarde.is_null() && waarde.get("__unknown").is_none())
                    .then(|| waarde.clone());
                if velden.get(veld) != nieuw.as_ref() {
                    veranderd = true;
                    match nieuw {
                        Some(w) => velden.insert(veld.clone(), w),
                        None => velden.remove(veld),
                    };
                }
            }
            if !veranderd {
                return Ok(());
            }
        }
        Err("the sources the system fills from read each other and keep changing".into())
    }

    fn vastleggen(
        &mut self,
        stap: &Value,
        vormen: &Value,
        datum: NaiveDate,
        rij: &mut Value,
    ) -> Result<(), String> {
        // Without a cell, the case's own cell records.
        let cel = stap["cel"]
            .as_str()
            .or_else(|| self.casus["cel"].as_str())
            .ok_or("a step without 'cel'")?;
        let feit = stap["feit"].as_str().ok_or("a step without 'feit'")?;
        let handeling = vormen["andere_cellen"]
            .as_array()
            .into_iter()
            .flatten()
            .chain(std::iter::once(&vormen["eigen"]))
            .find(|c| c["cel"] == json!(cel))
            .and_then(|c| {
                // A fact the cell may record on its own, or one a record
                // requires of it (`open_work`, RFC-060).
                ["handelingen", "open_work"]
                    .iter()
                    .filter_map(|lijst| c[*lijst].as_array())
                    .flatten()
                    .find(|h| h["feit"] == json!(feit))
            })
            .ok_or_else(|| format!("{cel} records no {feit}"))?;
        let mut velden = map(&stap["invoer"]);
        rij["leeg_gelaten"] = json!(vul_leeg(&handeling["velden"], &mut velden));
        // The record of an earlier step by its id; a kenmerk of a begin as
        // it is.
        let verwijst_naar = stap
            .get("verwijst_naar")
            .and_then(Value::as_str)
            .map(|k| self.stand.kenmerken.get(k).map_or(k, String::as_str));
        let gram = self
            .spel
            .record(
                Recording::of(feit, &velden)
                    .by(Some(cel))
                    .referring_to(verwijst_naar)
                    .only(Establishes::Fact),
                datum,
            )
            .map_err(|e| e.to_string())?;
        // A fact of a declared kind is an act: the hooks on that kind fire,
        // and their outputs land on its record.
        if stap.get("uitvoer").is_some() {
            rij["uitvoer"] = json!(uitvoer(stap, &gram["outputs"]));
        }
        self.kenmerk(stap, &gram)
    }
}

impl Speler<'_> {
    /// The id of the record of the earlier step whose kenmerk `stap` gives
    /// under `veld` (`verwijst_naar`, `na`), if it gives one.
    fn record(&self, stap: &Value, veld: &str) -> Result<Option<String>, String> {
        stap.get(veld)
            .and_then(Value::as_str)
            .map(|k| {
                self.stand
                    .kenmerken
                    .get(k)
                    .cloned()
                    .ok_or_else(|| format!("no record '{k}'"))
            })
            .transpose()
    }

    /// The submission the case describes under `artikel` (`indieningen`):
    /// its kind as the law `produces` it, and the article that decides on
    /// it.
    fn indiening(&self, artikel: &str) -> Option<&Value> {
        self.casus["indieningen"]
            .as_array()?
            .iter()
            .find(|i| i["artikel"] == json!(artikel))
    }

    /// A submission under the article the step names, referring to the
    /// decision of the earlier step `verwijst_naar` names, if any: an
    /// application, an objection, an appeal, as the law says. The form
    /// starts from the case's example for that article. A submission that
    /// refers to no decision takes who is logged in and what the system
    /// fills, as the form does; one against a decision leaves out what the
    /// cell takes from that decision. A field the form asks and the step
    /// leaves out is noted in `leeg_gelaten` and sent empty.
    fn indienen(
        &mut self,
        stap: &Value,
        vormen: &Value,
        datum: NaiveDate,
        rij: &mut Value,
    ) -> Result<(), String> {
        let artikel = stap["artikel"]
            .as_str()
            .ok_or("a step 'indienen' without 'artikel'")?;
        let op = self.record(stap, "verwijst_naar")?;
        let vorm = &vormen["indieningen"][artikel];
        let mut velden = met(&self.voorbeeld["indieningen"][artikel], &stap["invoer"]);
        let gevraagd = match &op {
            Some(op) => {
                dagtekening(&self.casus, &vorm["velden"], &mut velden, datum);
                tegen(self.spel, &vorm["velden"], op)?
            }
            None => {
                self.uit_sessie(vorm, stap, &mut velden)?;
                self.door_het_systeem(vorm, stap, datum, &mut velden)?;
                vorm["velden"].clone()
            }
        };
        rij["leeg_gelaten"] = json!(vul_leeg(&gevraagd, &mut velden));
        let submitted = self.spel.record(
            Recording::of(artikel, &velden)
                .referring_to(op.as_deref())
                .only(Establishes::Submission),
            datum,
        );
        let Some(gram) = geweigerd_of_genomen(submitted, stap, &[], rij)? else {
            return Ok(());
        };
        let id = id(&gram)?;
        // What the receipt computes is not in the gram but in `wat_volgt`.
        if stap.get("uitvoer").is_some() {
            let volgt = self.spel.wat_volgt(&id).map_err(|e| e.to_string())?;
            rij["uitvoer"] = json!(uitvoer(stap, &volgt));
        }
        self.stand
            .ingediend
            .insert(id, (artikel.to_string(), op.is_some()));
        self.kenmerk(stap, &gram)
    }

    /// A decision on the submission of the earlier step `verwijst_naar`
    /// names, after the record `na` names if given. The case's own cell
    /// decides on a submission against a decision in the two steps its page
    /// takes (`Spel::toetsen_en_beslissen`): first whether the submission
    /// can be heard, then the decision. Any other decision, on an
    /// application or by another cell such as a court, it takes in one
    /// (`Spel::record`). The findings start from the case's example for
    /// the article that decides on that submission.
    /// On an application, a finding the form asks and the step leaves out is
    /// noted in `leeg_gelaten`, not filled: the page leaves an empty finding
    /// out, and an open term with a default then takes its default.
    fn beslissen(
        &mut self,
        stap: &Value,
        vormen: &Value,
        datum: NaiveDate,
        rij: &mut Value,
    ) -> Result<(), String> {
        let op = self
            .record(stap, "verwijst_naar")?
            .ok_or("a step 'beslissen' without 'verwijst_naar'")?;
        let na = self.record(stap, "na")?;
        let (artikel, tegen_besluit) = self.stand.ingediend.get(&op).cloned().unwrap_or_default();
        let indiening = self.indiening(&artikel).cloned().unwrap_or(Value::Null);
        let besluit = indiening["besluit"].as_str().unwrap_or_default();
        let gegeven = met(&self.voorbeeld["besluiten"][besluit], &stap["invoer"]);
        // On a submission against a decision, the form lists the findings
        // of the decision it contests as well, which are not found anew.
        if !tegen_besluit {
            rij["leeg_gelaten"] = json!(
                namen(&vormen["besluiten"][besluit]["bevindingen"])
                    .into_iter()
                    .filter(|n| !gegeven.contains_key(n))
                    .collect::<Vec<_>>()
            );
        }
        let eigen = indiening["cel"] == self.casus["cel"];
        let genomen = if tegen_besluit && eigen {
            self.spel
                .toetsen_en_beslissen(&op, na.as_deref(), &gegeven, datum)
        } else {
            self.spel.record(
                Recording::requested(Some(&op), &gegeven).after(na.as_deref()),
                datum,
            )
        };
        let Some(genomen) = geweigerd_of_genomen(genomen, stap, BESLISSEN_GEWEIGERD, rij)? else {
            return Ok(());
        };
        let besluit = &genomen["besluit"];
        self.kenmerk(stap, besluit)?;
        if stap.get("uitvoer").is_some() {
            // The outputs of the decision itself and those of the new
            // decision it takes in place of one it revokes, checked
            // together.
            let mut samen = map(&besluit["outputs"]);
            samen.extend(map(&genomen["in_de_plaats"]["nieuw_besluit"]["outputs"]));
            rij["uitvoer"] = json!(uitvoer(stap, &Value::Object(samen)));
        }
        let oordeel = indiening["besluit"]
            .as_str()
            .and_then(|a| self.casus["oordelen"].get(a));
        let kreeg = if let Some(oordeel) = oordeel {
            Some(oordeel_van(besluit, oordeel))
        } else {
            besluit["outputs"].get(&self.uitkomst).map(|u| {
                if *u == json!(true) {
                    "toegewezen"
                } else {
                    "afgewezen"
                }
            })
        };
        match kreeg {
            Some(kreeg) => verwacht(stap, kreeg, rij),
            None => Ok(()),
        }
    }

    /// A decision under the article the step names, taken ex officio about
    /// the record `verwijst_naar` names if any (`ambtshalve`), or a copy of
    /// the decision `verwijst_naar` names sent to the cell it concerns
    /// (`afschrift`).
    fn ambtshalve_of_afschrift(
        &mut self,
        stap: &Value,
        soort: &str,
        datum: NaiveDate,
        rij: &mut Value,
    ) -> Result<(), String> {
        let op = self.record(stap, "verwijst_naar")?;
        let genomen = if soort == "ambtshalve" {
            let artikel = stap["artikel"]
                .as_str()
                .ok_or("a step 'ambtshalve' without 'artikel'")?;
            let gegeven = met(&self.voorbeeld["besluiten"][artikel], &stap["invoer"]);
            self.spel.record(
                Recording::of(artikel, &gegeven)
                    .referring_to(op.as_deref())
                    .only(Establishes::ExOfficioDecision),
                datum,
            )
        } else {
            let op = op.ok_or("a step 'afschrift' without 'verwijst_naar'")?;
            self.spel.toezenden(&op, datum)
        };
        let Some(gram) = geweigerd_of_genomen(genomen, stap, &[], rij)? else {
            return Ok(());
        };
        if stap.get("uitvoer").is_some() {
            rij["uitvoer"] = json!(uitvoer(stap, &gram["outputs"]));
        }
        self.kenmerk(stap, &gram)
    }

    /// The parameters `invoer` of an answer, with each `{kenmerk: <naam>}`
    /// replaced by the id of the record of the step with that kenmerk.
    fn met_records(&self, invoer: &Value) -> Result<Map<String, Value>, String> {
        map(invoer)
            .into_iter()
            .map(|(naam, waarde)| match kenmerk_van(&waarde) {
                Some(k) => self
                    .stand
                    .kenmerken
                    .get(k)
                    .map(|id| (naam.clone(), json!(id)))
                    .ok_or_else(|| format!("parameter '{naam}' names '{k}', which no step made")),
                None => Ok((naam, waarde)),
            })
            .collect()
    }

    /// Keep the id of `gram` under the kenmerk `stap` gives it, if any, for
    /// a later step that acts on it.
    fn kenmerk(&mut self, stap: &Value, gram: &Value) -> Result<(), String> {
        if let Some(k) = stap.get("kenmerk").and_then(Value::as_str) {
            self.stand.kenmerken.insert(k.to_string(), id(gram)?);
        }
        Ok(())
    }
}

fn map(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

fn dag(v: &Value) -> Result<NaiveDate, String> {
    v.as_str()
        .and_then(|d| d.parse().ok())
        .ok_or_else(|| format!("{v} is no date"))
}

fn id(gram: &Value) -> Result<String, String> {
    gram["id"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| "a record without an id".to_string())
}

/// `basis` with `invoer` over it.
fn met(basis: &Value, invoer: &Value) -> Map<String, Value> {
    let mut uit = map(basis);
    uit.extend(map(invoer));
    uit
}

/// The names of the fields in `velden` (a form as `vormen` gives it).
pub fn namen(velden: &Value) -> Vec<String> {
    velden
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["naam"].as_str().map(str::to_string))
        .collect()
}

/// The fields of `velden` that `gegeven` leaves out, filled with `null` as
/// the page sends an empty field.
fn vul_leeg(velden: &Value, gegeven: &mut Map<String, Value>) -> Vec<String> {
    let leeg: Vec<String> = namen(velden)
        .into_iter()
        .filter(|naam| !gegeven.contains_key(naam))
        .collect();
    for naam in &leeg {
        gegeven.insert(naam.clone(), Value::Null);
    }
    leeg
}

/// The fields of a submission whose form `velden` asks for them that the
/// case fills with the day it is made (`dag_van_indienen`): in a scenario
/// the day of the step, as the page fills it, unless the example or the
/// step gives one.
fn dagtekening(casus: &Value, velden: &Value, gegeven: &mut Map<String, Value>, datum: NaiveDate) {
    let gevraagd = namen(velden);
    for veld in casus["dag_van_indienen"].as_array().into_iter().flatten() {
        if let Some(veld) = veld.as_str().filter(|v| gevraagd.iter().any(|n| n == v)) {
            gegeven.entry(veld.to_string()).or_insert(json!(datum));
        }
    }
}

/// The fields of the form `velden` that the submitter fills against the
/// decision `id` of the case's own cell: not those the cell takes from that
/// decision or its announcement (their outputs and fields, such as the term
/// of Awb 6:8), as the form on the page leaves them out.
fn tegen(spel: &mut Spel, velden: &Value, id: &str) -> Result<Value, String> {
    let kroniek = spel.kroniek().map_err(|e| e.to_string())?;
    let grammen: Vec<&Value> = kroniek["grammen"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    let besluit = grammen
        .iter()
        .find(|g| g["id"] == json!(id))
        .ok_or_else(|| format!("no decision '{id}' in the chronicle"))?;
    let bekendmakingen: Vec<&&Value> = grammen
        .iter()
        .filter(|g| g["refers_to"] == json!(id) && g["basis"] == besluit["basis"])
        .collect();
    let in_besluit = |naam: &str| {
        std::iter::once(besluit)
            .chain(bekendmakingen.iter().copied())
            .any(|g| g["outputs"].get(naam).is_some() || g["fields"].get(naam).is_some())
    };
    Ok(Value::Array(
        velden
            .as_array()
            .into_iter()
            .flatten()
            .filter(|v| !v["naam"].as_str().is_some_and(in_besluit))
            .cloned()
            .collect(),
    ))
}

/// The refusals of a decision the guide recognises
/// (frontend/src/scenarioGuides.js): a decision that misses a judgement, a
/// decision on objection against a decision already replaced.
const BESLISSEN_GEWEIGERD: &[&str] = &["no judgement was given", "asks '", "already replaces"];

/// What a step made, or `None` when the cell refused it as the step expects
/// (`uitkomst: geweigerd`), for one of the reasons `redenen` names; with
/// none, for any reason.
fn geweigerd_of_genomen(
    genomen: Result<Value, impl std::fmt::Display>,
    stap: &Value,
    redenen: &[&str],
    rij: &mut Value,
) -> Result<Option<Value>, String> {
    let weigering = stap["uitkomst"] == json!("geweigerd");
    match genomen {
        Ok(_) if weigering => Err("expected geweigerd, the cell took the step".into()),
        Ok(genomen) => Ok(Some(genomen)),
        Err(e) if weigering => {
            let melding = e.to_string();
            rij["geweigerd"] = json!(melding);
            if redenen.is_empty() || redenen.iter().any(|d| melding.contains(d)) {
                Ok(None)
            } else {
                Err(format!("refused for another reason: {melding}"))
            }
        }
        Err(e) => Err(e.to_string()),
    }
}

/// An expectation the step writes that its kind does not check: a step
/// that passes without its `uitkomst` or `uitvoer` having been compared
/// would read as checked.
fn ongetoetst(stap: &Value, soort: &str, rij: &Value) -> Result<(), String> {
    let uitkomst = rij.get("kreeg").is_some() || rij.get("geweigerd").is_some();
    if stap.get("uitkomst").is_some() && !uitkomst {
        return Err(format!("a step '{soort}' checks no 'uitkomst'"));
    }
    if stap.get("uitvoer").is_some() && rij.get("uitvoer").is_none() {
        return Err(format!("a step '{soort}' checks no 'uitvoer'"));
    }
    Ok(())
}

/// Note what a step `kreeg`, and whether that is the `uitkomst` it expects.
fn verwacht(stap: &Value, kreeg: &str, rij: &mut Value) -> Result<(), String> {
    rij["kreeg"] = json!(kreeg);
    match stap["uitkomst"].as_str() {
        Some(v) if v != kreeg => Err(format!("expected {v}, got {kreeg}")),
        _ => Ok(()),
    }
}

/// Per output the step expects (`uitvoer`): the value in `outputs`, and
/// whether it is the one expected.
fn uitvoer(stap: &Value, outputs: &Value) -> Vec<Value> {
    map(&stap["uitvoer"])
        .into_iter()
        .map(|(naam, verwacht)| {
            let kreeg = outputs.get(&naam).cloned().unwrap_or(Value::Null);
            let klopt = kreeg == verwacht;
            json!({"uitkomst": naam, "verwacht": verwacht, "kreeg": kreeg, "klopt": klopt})
        })
        .collect()
}

/// Every output and every answer of the row that is not the one the step
/// expects, as one message.
fn uitvoer_wijkt_af(rij: &Value) -> Option<String> {
    let lijst = |naam: &str| rij[naam].as_array().into_iter().flatten();
    let uitvoer = lijst("uitvoer")
        .filter(|u| u["klopt"] == json!(false))
        .map(|u| {
            format!(
                "output '{}': expected {}, got {}",
                u["uitkomst"].as_str().unwrap_or_default(),
                u["verwacht"],
                u["kreeg"]
            )
        });
    let antwoorden = lijst("antwoorden")
        .filter(|a| a["klopt"] == json!(false))
        .map(|a| {
            let waarom = a["fout"]
                .as_str()
                .map(|f| format!(" ({f})"))
                .unwrap_or_default();
            format!(
                "answer '{}' of '{}': expected {}, got {}{waarom}",
                a["bron"].as_str().unwrap_or_default(),
                a["cel"].as_str().unwrap_or_default(),
                a["verwacht"],
                a["kreeg"]
            )
        });
    let afwijkingen: Vec<String> = uitvoer.chain(antwoorden).collect();
    let eerder = rij["fout"].as_str().map(str::to_string);
    if afwijkingen.is_empty() {
        return None;
    }
    Some(
        eerder
            .into_iter()
            .chain(afwijkingen)
            .collect::<Vec<_>>()
            .join("; "),
    )
}

/// The outcome of a decision on a submission against a decision as a step
/// writes it (`gegrond`, `ongegrond`, `niet_ontvankelijk`), from the outputs
/// the case names for its article ([`Casus::oordelen`]).
fn oordeel_van(beslissing: &Value, oordeel: &Value) -> &'static str {
    let uit = &beslissing["outputs"];
    let waar = |k: &str| oordeel[k].as_str().map(|o| uit[o].clone());
    if waar("ontvankelijk") == Some(json!(false)) {
        "niet_ontvankelijk"
    } else if waar("gegrond") == Some(json!(true)) {
        "gegrond"
    } else {
        "ongegrond"
    }
}

/// Every chronicle of `spel`, its own cell's first, each by the name of its
/// cell (`eigen` for the own one).
pub fn kronieken(spel: &mut Spel) -> Result<Vec<(String, Value)>, String> {
    let kroniek = spel.kroniek().map_err(|e| e.to_string())?;
    let andere: Vec<(String, Value)> = kroniek["andere"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|k| (k["cel"].as_str().unwrap_or("andere").to_string(), k.clone()))
        .collect();
    Ok(std::iter::once(("eigen".to_string(), kroniek))
        .chain(andere)
        .collect())
}

/// Per chronicle of `spel`, by the name of its cell, how many grams it
/// holds.
pub fn lengths(spel: &mut Spel) -> Result<Vec<(String, usize)>, String> {
    Ok(kronieken(spel)?
        .iter()
        .map(|(cel, k)| (cel.clone(), grammen(k).count()))
        .collect())
}

/// What is wrong when a step changed more than one chronicle, from the
/// lengths before (`voor`) and after (`na`) it ([`lengths`]): a step records
/// in the chronicle of one cell, and a cell that needs what another cell
/// recorded asks that cell.
pub fn written_to_several(voor: &[(String, usize)], na: &[(String, usize)]) -> Option<String> {
    let changed: Vec<&str> = na
        .iter()
        .filter(|(cel, n)| voor.iter().find(|(c, _)| c == cel).map(|(_, v)| v) != Some(n))
        .map(|(cel, _)| cel.as_str())
        .collect();
    (changed.len() > 1).then(|| {
        format!(
            "the step recorded in {} chronicles ({}); a step records in one",
            changed.len(),
            changed.join(", ")
        )
    })
}

/// The grams of a chronicle.
pub fn grammen(kroniek: &Value) -> impl Iterator<Item = &Value> {
    kroniek["grammen"].as_array().into_iter().flatten()
}

/// The ids of the grams in every chronicle of `spel`.
pub fn gram_ids(spel: &mut Spel) -> Result<HashSet<Value>, String> {
    Ok(kronieken(spel)?
        .iter()
        .flat_map(|(_, k)| grammen(k).map(|g| g["id"].clone()).collect::<Vec<_>>())
        .collect())
}

/// What a chronicle gained since the grams of `gezien`, after the step
/// `na_stap`, with `waarom` for a decision and `wat_volgt` for a submission.
fn meet(
    spel: &mut Spel,
    gezien: &mut HashSet<Value>,
    na_stap: &Value,
    uit: &mut Vec<Value>,
) -> Result<(), String> {
    let mut nieuw = Vec::new();
    for (cel, kroniek) in kronieken(spel)? {
        for g in grammen(&kroniek) {
            if gezien.insert(g["id"].clone()) {
                nieuw.push((cel.clone(), g.clone()));
            }
        }
    }
    for (cel, g) in nieuw {
        let id = id(&g)?;
        let waarom = spel.waarom(&id).ok();
        let volgt = spel.wat_volgt(&id).ok();
        uit.push(json!({
            "na_stap": na_stap,
            "cel": cel,
            "gram": g,
            "waarom": waarom.map(|w| json!({
                "keten": w["keten"],
                "spoor": w["spoor"],
                "ingevuld": w["ingevuld"],
                "antwoorden": w["antwoorden"],
            })),
            "wat_volgt": volgt,
        }));
    }
    Ok(())
}
