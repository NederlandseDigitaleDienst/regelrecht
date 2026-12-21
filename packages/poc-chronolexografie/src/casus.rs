//! The cases the app plays (casussen), and what follows for each from the
//! law.
//!
//! A case names three things: the cell that plays it, the article that
//! establishes the application, and its corpus: the regelwerken that count
//! in this case ([`Casus::corpus`]). The cell is the organisation as it is;
//! the corpus is a choice of the case. Everything else is derived from the
//! law, within that corpus ([`Afleiding`]): which regelwerken the cell
//! runs, which submissions they establish and which cell decides on each,
//! which decisions a cell takes ex officio, and what the deciding role is
//! called. What the law does not say is in the case file with the reason
//! (`uitkomst`), next to the text a visitor reads: a description, example
//! values for the forms and the scenarios.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use regelrecht_cel::{Cell, Error, Files, identity};
use regelrecht_engine::{LawExecutionService, LawLoad, names_or_absent};
use regelrecht_law_model::{
    ActionValue, Article, ArticleBasedLaw, AuthorityType, CompetentAuthority, HookFilter,
    NamedAuthority, ProcedureDefinition, Produced, RegulatoryLayer, Value as LawValue,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::kern::Result;

/// One case, as its file under `casussen/` writes it. The file name is its
/// id.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Casus {
    /// From the file name, never from the file.
    #[serde(skip_deserializing)]
    pub id: String,
    /// The source the case file came from (`pocs/registry.yaml`, `sources`
    /// of chronolexografie), or none for a case of this crate. From where the
    /// file is, never from the file.
    #[serde(skip_deserializing)]
    pub bron: Option<String>,
    /// The cell that plays the case: its directory under `cells/` of the corpus, and
    /// the actor it records as.
    pub cel: String,
    /// The article that establishes the application, `<law>#<article>`.
    pub artikel: String,
    /// The regelwerken of the root that count in this case, besides its
    /// own: each a directory under the root (`regulation/nl/...`, or
    /// `cells/reductions/<id>` for a reduction of no cell). Its own
    /// regelwerken, under `casussen/<id>/regulation/nl`, count without being
    /// named here, and those of another case never do. A reduction of a
    /// case's cell comes along when a regelwerk of the case reads its answer. A regelwerk outside all of these
    /// neither runs nor acts on the case, even with a hook on every
    /// decision.
    pub corpus: Vec<String>,
    /// The output of the decision that says whether it grants what was
    /// asked. A decision whose variant follows from an output
    /// (`variant.output`, schema v0.10.0) names it itself, and the case
    /// leaves it out: [`Corpus::load`](crate::kern::Corpus::load) reads it
    /// from the decision ([`uitkomst_van`]). A decision with a fixed variant
    /// does not mark it, so its case names it.
    #[serde(default)]
    pub uitkomst: String,
    /// Per article that decides on a submission against a decision, by
    /// `<law>#<article>`: the outputs that say whether the submission was
    /// admissible and whether it was well founded, so a scenario can expect
    /// `niet_ontvankelijk`, `ongegrond` or `gegrond`. The law does not mark
    /// them, for the same reason as [`Casus::uitkomst`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub oordelen: BTreeMap<String, Oordeel>,
    /// The fields of a submission that the form fills with the day it is
    /// made, as a visitor writes the date on it, unless the example or the
    /// step gives one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dag_van_indienen: Vec<String>,
    pub titel: String,
    /// The cell's name as the visitor reads it.
    pub cel_naam: String,
    /// The first day of every scenario.
    pub speeldatum: NaiveDate,
    /// The example the replay starts from; a case without replay leaves it
    /// out.
    #[serde(default)]
    pub voorbeeld: Voorbeeld,
    /// What the cell knows before the first scenario, recorded at every
    /// start and reset as the cell records anything ([`Begin`]).
    #[serde(default)]
    pub begin: Option<Begin>,
    /// The other cells the case takes along (RFC-048): those the engine may
    /// ask for a value another actor establishes, where the law makes them
    /// competent. Each records what it knows before the first scenario.
    /// A cell that decides on a submission is one of them where the law
    /// names it as who decides ([`Indiening::cel`]), as the court decides on
    /// an appeal; without such a cell the case does not play that
    /// submission.
    #[serde(default)]
    pub andere_cellen: Vec<AndereCel>,
    /// Who logs in to apply, where the case has a login ([`Inloggen`]).
    #[serde(default)]
    pub inloggen: Option<Inloggen>,
    /// The scenarios of the replay; none for a case without replay.
    #[serde(default)]
    pub scenarios: Vec<Scenario>,
}

/// Logging in to apply, without a real means of login. `feit`
/// (`<regelwerk>#<article>#<fact>`) is the fact a cell of the case records at
/// a login, such as the authentication an accredited service records, and
/// the value of its field `sleutel` goes into the field `veld` of the
/// application.
///
/// Without [`Inloggen::inlogstap`] the applicant picks a record of that fact
/// from the chronicle; `naam` is the field of the record the choice shows.
/// With it, the applicant logs in through a simulated login step
/// ([`Inlogstap`]), and the form reads who is logged in from the session the
/// browser keeps, never from a chronicle.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Inloggen {
    pub feit: String,
    pub sleutel: String,
    pub veld: String,
    #[serde(default)]
    pub naam: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inlogstap: Option<Inlogstap>,
}

/// A simulated login step, as an accredited service such as eHerkenning
/// offers one (`crate::inlogstap`). The applicant gives a user name and the
/// password of the PoC; the cell `cel` answers the output `toegang`
/// (`<regelwerk>#<article>#<output>`, a boolean) of an article of its own
/// policy, with the parameters `gebruikersnaam` and `dienst` and the day of
/// the login. The other outputs of that article are the claims of the
/// assertion. When it grants access, the cell records [`Inloggen::feit`] with
/// those claims; when not, it records nothing. `dienst` is the service the
/// applicant logs in for. `middel`, the fact of a means of login the cell
/// issued (`<regelwerk>#<article>#<fact>` with a field `gebruikersnaam`),
/// names the user names the login screen lists.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Inlogstap {
    pub cel: String,
    pub toegang: String,
    pub dienst: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub middel: Option<String>,
}

impl Casus {
    /// Each cell of the case by its directory under `cells/`, with what it
    /// records before the first scenario.
    fn begins(&self) -> impl Iterator<Item = (&str, &Begin)> {
        std::iter::once((self.cel.as_str(), self.begin.as_ref()))
            .chain(
                self.andere_cellen
                    .iter()
                    .map(|a| (a.cel.as_str(), a.begin.as_ref())),
            )
            .filter_map(|(cel, begin)| Some((cel, begin?)))
    }

    /// The regelwerken the case file itself names a fact or an output of:
    /// what its cells record before the first scenario, and its login
    /// ([`Inloggen`]). They are in the case whether or not its law reaches
    /// them.
    fn noemt(&self) -> impl Iterator<Item = &str> {
        let begin = self
            .begins()
            .flat_map(|(_, begin)| &begin.executogrammen)
            .map(|e| e.feit.as_str());
        let inloggen = self.inloggen.iter().flat_map(|i| {
            std::iter::once(i.feit.as_str()).chain(
                i.inlogstap
                    .iter()
                    .flat_map(|s| std::iter::once(s.toegang.as_str()).chain(s.middel.as_deref())),
            )
        });
        begin
            .chain(inloggen)
            .filter_map(|verwijzing| verwijzing.split_once('#').map(|(id, _)| id))
    }

    /// The executogram of the begin of `cel` that carries `kenmerk`, with
    /// its place in that begin: the place of its record in the cell's
    /// chronicle, which starts with its begin.
    pub fn met_kenmerk(&self, cel: &str, kenmerk: &str) -> Option<(usize, &BeginExecutogram)> {
        self.begins()
            .filter(|(c, _)| *c == cel)
            .flat_map(|(_, begin)| begin.executogrammen.iter().enumerate())
            .find(|(_, e)| e.kenmerk.as_deref() == Some(kenmerk))
    }

    /// That every reference to an earlier record names one: a kenmerk is
    /// unique within the case, an executogram of a begin refers to an
    /// earlier one of that begin, and a step refers to the record of an
    /// earlier step of its scenario or, for a record step, to one in the
    /// begin of the cell that records it. A record step refers to a
    /// decision or another record, never to a submission. Only a record
    /// step, a decision step and a generic step give their record a
    /// kenmerk.
    pub fn verwijzingen_kloppen(&self) -> Result<()> {
        self.inlogstap_instelling_klopt()?;
        let begin = self.begin_verwijzingen_kloppen()?;
        for scenario in &self.scenarios {
            self.stappen_verwijzingen_kloppen(scenario, &begin)?;
        }
        Ok(())
    }

    fn fout<T>(&self, m: &str) -> Result<T> {
        Err(Error::Setup(format!("case '{}': {m}", self.id)))
    }

    /// The references within each begin, and the kenmerken the begins give.
    fn begin_verwijzingen_kloppen(&self) -> Result<BTreeSet<&str>> {
        let mut gezien = BTreeSet::new();
        for (cel, begin) in self.begins() {
            let mut eerder = BTreeSet::new();
            for e in &begin.executogrammen {
                if let Some(naar) = &e.verwijst_naar
                    && !eerder.contains(naar.as_str())
                {
                    return self.fout(&format!(
                        "the begin of '{cel}' refers to '{naar}', which is the kenmerk of no \
                         earlier executogram of that begin"
                    ));
                }
                if let Some(k) = &e.kenmerk {
                    if !gezien.insert(k.as_str()) {
                        return self.fout(&format!("the kenmerk '{k}' is given twice"));
                    }
                    eerder.insert(k.as_str());
                }
            }
        }
        Ok(gezien)
    }

    /// The references of the steps of `scenario`, with `begin` the
    /// kenmerken of the begins.
    fn stappen_verwijzingen_kloppen(
        &self,
        scenario: &Scenario,
        begin: &BTreeSet<&str>,
    ) -> Result<()> {
        // Per kenmerk of an earlier step, that step's kind and cell.
        let mut stappen: BTreeMap<&str, EerdereStap<'_>> = BTreeMap::new();
        // The play date of the step before.
        let mut dag = self.speeldatum;
        for stap in &scenario.stappen {
            let Stap::Handeling(h) = stap else { continue };
            let waar = format!("a step of the scenario '{}'", scenario.naam);
            self.antwoorden_kloppen(h, &waar)?;
            if h.stap == Soort::Toetsen {
                self.toetsstap_klopt(h, dag, &waar)?;
            }
            if h.stap == Soort::Inloggen {
                self.inlogstap_klopt(h, &waar)?;
            }
            if let Some(d) = h.datum {
                dag = d;
            }
            if h.stap.is_generiek() {
                self.generieke_stap_klopt(h, &stappen, &waar)?;
            } else {
                self.stap_klopt(h, &stappen, &waar)?;
            }
            if let Some(k) = &h.kenmerk {
                if begin.contains(k.as_str()) {
                    return self.fout(&format!(
                        "{waar} gives the kenmerk '{k}', which an executogram of a begin gives"
                    ));
                }
                let eerder = EerdereStap {
                    soort: h.stap,
                    artikel: h.artikel.as_deref(),
                    cel: self.cel_van_stap(h, &stappen),
                };
                if stappen.insert(k.as_str(), eerder).is_some() {
                    return self.fout(&format!("{waar} gives the kenmerk '{k}' twice"));
                }
            }
            // After the step's own kenmerk: an answer is asked once the step
            // is done, so it may name the step's own record.
            self.antwoord_kenmerken_kloppen(h, scenario, &stappen, &waar)?;
        }
        Ok(())
    }

    /// A check step (`toetsen`) only checks answers, on a day of its own: it
    /// names its play date, no earlier than `vorige`, the play date of the
    /// step before, and it acts on nothing and fills in nothing.
    fn toetsstap_klopt(&self, h: &Handeling, vorige: NaiveDate, waar: &str) -> Result<()> {
        match h.datum {
            None => {
                return self.fout(&format!(
                    "{waar} is a check step (toetsen) without the day it checks on (datum)"
                ));
            }
            Some(d) if d < vorige => {
                return self.fout(&format!(
                    "{waar} is a check step (toetsen) on {d}, before the play date {vorige} of \
                     the step before it"
                ));
            }
            Some(_) => {}
        }
        if h.antwoorden.is_empty() {
            return self.fout(&format!(
                "{waar} is a check step (toetsen) without answers to check (antwoorden)"
            ));
        }
        let handelt = h.cel.is_some()
            || h.feit.is_some()
            || h.verwijst_naar.is_some()
            || !h.invoer.is_empty()
            || h.uitkomst.is_some()
            || !h.uitvoer.is_empty();
        if handelt {
            return self.fout(&format!(
                "{waar} is a check step (toetsen) that names a cell, a fact, a record, values \
                 or an outcome; a check step only checks answers (antwoorden)"
            ));
        }
        Ok(())
    }

    /// The login step of the case, if it has one, names another cell of the
    /// case, and its access output and means of login have the form
    /// `<regelwerk>#<article>#<name>`. Whether they exist, the cell says when
    /// it answers.
    fn inlogstap_instelling_klopt(&self) -> Result<()> {
        let Some(stap) = self.inloggen.as_ref().and_then(|i| i.inlogstap.as_ref()) else {
            return Ok(());
        };
        if !self.andere_cellen.iter().any(|a| a.cel == stap.cel) {
            return self.fout(&format!(
                "the login step names the cell '{}', which is no other cell of the case",
                stap.cel
            ));
        }
        for (wat, bron) in std::iter::once(("toegang", &stap.toegang))
            .chain(stap.middel.iter().map(|m| ("middel", m)))
        {
            if bron.split('#').count() != 3 || bron.split('#').any(str::is_empty) {
                return self.fout(&format!(
                    "the login step gives as {wat} '{bron}', which is no \
                     <regelwerk>#<article>#<name>"
                ));
            }
        }
        Ok(())
    }

    /// A login step (`inloggen`) logs in through the case's login step
    /// ([`Inlogstap`]): it names the user name under `invoer`, and at most the
    /// password and the service besides, and acts on nothing else. It
    /// expects no outcome, or that the login is refused.
    fn inlogstap_klopt(&self, h: &Handeling, waar: &str) -> Result<()> {
        if self
            .inloggen
            .as_ref()
            .and_then(|i| i.inlogstap.as_ref())
            .is_none()
        {
            return self.fout(&format!(
                "{waar} is a login step (inloggen), but the case has no login step \
                 (inloggen.inlogstap)"
            ));
        }
        if !h.invoer.get("gebruikersnaam").is_some_and(Value::is_string) {
            return self.fout(&format!(
                "{waar} is a login step (inloggen) without the user name it logs in with \
                 (invoer.gebruikersnaam)"
            ));
        }
        if let Some(ander) = h
            .invoer
            .keys()
            .find(|k| !["gebruikersnaam", "wachtwoord", "dienst"].contains(&k.as_str()))
        {
            return self.fout(&format!(
                "{waar} is a login step (inloggen) with '{ander}'; it takes only \
                 gebruikersnaam, wachtwoord and dienst"
            ));
        }
        let handelt = h.cel.is_some()
            || h.feit.is_some()
            || h.verwijst_naar.is_some()
            || !h.uitvoer.is_empty();
        if handelt {
            return self.fout(&format!(
                "{waar} is a login step (inloggen) that names a cell, a fact, a record or \
                 outputs; a login step only logs in"
            ));
        }
        if h.uitkomst.is_some_and(|u| u != Uitkomst::Geweigerd) {
            return self.fout(&format!(
                "{waar} is a login step (inloggen) that expects an outcome other than \
                 geweigerd"
            ));
        }
        Ok(())
    }

    /// Each kenmerk a parameter of an answer of `h` names (`{kenmerk: ...}`,
    /// [`Antwoord::kenmerken`]) is that of this step or an earlier step of
    /// `scenario`, in `stappen`.
    fn antwoord_kenmerken_kloppen(
        &self,
        h: &Handeling,
        scenario: &Scenario,
        stappen: &BTreeMap<&str, EerdereStap<'_>>,
        waar: &str,
    ) -> Result<()> {
        for k in h.antwoorden.iter().flat_map(Antwoord::kenmerken) {
            if stappen.contains_key(k) {
                continue;
            }
            let later = scenario
                .stappen
                .iter()
                .any(|s| matches!(s, Stap::Handeling(l) if l.kenmerk.as_deref() == Some(k)));
            let wat = if later {
                "the kenmerk of a later step; an answer can only name a record made by then"
            } else {
                "the kenmerk of no step of that scenario"
            };
            return self.fout(&format!(
                "{waar} expects an answer whose parameters name '{k}', which is {wat}"
            ));
        }
        Ok(())
    }

    /// A generic step names what it acts on: its article, or the record of
    /// an earlier step of `stappen`.
    fn generieke_stap_klopt(
        &self,
        h: &Handeling,
        stappen: &BTreeMap<&str, EerdereStap<'_>>,
        waar: &str,
    ) -> Result<()> {
        for naar in [&h.verwijst_naar, &h.na].into_iter().flatten() {
            if !stappen.contains_key(naar.as_str()) {
                return self.fout(&format!(
                    "{waar} refers to '{naar}', which is the kenmerk of no earlier step of that \
                     scenario"
                ));
            }
        }
        let ontbreekt = match h.stap {
            Soort::Indienen | Soort::Ambtshalve if h.artikel.is_none() => {
                Some("the article it acts under")
            }
            Soort::Beslissen | Soort::Afschrift if h.verwijst_naar.is_none() => {
                Some("the record it acts on (verwijst_naar)")
            }
            _ => None,
        };
        if let Some(wat) = ontbreekt {
            return self.fout(&format!("{waar} is a step {:?} without {wat}", h.stap));
        }
        let te_veel = match h.stap {
            Soort::Beslissen | Soort::Afschrift if h.artikel.is_some() => {
                Some("an article: the record it acts on says which")
            }
            Soort::Indienen | Soort::Ambtshalve | Soort::Afschrift if h.na.is_some() => {
                Some("`na`: only a decision is taken again after a record")
            }
            _ => None,
        };
        if let Some(wat) = te_veel {
            return self.fout(&format!("{waar} is a step {:?} with {wat}", h.stap));
        }
        Ok(())
    }

    /// The cell whose chronicle holds the record of the step `h`, where the
    /// case file says so: the cell a record step records in, and the case's
    /// own cell for a decision on a submission under the case's article
    /// ([`Casus::artikel`]), whose cell the case is. Which cell decides on
    /// another submission the law says, and the cell checks it when the step
    /// plays.
    fn cel_van_stap<'c>(
        &'c self,
        h: &'c Handeling,
        stappen: &BTreeMap<&str, EerdereStap<'c>>,
    ) -> Option<&'c str> {
        match h.stap {
            Soort::Vastleggen => self.vastleggende_cel(h),
            Soort::Beslissen => {
                let op = stappen.get(h.verwijst_naar.as_deref()?)?;
                (op.soort == Soort::Indienen && op.artikel == Some(self.artikel.as_str()))
                    .then_some(self.cel.as_str())
            }
            _ => None,
        }
    }

    /// A step that is not generic: only a record step gives a kenmerk and
    /// refers, to the record of an earlier step of `stappen` that is no
    /// submission, or to one in the begin of the cell that records it.
    fn stap_klopt(
        &self,
        h: &Handeling,
        stappen: &BTreeMap<&str, EerdereStap<'_>>,
        waar: &str,
    ) -> Result<()> {
        if h.na.is_some() || h.artikel.is_some() {
            return self.fout(&format!(
                "{waar} gives an article or `na`; only a generic step (indienen, beslissen, \
                 ambtshalve, afschrift) does"
            ));
        }
        if h.kenmerk.is_some() && h.stap != Soort::Vastleggen {
            return self.fout(&format!(
                "{waar} gives a kenmerk; only a generic step or a record step (vastleggen) does"
            ));
        }
        let Some(naar) = &h.verwijst_naar else {
            return Ok(());
        };
        if h.stap != Soort::Vastleggen {
            return self.fout(&format!(
                "{waar} refers to '{naar}', but only a record step (vastleggen) or a generic \
                 step refers to an earlier record"
            ));
        }
        let Some(cel) = self.vastleggende_cel(h) else {
            return self.fout(&format!(
                "{waar} refers to '{naar}', but names no cell of the case that records it"
            ));
        };
        match stappen.get(naar.as_str()) {
            Some(EerdereStap {
                soort: Soort::Indienen,
                ..
            }) => self.fout(&format!(
                "{waar} refers to '{naar}', the kenmerk of a submission; a fact refers to a \
                 decision or to another record, since one that refers to a submission would \
                 read as a decision on it"
            )),
            // A decision of the case's cell or a record of a known cell is in
            // that cell's chronicle; which cell a generic step acts in, the
            // law says, and the cell checks it when the step plays.
            Some(EerdereStap {
                cel: Some(ander), ..
            }) if *ander != cel => self.fout(&format!(
                "{waar} refers to '{naar}', a record in the chronicle of '{ander}'; a fact \
                 refers to a record in the chronicle of the cell that records it, '{cel}'"
            )),
            Some(_) => Ok(()),
            None if self.met_kenmerk(cel, naar).is_some() => Ok(()),
            None => self.fout(&format!(
                "{waar} refers to '{naar}', which is the kenmerk of no earlier step of that \
                 scenario and of no executogram in the begin of '{cel}'"
            )),
        }
    }

    /// The cell that the record step `h` records in: the one it names, or
    /// without one the case's own cell. `None` when it names a cell that is
    /// not of the case.
    pub fn vastleggende_cel<'c>(&'c self, h: &'c Handeling) -> Option<&'c str> {
        self.cel_van(h.cel.as_deref())
    }

    /// The cell `cel` names, or without one the case's own cell. `None`
    /// when it names a cell that is not of the case.
    pub fn cel_van<'c>(&'c self, cel: Option<&'c str>) -> Option<&'c str> {
        match cel {
            None => Some(&self.cel),
            Some(c) if c == self.cel || self.andere_cellen.iter().any(|a| a.cel == c) => Some(c),
            Some(_) => None,
        }
    }

    /// Each answer the step `h` expects names a cell of the case and an
    /// output as `<regelwerk>#<article>#<output>`.
    fn antwoorden_kloppen(&self, h: &Handeling, waar: &str) -> Result<()> {
        for a in &h.antwoorden {
            if self.cel_van(a.cel.as_deref()).is_none() {
                return self.fout(&format!(
                    "{waar} expects an answer of '{}', which is no cell of the case",
                    a.cel.as_deref().unwrap_or_default()
                ));
            }
            if a.bron.split('#').count() != 3 || a.bron.split('#').any(str::is_empty) {
                return self.fout(&format!(
                    "{waar} expects an answer of '{}', which is no \
                     <regelwerk>#<article>#<output>",
                    a.bron
                ));
            }
        }
        Ok(())
    }
}

/// A step of a scenario that gave its record a kenmerk: its kind, the
/// article it acted under if it names one, and the cell whose chronicle
/// holds that record where the case file says so
/// ([`Casus::cel_van_stap`]).
#[derive(Debug, Clone, Copy)]
struct EerdereStap<'c> {
    soort: Soort,
    artikel: Option<&'c str>,
    cel: Option<&'c str>,
}

/// Another cell of the case: its directory under `cells/` of the corpus, its name
/// as the visitor reads it, and what it records before the first scenario.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AndereCel {
    pub cel: String,
    pub cel_naam: String,
    #[serde(default)]
    pub begin: Option<Begin>,
}

/// What the cell records before the first scenario, on `datum`:
/// executograms (RFC-051), such as where a school is established. The law
/// asks for these, but no step of the process records them, so the case
/// file gives them. The cell checks them as any other
/// step.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Begin {
    pub datum: NaiveDate,
    #[serde(default)]
    pub executogrammen: Vec<BeginExecutogram>,
}

/// An executogram of the fact `feit` (`<regulation>#<article>#<fact>`, a
/// fact the article requires), with the values `velden`, recorded on
/// `datum`, or else on the day of its [`Begin`].
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BeginExecutogram {
    pub feit: String,
    pub velden: Map<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datum: Option<NaiveDate>,
    /// The name the case gives this record, so that a later fact can refer
    /// to it ([`BeginExecutogram::verwijst_naar`],
    /// [`Handeling::verwijst_naar`]). The record's id only exists once the
    /// cell records it, so the case file cannot name that. Unique within
    /// the case.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kenmerk: Option<String>,
    /// The [`BeginExecutogram::kenmerk`] of an earlier executogram of the
    /// same [`Begin`] that this record is about (`refers_to`, schema
    /// v0.8.17), such as the registration a correction corrects.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verwijst_naar: Option<String>,
}

/// Which outputs of a decision on a submission against a decision say how
/// it went ([`Casus::oordelen`]).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Oordeel {
    /// The output that says whether the submission was admissible.
    pub ontvankelijk: String,
    /// The output that says whether it was well founded: the contested
    /// decision is revoked.
    pub gegrond: String,
}

/// Fictional values the forms start with while the visitor follows a
/// scenario, with the values of its step over them ([`Handeling::invoer`]);
/// in free play a form starts empty. Which fields there are, the law says;
/// these only fill them.
///
/// Both maps are keyed by an article, `<law>#<article>`, as the law names
/// it: `indieningen` by the article that establishes a submission (the
/// fields of its form), `besluiten` by the article whose decision a
/// submission asks for or that a cell takes ex officio (the findings of its
/// form). One article may be both, as Awb 7:11 establishes the objection and
/// takes the decision on it; the two maps keep them apart.
/// [`Voorbeeld::klopt`] checks each key against what the law of the case
/// establishes.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Voorbeeld {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub indieningen: BTreeMap<String, Map<String, Value>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub besluiten: BTreeMap<String, Map<String, Value>>,
}

impl Voorbeeld {
    /// The example fields of the submission under `artikel`, or none.
    pub fn indiening(&self, artikel: &str) -> Map<String, Value> {
        self.indieningen.get(artikel).cloned().unwrap_or_default()
    }

    /// The example findings of the decision under `artikel`, or none.
    pub fn besluit(&self, artikel: &str) -> Map<String, Value> {
        self.besluiten.get(artikel).cloned().unwrap_or_default()
    }

    /// Each key names what the law of the case establishes (`afleiding`):
    /// a key of `indieningen` a submission, a key of `besluiten` the
    /// article that decides on one or that a cell takes ex officio. A key
    /// that names nothing would fill no form, and say so nowhere.
    ///
    /// # Errors
    ///
    /// The first key that names nothing, with the case `casus`.
    pub fn klopt(&self, casus: &str, afleiding: &Afleiding) -> Result<()> {
        if let Some(k) = self
            .indieningen
            .keys()
            .find(|k| afleiding.indiening(k).is_none())
        {
            return Err(Error::Setup(format!(
                "case '{casus}': voorbeeld.indieningen names '{k}', which establishes no \
                 submission of the case"
            )));
        }
        let besluit = |k: &str| {
            afleiding.indieningen.iter().any(|i| i.besluit == k)
                || afleiding.ambtshalve.iter().any(|a| a.artikel == k)
        };
        if let Some(k) = self.besluiten.keys().find(|k| !besluit(k)) {
            return Err(Error::Setup(format!(
                "case '{casus}': voorbeeld.besluiten names '{k}', which takes no decision of \
                 the case"
            )));
        }
        Ok(())
    }
}

/// A scenario: the steps in order, and what the visitor sees at the end.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub naam: String,
    /// The scenario in one sentence, as the demo cards on the choice screen
    /// show it; only the scenarios of the demo appear there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub samenvatting: Option<String>,
    pub stappen: Vec<Stap>,
    pub eind: String,
}

/// A step of a scenario: an action with its values and text ([`Handeling`]),
/// or a line of text. The guide beside the page
/// (frontend/src/scenarioGuides.js) shows the actions as its steps, for a
/// case of this crate and a case from a source alike, and a line of text as
/// an instruction with the next action, or, after the last action, with the
/// end of the scenario. A scenario of text alone has no guide.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum Stap {
    Handeling(Box<Handeling>),
    Tekst(String),
}

/// A string is a step as text; anything else must be an action, and a
/// mistake in one says which field, where an untagged enum would only say
/// that no variant matched.
impl<'de> Deserialize<'de> for Stap {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        match Value::deserialize(d)? {
            Value::String(tekst) => Ok(Self::Tekst(tekst)),
            v => serde_json::from_value(v)
                .map(|h| Self::Handeling(Box::new(h)))
                .map_err(serde::de::Error::custom),
        }
    }
}

/// One action of a scenario: what the visitor does, on which play date,
/// with which values, and what the scenario expects of it.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Handeling {
    pub stap: Soort,
    /// For [`Soort::Indienen`] and [`Soort::Ambtshalve`]: the article the
    /// step acts under, `<law>#<article>`. What kind of submission it makes
    /// (an application, an objection, an appeal) is the law's: the kind
    /// that article `produces`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artikel: Option<String>,
    /// The name the scenario gives the record this step makes, so that a
    /// later step can act on it ([`Handeling::verwijst_naar`]). Unique
    /// within the scenario, and no kenmerk of a [`Begin`]. A generic step
    /// ([`Soort::is_generiek`]) and a record step ([`Soort::Vastleggen`])
    /// give one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kenmerk: Option<String>,
    /// For [`Soort::Beslissen`]: the [`Handeling::kenmerk`] of a later
    /// record that refers to the last decision on the submission, such as
    /// the receipt of a judgment that annulled it; the decision is then
    /// taken once more, after it (`Cell::decide_after`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub na: Option<String>,
    /// The title of the step in the guide; without one, the guide names it
    /// after its kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub titel: Option<String>,
    /// The play date of this step; without one, the step plays on the date
    /// of the step before it, or on [`Casus::speeldatum`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datum: Option<NaiveDate>,
    /// For [`Soort::Vastleggen`]: the cell that records, another cell of
    /// the case or the case's own, and the fact it records
    /// (`<regulation>#<article>#<fact>`). Without a cell, the case's own
    /// cell records ([`Casus::vastleggende_cel`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cel: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feit: Option<String>,
    /// For [`Soort::Vastleggen`]: the record this fact is about
    /// (`refers_to`, schema v0.8.17), in the chronicle of the cell that
    /// records it. That is the record of an earlier step of the scenario
    /// by its [`Handeling::kenmerk`], such as the decision a payment is
    /// made on, or one in that cell's [`Begin`] by its
    /// [`BeginExecutogram::kenmerk`], such as the registration a correction
    /// corrects. Never a submission: a record that refers to one reads as a
    /// decision on it. For a generic step ([`Soort::is_generiek`]): the
    /// [`Handeling::kenmerk`] of an earlier step of the scenario whose
    /// record this step acts on: the decision a submission refers to, the
    /// submission a decision is taken on, the record an ex officio decision
    /// is about, or the decision a copy is sent of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verwijst_naar: Option<String>,
    /// The values the step fills in, under the names the law gives the
    /// fields and findings. A form starts from the case's
    /// [`Voorbeeld`] for its kind and takes these over it.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub invoer: Map<String, Value>,
    /// What the step comes to, where the scenario expects something.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uitkomst: Option<Uitkomst>,
    /// Outputs of the decision the step takes, by name, with the value the
    /// scenario expects, such as an amount: of the decision itself, or of
    /// the new decision a decision on objection takes in its place.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub uitvoer: Map<String, Value>,
    /// Answers a cell of the case gives once the step is done, on its play
    /// date, with the value the scenario expects ([`Antwoord`]), such as
    /// what a payment leaves outstanding: an answer of a reduction, which no
    /// decision holds. A check step ([`Soort::Toetsen`]) has these and
    /// nothing else.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub antwoorden: Vec<Antwoord>,
    /// What happens in the case at this step, in one sentence, as the guide
    /// shows it above what the visitor does. Optional, so a source without
    /// it still loads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verhaal: Option<String>,
    /// What the visitor does, in one sentence, where it differs from what
    /// the guide says for every step of this kind; and what they see once
    /// it is done. The guide lists the values of `invoer` below `tekst`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tekst: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gezien: Option<String>,
}

/// An answer a scenario expects of a cell: the output `bron`
/// (`<regelwerk>#<article>#<output>`) as the cell computes it on the play
/// date of the step (`Cell::consult`), with the parameters `invoer`. The
/// source is a law or the cell's own policy, never a reduction: a cell takes
/// what a reduction gives only through a binding (RFC-056). Without `cel`,
/// the case's own cell answers. A parameter written as `{kenmerk: <naam>}`
/// takes the id of the record of that step of the scenario
/// ([`Antwoord::kenmerken`]).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Antwoord {
    pub bron: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cel: Option<String>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub invoer: Map<String, Value>,
    pub verwacht: Value,
}

impl Antwoord {
    /// The kenmerken the parameters of the answer name: a parameter written
    /// as `{kenmerk: <naam>}` takes the id of the record of the step of the
    /// scenario with that kenmerk, such as the decision whose balance the
    /// answer gives.
    pub fn kenmerken(&self) -> impl Iterator<Item = &str> {
        self.invoer.values().filter_map(kenmerk_van)
    }
}

/// The kenmerk `waarde` names when it is written as `{kenmerk: <naam>}`, a
/// reference to the record of a step of the scenario.
pub fn kenmerk_van(waarde: &Value) -> Option<&str> {
    waarde
        .as_object()
        .filter(|o| o.len() == 1)?
        .get("kenmerk")?
        .as_str()
}

/// What a visitor does in a step.
///
/// The first four are generic: they name no step of a procedure, and the
/// law says what each does, under the article the step names or on the
/// record it refers to. An application, an objection and an appeal are each
/// a submission ([`Soort::Indienen`]) under the article that establishes
/// it; which of these it is, the law says (`produces`), not the step. The
/// others act on no submission: a record, a login, a check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Soort {
    /// A submission under [`Handeling::artikel`], referring to the decision
    /// [`Handeling::verwijst_naar`] names, if any.
    Indienen,
    /// A decision on the submission [`Handeling::verwijst_naar`] names,
    /// under the article that submission asks a decision of.
    Beslissen,
    /// A decision under [`Handeling::artikel`] on no submission, about the
    /// record [`Handeling::verwijst_naar`] names, if any.
    Ambtshalve,
    /// The cell that took the decision [`Handeling::verwijst_naar`] names
    /// sends a copy of it to the cell whose decision it concerns.
    Afschrift,
    /// A cell of the case records a fact (RFC-051): another cell, such as
    /// the GGD an advice, or the case's own cell, such as the authority
    /// that records a payment on its decision.
    Vastleggen,
    /// The applicant logs in through the case's login step
    /// ([`Inlogstap`]), with the user name under [`Handeling::invoer`]. What
    /// the login asserts holds for the steps after it, until the next login
    /// step.
    Inloggen,
    /// Nothing is done: on the step's play date the scenario checks the
    /// answers it expects of a cell ([`Handeling::antwoorden`]), such as the
    /// interest that is due the day after a payment came too late.
    Toetsen,
}

impl Soort {
    /// Whether this is a generic step, which names no step of a procedure.
    pub fn is_generiek(self) -> bool {
        matches!(
            self,
            Self::Indienen | Self::Beslissen | Self::Ambtshalve | Self::Afschrift
        )
    }
}

/// What a step comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Uitkomst {
    /// The decision grants what was asked ([`Casus::uitkomst`]).
    Toegewezen,
    Afgewezen,
    /// The decision on objection revokes the contested decision.
    Gegrond,
    Ongegrond,
    NietOntvankelijk,
    /// The cell refuses the step and records nothing.
    Geweigerd,
}

/// The cases in `dir`, one per `<id>.yaml`, in the order of their ids, read
/// through `files`. Beside a case file may be a directory `<id>/` with the
/// case's own regelwerken ([`EIGEN`]); such regelwerken without a case file
/// beside them are an error, since they would count for no case. Other
/// directories under `dir` are ignored.
pub fn casussen(files: &dyn Files, dir: &Path) -> Result<Vec<Casus>> {
    let entries = files.entries(dir)?;
    let mut paths: Vec<PathBuf> = entries
        .iter()
        .filter(|p| p.extension().is_some_and(|x| x == "yaml"))
        .cloned()
        .collect();
    paths.sort();
    if let Some(los) = entries
        .iter()
        .find(|p| files.is_dir(&p.join(EIGEN)) && !paths.contains(&p.with_extension("yaml")))
    {
        return Err(Error::Setup(format!(
            "{}: a directory of its own regelwerken, but no case {}.yaml beside it",
            los.display(),
            los.file_name().unwrap_or_default().to_string_lossy()
        )));
    }
    let mut uit = Vec::new();
    for path in paths {
        let mut casus: Casus = serde_yaml_ng::from_str(&files.read(&path)?)
            .map_err(|e| Error::Setup(format!("{}: {e}", path.display())))?;
        casus.id = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        uit.push(casus);
    }
    if uit.is_empty() {
        return Err(Error::Setup(format!("no case in {}", dir.display())));
    }
    Ok(uit)
}

/// Where in its directory under `casussen/` a case keeps its own regelwerken.
pub const EIGEN: &str = "regulation/nl";

/// The directory, relative to the root, of the regelwerken of the case `id`
/// alone.
pub fn eigen_map(id: &str) -> String {
    format!("casussen/{id}/{EIGEN}")
}

/// One regelwerk in the corpus: where it is and its versions, each as its
/// YAML and parsed.
#[derive(Debug, Clone)]
pub struct Regelwerk {
    /// Its directory, relative to its root: under `regulation/nl`, such as
    /// `regulation/nl/wet/leerplichtwet_1969`, under the own regelwerken of
    /// a case (`casussen/<id>/regulation/nl/...`), or for a reduction with its
    /// cell (`cells/<cel>/reductions/<$id>`) or with none
    /// (`cells/reductions/<$id>`).
    pub map: String,
    /// The root it was read from: the repository's `corpus`, or a source.
    pub wortel: PathBuf,
    /// For a reduction with its cell: that cell, by the name of its
    /// directory. Where a reduction sits says whose it is.
    pub houder: Option<String>,
    pub versies: Vec<(String, ArticleBasedLaw)>,
}

impl Regelwerk {
    pub fn id(&self) -> &str {
        &self.versies[0].1.id
    }

    /// Every article of every version.
    fn artikelen(&self) -> impl Iterator<Item = &Article> {
        self.versies.iter().flat_map(|(_, law)| &law.articles)
    }

    /// The newest version.
    fn nieuwste(&self) -> &ArticleBasedLaw {
        &self.versies[self.versies.len() - 1].1
    }

    fn is_reductie(&self) -> bool {
        self.nieuwste().regulatory_layer == RegulatoryLayer::Reductie
    }

    /// Where it is, for a message: `<root>/<map>`.
    pub fn pad(&self) -> String {
        format!("{}/{}", self.wortel.display(), self.map)
    }
}

/// Where in a root a directory of regelwerken is: regulation, or the
/// reductions of a cell or of none.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Plek {
    Regelgeving,
    Reducties(Option<String>),
}

/// Every regelwerk of each root, read once at the start: the regulation
/// under `regulation/nl` and under the own directory of each case
/// (`casussen/<id>/regulation/nl`), and the reductions with their cell
/// (`cells/<cel>/reductions`) or with none (`cells/reductions`). The
/// derivation looks across all of them for what acts on a case's
/// regelwerken, so the whole corpus has to parse, and a new regelwerk that
/// implements an open term of the Awb, or hooks on every decision, joins
/// every case, and the tests on the derivation and on the image fail.
#[derive(Debug, Clone, Default)]
pub struct Regelwerken {
    werken: Vec<Regelwerk>,
    /// What loading set aside: a `$id` of a later root that an earlier one
    /// already holds.
    pub meldingen: Vec<String>,
}

impl Regelwerken {
    /// A service with every version of these regelwerken: what each item an
    /// article produces is to its procedure follows from the template the
    /// procedure follows, which another regelwerk may define (RFC-062), so
    /// the engine says it.
    fn dienst(&self) -> Result<LawExecutionService> {
        let mut service = LawExecutionService::new();
        for werk in &self.werken {
            for (yaml, _) in &werk.versies {
                service.load_law(yaml)?;
            }
        }
        Ok(service)
    }

    /// Read every directory of regelwerken of each of `roots` that holds
    /// versions (`<date>.yaml`), through `files`; its `scenarios` are no
    /// versions. A root without them adds nothing. Two directories of one
    /// root with the same `$id` are an error: neither is the one the corpus
    /// means. Across roots the first wins, such as this crate's corpus
    /// over a source, and [`Regelwerken::meldingen`] says which it set
    /// aside.
    ///
    /// A `REDUCTIE` sits in a directory of reductions, named by its `$id`,
    /// and nothing else does; a reduction under `regulation/nl` is an
    /// error. A reduction of one cell that reads one of another cell is an
    /// error too: the reduction it calls would read the chronicle of the
    /// cell that runs it, not of its own.
    pub fn load(files: &dyn Files, roots: &[PathBuf]) -> Result<Self> {
        let mut uit = Self::default();
        for root in roots {
            let mut eigen: Vec<Regelwerk> = Vec::new();
            for werk in Self::uit_wortel(files, root)? {
                if let Some(ander) = eigen.iter().find(|w| w.id() == werk.id()) {
                    return Err(Error::Setup(format!(
                        "'{}' is in both {} and {}",
                        werk.id(),
                        ander.pad(),
                        werk.pad()
                    )));
                }
                eigen.push(werk);
            }
            for werk in eigen {
                if let Some(ander) = uit.get(werk.id()) {
                    uit.meldingen.push(format!(
                        "'{}' in {} is also in {}; the app runs the latter",
                        werk.id(),
                        werk.pad(),
                        ander.pad()
                    ));
                    continue;
                }
                uit.werken.push(werk);
            }
        }
        uit.geen_reductie_van_een_andere_cel()?;
        Ok(uit)
    }

    /// The directories of regelwerken of `root`, each with its place.
    fn mappen(files: &dyn Files, root: &Path) -> Result<Vec<(PathBuf, Plek)>> {
        let mut uit = Vec::new();
        let mut regulation = vec![root.join("regulation/nl")];
        let casussen = root.join("casussen");
        if files.is_dir(&casussen) {
            for casus in files.entries(&casussen)? {
                regulation.push(casus.join(EIGEN));
            }
        }
        for dir in regulation.into_iter().filter(|d| files.is_dir(d)) {
            let mut mappen = Vec::new();
            verzamel(files, &dir, &mut mappen)?;
            uit.extend(mappen.into_iter().map(|m| (m, Plek::Regelgeving)));
        }
        let cells = root.join("cells");
        if files.is_dir(&cells) {
            for cel in files.entries(&cells)? {
                let (dir, houder) = if identity::is_shared_reductions(&cel) {
                    (cel.clone(), None)
                } else {
                    let naam = cel.file_name().map(|n| n.to_string_lossy().into_owned());
                    (cel.join(identity::REDUCTIONS), naam)
                };
                for id in identity::reductions(files, &dir)? {
                    uit.push((dir.join(id), Plek::Reducties(houder.clone())));
                }
            }
        }
        uit.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(uit)
    }

    fn uit_wortel(files: &dyn Files, root: &Path) -> Result<Vec<Regelwerk>> {
        let mut uit = Vec::new();
        for (map, plek) in Self::mappen(files, root)? {
            let mut paths: Vec<PathBuf> = files
                .entries(&map)?
                .into_iter()
                .filter(|p| p.extension().is_some_and(|x| x == "yaml"))
                // A dot-prefixed sidecar, such as `.enrichment-result.yaml`
                // beside a regelwerk of the corpus, is no version of it.
                .filter(|p| {
                    p.file_name()
                        .is_some_and(|n| !n.to_string_lossy().starts_with('.'))
                })
                .collect();
            if paths.is_empty() {
                continue;
            }
            paths.sort();
            let mut versies = Vec::new();
            for path in paths {
                let yaml = files.read(&path)?;
                // Parsed here, so a broken version names its file at the start.
                let law = ArticleBasedLaw::from_yaml_str(&yaml)
                    .map_err(|e| Error::Setup(format!("{}: {e}", path.display())))?;
                let reductie = law.regulatory_layer == RegulatoryLayer::Reductie;
                let waar = match (&plek, reductie) {
                    (Plek::Regelgeving, true) => Some(
                        "a REDUCTIE is no regulation: it sits with its cell \
                         (cells/<cel>/reductions/) or with none (cells/reductions/)",
                    ),
                    (Plek::Reducties(_), false) => {
                        Some("a directory of reductions holds only REDUCTIE")
                    }
                    _ => None,
                };
                if let Some(waarom) = waar {
                    return Err(Error::Setup(format!("{}: {waarom}", path.display())));
                }
                if matches!(plek, Plek::Reducties(_))
                    && map.file_name().is_none_or(|n| n != law.id.as_str())
                {
                    return Err(Error::Setup(format!(
                        "{}: the reduction '{}' sits in a directory named by its $id",
                        path.display(),
                        law.id
                    )));
                }
                versies.push((yaml, law));
            }
            let houder = match &plek {
                Plek::Reducties(houder) => houder.clone(),
                Plek::Regelgeving => None,
            };
            let map = map
                .strip_prefix(root)
                .map_err(|e| Error::Setup(e.to_string()))?
                .to_string_lossy()
                .replace('\\', "/");
            uit.push(Regelwerk {
                map,
                wortel: root.to_path_buf(),
                houder,
                versies,
            });
        }
        Ok(uit)
    }

    /// Refuse a reduction that reads a reduction of another cell: a
    /// reduction is applied to the chronicle of the cell that runs it.
    fn geen_reductie_van_een_andere_cel(&self) -> Result<()> {
        for werk in self.werken.iter().filter(|w| w.is_reductie()) {
            for id in leest(werk.artikelen()) {
                let Some(ander) = self.get(&id).filter(|a| a.is_reductie()) else {
                    continue;
                };
                if ander.houder.is_some() && ander.houder != werk.houder {
                    return Err(Error::Setup(format!(
                        "{} reads the reduction '{id}' of the cell '{}' ({}); a reduction reads \
                         only those of its own cell and those of none",
                        werk.pad(),
                        ander.houder.as_deref().unwrap_or_default(),
                        ander.pad()
                    )));
                }
            }
        }
        Ok(())
    }

    /// The regelwerken of `casus`: those in its corpus, its own, and the
    /// reductions of the cells it names. An entry of the corpus that holds
    /// no regelwerk, or that names the own regelwerken of a case, is an
    /// error: its own count already, and another's never.
    pub fn voor(&self, casus: &Casus) -> Result<Self> {
        let cellen: BTreeSet<&str> = std::iter::once(casus.cel.as_str())
            .chain(casus.andere_cellen.iter().map(|a| a.cel.as_str()))
            .collect();
        let eigen = format!("{}/", eigen_map(&casus.id));
        if let Some(fout) = casus.corpus.iter().find(|m| m.starts_with("casussen/")) {
            return Err(Error::Setup(format!(
                "case '{}': its corpus names '{fout}'; the own regelwerken of a case \
                 count only for that case, and without being named",
                casus.id
            )));
        }
        if let Some(los) = casus
            .corpus
            .iter()
            .find(|m| !self.werken.iter().any(|w| &w.map == *m))
        {
            return Err(Error::Setup(format!(
                "case '{}': its corpus names '{los}', which holds no regelwerk",
                casus.id
            )));
        }
        let werken = self
            .werken
            .iter()
            .filter(|w| {
                casus.corpus.contains(&w.map)
                    || w.map.starts_with(&eigen)
                    || w.houder.as_deref().is_some_and(|h| cellen.contains(h))
            })
            .cloned()
            .collect();
        Ok(Self {
            werken,
            meldingen: self.meldingen.clone(),
        })
    }

    pub fn get(&self, id: &str) -> Option<&Regelwerk> {
        self.werken.iter().find(|r| r.id() == id)
    }
}

fn verzamel(files: &dyn Files, dir: &Path, uit: &mut Vec<PathBuf>) -> Result<()> {
    for path in files.entries(dir)? {
        if files.is_dir(&path) && path.file_name().is_none_or(|n| n != "scenarios") {
            uit.push(path.clone());
            verzamel(files, &path, uit)?;
        }
    }
    Ok(())
}

/// What follows from the law for a case.
#[derive(Debug, Clone, Serialize)]
pub struct Afleiding {
    /// The law and article of the application.
    pub law: String,
    pub article: String,
    /// The article whose decision the application asks for (`requests`,
    /// RFC-045 §1): the application's own in the object form, or the article
    /// that its item names, which may be the application itself.
    pub decision_law: String,
    pub decision: String,
    /// Every submission the regelwerken of the case establish that a cell of
    /// the case decides on ([`Indiening`]): the application first, then the
    /// others by article. Which ones there are, and on what each refers to,
    /// follows from the law (`produces`, `requests`, `competent_authority`),
    /// not from the app: for the Awb that is the objection (7:11) and the
    /// appeal (8:70), the latter only in a case with a court.
    pub indieningen: Vec<Indiening>,
    /// The articles whose decision no submission of the regelwerken asks
    /// for, and that a cell of the case takes ex officio ([`Ambtshalve`]),
    /// such as a withdrawal.
    pub ambtshalve: Vec<Ambtshalve>,
    /// Who decides: the competent authority of the article that takes the
    /// decision, or else the holder of its rulework (RFC-002), as the app
    /// names it ("het hoofd", "het college van burgemeester en wethouders").
    pub rol: String,
    /// The regelwerken the cell runs, by `$id`, the article's law first.
    pub regelwerken: Vec<String>,
}

impl Afleiding {
    /// The submission established by `artikel` (`<law>#<article>`).
    pub fn indiening(&self, artikel: &str) -> Option<&Indiening> {
        self.indieningen.iter().find(|i| i.artikel == artikel)
    }

    /// The fact in which a cell records the receipt of a copy of a decision
    /// under `besluit` (`<law>#<article>`), when the law requires one: that
    /// of the submission asking for a decision under that article
    /// ([`Indiening::ontvangst`]). A decision without it is sent to no other
    /// cell (`kern::toezenden`).
    pub fn ontvangst_van(&self, besluit: &str) -> Option<&str> {
        self.indieningen
            .iter()
            .find(|i| i.besluit == besluit)
            .and_then(|i| i.ontvangst.as_deref())
    }
}

/// A submission a regelwerk of the case establishes, as the law makes it:
/// under which article, of which kind, which decision it asks for, and the
/// cell of the case that records it and decides on it.
#[derive(Debug, Clone, Serialize)]
pub struct Indiening {
    /// The article that establishes it, `<law>#<article>`.
    pub artikel: String,
    /// Its kind, as `produces` names it (`AANVRAAG`, `BEZWAAR`, `BEROEP`).
    pub soort: String,
    /// The article whose decision it asks for (`requests`).
    pub besluit: String,
    /// The cell that records it and decides on it: the one the competent
    /// authority of [`Indiening::besluit`] names, by its recording actor.
    pub cel: String,
    /// For a decision of another cell than the case's own: the fact in
    /// which the case's cell records the receipt of a copy of it
    /// (`<law>#<article>#<fact>`), when the law requires one whose
    /// parameters a copy holds ([`ontvangst`]).
    pub ontvangst: Option<String>,
}

/// An article whose decision a cell of the case takes ex officio: no
/// submission among the regelwerken of the case asks for it.
#[derive(Debug, Clone, Serialize)]
pub struct Ambtshalve {
    /// The article, `<law>#<article>`.
    pub artikel: String,
    /// The cell that takes it, by its recording actor.
    pub cel: String,
}

/// Derive from the law what `casus` needs, with its `cells`: its own and the
/// other cells of its sphere, whose reductions read regelwerken of their
/// own.
///
/// The regelwerken are those the article's law reaches, and those the case
/// file names a fact or output of ([`Casus::noemt`]). A regelwerk reaches
/// another when it reads from it (`source.regulation`, `source.article`,
/// `source.decisions`, `source.projections`); it reaches a reduction when
/// it reads an answer that a cell's catalogue gives from it
/// (`source.reduction`; `cel.yaml`, `answers`, RFC-048). A cell shared by
/// two cases thus brings into each only the reductions that case reads,
/// not the regelwerken behind the other's. It reaches another when the
/// other is in the corpus to act on it: it implements one of its open terms,
/// such as the policy that binds a term to an answer of a cell, or has a
/// hook or a procedure that applies to what it produces (the Awb on every
/// application and decision).
pub fn afleiden(regelwerken: &Regelwerken, casus: &Casus, cells: &[&Cell]) -> Result<Afleiding> {
    let (law, article) = casus.artikel.split_once('#').ok_or_else(|| {
        Error::Setup(format!(
            "case '{}': '{}' names no article",
            casus.id, casus.artikel
        ))
    })?;

    let dienst = regelwerken.dienst()?;
    let (decision_law, decision) = gevraagd_besluit(regelwerken, &dienst, &casus.id, law, article)?;
    let mut gevonden: Vec<String> = vec![law.to_string()];
    if decision_law != law {
        gevonden.push(decision_law.clone());
    }
    for id in casus.noemt() {
        if !gevonden.iter().any(|g| g == id) {
            gevonden.push(id.to_string());
        }
    }

    let mut i = 0;
    while i < gevonden.len() {
        let werk = regelwerken.get(&gevonden[i]).ok_or_else(|| {
            Error::Setup(format!(
                "case '{}' needs regelwerk '{}', which is not in the corpus",
                casus.id, gevonden[i]
            ))
        })?;
        let mut erbij: Vec<String> = leest(werk.artikelen()).into_iter().collect();
        // An answer of a cell it reads (`source.reduction`) brings the
        // reduction the cell's catalogue gives it from.
        for antwoord in leest_antwoorden(werk.artikelen()) {
            erbij.extend(
                cells
                    .iter()
                    .filter_map(|cell| cell.answers().get(&antwoord))
                    .cloned(),
            );
        }
        for ander in &regelwerken.werken {
            if handelt_op(ander, werk) {
                erbij.push(ander.id().to_string());
            }
        }
        for id in erbij {
            if !gevonden.contains(&id) {
                gevonden.push(id);
            }
        }
        i += 1;
    }
    // A reduction of a cell of the case that reads only records of
    // regelwerken in the case is in the case too, even when no regelwerk
    // reads its answers: a screen may, such as a list of the procedures
    // that can still take a step.
    loop {
        let erbij: Vec<String> = cells
            .iter()
            .flat_map(|cell| cell.reductions())
            .filter(|id| !gevonden.contains(id))
            .filter(|id| {
                regelwerken.get(id).is_some_and(|werk| {
                    let leest = leest(werk.artikelen());
                    !leest.is_empty() && leest.iter().all(|l| l == *id || gevonden.contains(l))
                })
            })
            .cloned()
            .collect();
        if erbij.is_empty() {
            break;
        }
        gevonden.extend(erbij);
    }

    let besluit = format!("{decision_law}#{decision}");
    let indieningen = indieningen(regelwerken, &dienst, casus, &gevonden, cells, &besluit)?;
    let ambtshalve = ambtshalve(regelwerken, &dienst, &casus.id, &gevonden, cells)?;

    let werk = regelwerken
        .get(&decision_law)
        .ok_or_else(|| Error::Setup(format!("'{decision_law}' is not in the corpus")))?;
    let rol = rol(werk.nieuwste(), &decision).ok_or_else(|| {
        Error::Setup(format!(
            "case '{}': {decision_law}#{decision} names no competent authority",
            casus.id
        ))
    })?;

    Ok(Afleiding {
        law: law.to_string(),
        article: article.to_string(),
        decision_law,
        decision,
        indieningen,
        ambtshalve,
        rol,
        regelwerken: gevonden,
    })
}

/// The output that says whether the decision of `afleiding` grants what
/// was asked: the boolean its variant follows from when `true` gives
/// TOEKENNING (`variant: {output, cases}`, schema v0.10.0), or otherwise
/// the case's own `uitkomst`: for a fixed variant, a variant named by a
/// text output (`$<output>`), or a regelwerk before v0.10.0. A case that
/// names it beside a variant that already does is refused, so the two
/// cannot drift apart.
///
/// # Errors
///
/// When the regelwerken have no article `afleiding` names, or the case
/// names an outcome beside a variant that already gives it.
pub fn uitkomst(regelwerken: &Regelwerken, casus: &Casus, afleiding: &Afleiding) -> Result<String> {
    let besluit = format!("{}#{}", afleiding.decision_law, afleiding.decision);
    let article = artikel(regelwerken, &besluit)
        .ok_or_else(|| Error::Setup(format!("case '{}': no article {besluit}", casus.id)))?;
    uitkomst_van(article, &casus.uitkomst, &casus.id)
}

/// [`uitkomst`] for the decision article `besluit`, with `eigen` the
/// case's own `uitkomst` (empty when it names none).
fn uitkomst_van(besluit: &Article, eigen: &str, casus: &str) -> Result<String> {
    let uit_variant = besluit.get_produced().into_iter().find_map(|p| {
        p.variant_spec()
            .filter(|v| v.name().is_none() && v.of_value("true").as_deref() == Some(TOEKENNING))
            .and_then(|v| v.output())
    });
    match (uit_variant, eigen) {
        (Some(output), "") => Ok(output.to_string()),
        (Some(output), _) => Err(Error::Setup(format!(
            "case '{casus}': names `uitkomst: {eigen}`, but the variant of the decision \
             already follows from '{output}'; leave `uitkomst` out"
        ))),
        (None, "") => Err(Error::Setup(format!(
            "case '{casus}': the variant of the decision follows from no boolean output \
             that grants when true, so the case names that output (`uitkomst`)"
        ))),
        (None, _) => Ok(eigen.to_string()),
    }
}

/// The variant of a decision that grants what was asked.
const TOEKENNING: &str = "TOEKENNING";

/// The newest version of the article `artikel` (`<law>#<article>`) among
/// the regelwerken.
fn artikel<'r>(regelwerken: &'r Regelwerken, artikel: &str) -> Option<&'r Article> {
    let (law, number) = artikel.split_once('#')?;
    regelwerken
        .get(law)?
        .nieuwste()
        .articles
        .iter()
        .find(|a| a.number == number)
}

/// The cell of `cells` (the case's own first) that decides under
/// `besluit` (`<law>#<article>`): the one its competent authority names
/// ([`bevoegd`]), or the case's own where it names none. `None` when it
/// names an authority that no cell of the case is, such as the court in a
/// case without one; two cells it names are an error.
fn beslissende_cel<'c>(
    regelwerken: &Regelwerken,
    casus: &str,
    besluit: &str,
    cells: &[&'c Cell],
) -> Result<Option<&'c Cell>> {
    let bevoegd = besluit
        .split_once('#')
        .and_then(|(law, article)| bevoegd(regelwerken.get(law)?.nieuwste(), article));
    let Some(bevoegd) = bevoegd else {
        return Ok(cells.first().copied());
    };
    let mut genoemd = cells
        .iter()
        .filter(|c| c.authority().is_named_by(std::slice::from_ref(&bevoegd)));
    match (genoemd.next(), genoemd.next()) {
        (None, _) => Ok(None),
        (Some(c), None) => Ok(Some(*c)),
        (Some(a), Some(b)) => Err(Error::Setup(format!(
            "case '{casus}': both '{}' and '{}' are {}, who decides under {besluit}",
            a.recording_actor(),
            b.recording_actor(),
            bevoegd.name
        ))),
    }
}

/// Every submission an article of the regelwerken `gevonden` establishes
/// whose decision a cell of the case takes ([`Indiening`]): the case's own
/// application first, decided by the case's cell, then the others in the
/// order of their articles. A submission whose deciding authority is no
/// cell of the case is not one the case plays.
fn indieningen(
    regelwerken: &Regelwerken,
    dienst: &LawExecutionService,
    casus: &Casus,
    gevonden: &[String],
    cells: &[&Cell],
    besluit: &str,
) -> Result<Vec<Indiening>> {
    let eigen = cells
        .first()
        .ok_or_else(|| Error::Setup(format!("case '{}' has no cell", casus.id)))?;
    let mut gevestigd: BTreeSet<(String, String, String)> = BTreeSet::new();
    for id in gevonden {
        let Some(werk) = regelwerken.get(id) else {
            continue;
        };
        for a in werk.nieuwste().articles.iter() {
            let eigen_artikel = format!("{id}#{}", a.number);
            let rollen = dienst.article_roles(id, a, None)?;
            let Some(soort) = rollen.submission_kind_of_article() else {
                continue;
            };
            let Some(gevraagd) = dienst.decision_requested_by(id, a, None)? else {
                continue;
            };
            gevestigd.insert((eigen_artikel, soort.to_string(), gevraagd));
        }
    }
    let aanvraag = gevestigd
        .iter()
        .find(|(a, _, _)| *a == casus.artikel)
        .cloned()
        .ok_or_else(|| {
            Error::Setup(format!(
                "case '{}': {} establishes no submission",
                casus.id, casus.artikel
            ))
        })?;
    let mut uit = vec![Indiening {
        artikel: aanvraag.0.clone(),
        soort: aanvraag.1.clone(),
        besluit: besluit.to_string(),
        cel: eigen.recording_actor().to_string(),
        ontvangst: None,
    }];
    for (artikel, soort, gevraagd) in gevestigd.into_iter().filter(|x| *x != aanvraag) {
        let Some(cel) = beslissende_cel(regelwerken, &casus.id, &gevraagd, cells)? else {
            continue;
        };
        let ontvangst = if cel.recording_actor() == eigen.recording_actor() {
            None
        } else {
            ontvangst(regelwerken, dienst, &casus.id, gevonden, &gevraagd)?
        };
        uit.push(Indiening {
            artikel,
            soort,
            besluit: gevraagd,
            cel: cel.recording_actor().to_string(),
            ontvangst,
        });
    }
    Ok(uit)
}

/// The articles of the regelwerken `gevonden` whose decision no submission
/// of those regelwerken asks for, and that a cell of the case takes
/// ([`beslissende_cel`]). An article that takes a decision in turn (an
/// output of type `decision`) needs the submission it is taken on, so it is
/// none; neither is an article whose decision another article reads
/// (`source.regulation` with `output`), nor one of a legal character no
/// procedure among those regelwerken applies to, such as a TOETS: it is
/// taken within the decision that reads it.
fn ambtshalve(
    regelwerken: &Regelwerken,
    dienst: &LawExecutionService,
    casus: &str,
    gevonden: &[String],
    cells: &[&Cell],
) -> Result<Vec<Ambtshalve>> {
    let mut gevraagd: BTreeSet<String> = BTreeSet::new();
    let mut gelezen: BTreeSet<String> = BTreeSet::new();
    for id in gevonden {
        for a in regelwerken.get(id).into_iter().flat_map(|w| w.artikelen()) {
            // A submission whose decision cannot be found asks for no
            // decision of these regelwerken.
            if let Ok(Some(g)) = dienst.decision_requested_by(id, a, None) {
                gevraagd.insert(g);
            }
            for source in a.get_inputs().iter().filter_map(|i| i.source.as_ref()) {
                if let (Some(law), Some(output)) = (&source.regulation, &source.output)
                    && let Some(werk) = regelwerken.get(law)
                    && let Some(b) = werk.nieuwste().find_article_by_output(output)
                {
                    gelezen.insert(format!("{law}#{}", b.number));
                }
            }
        }
    }
    // A decision runs in a procedure that transitions compose (RFC-062);
    // one outside any is taken only within another.
    let mut uit = Vec::new();
    for id in gevonden {
        let Some(werk) = regelwerken.get(id) else {
            continue;
        };
        if werk.is_reductie() {
            continue;
        }
        for a in werk.nieuwste().articles.iter() {
            let artikel = format!("{id}#{}", a.number);
            let rollen = dienst.article_roles(id, a, None)?;
            let Some(besluit) = rollen.concluding() else {
                continue;
            };
            let neemt_in_de_plaats = rollen.outputs_of(besluit).iter().any(|o| {
                a.find_output(o)
                    .is_some_and(|o| o.output_type == regelrecht_law_model::ParameterType::Decision)
            });
            let zonder_procedure = dienst.procedure_of(id, a, None).ok().flatten().is_none();
            if gevraagd.contains(&artikel)
                || gelezen.contains(&artikel)
                || neemt_in_de_plaats
                || zonder_procedure
            {
                continue;
            }
            if let Some(cel) = beslissende_cel(regelwerken, casus, &artikel, cells)? {
                uit.push(Ambtshalve {
                    artikel,
                    cel: cel.recording_actor().to_string(),
                });
            }
        }
    }
    Ok(uit)
}

/// The article whose decision the application under `law#article` asks
/// for ([`LawExecutionService::decision_requested_by`]): it must be in the
/// case's corpus and take a decision. The application's own law and
/// article must be in that corpus too.
fn gevraagd_besluit(
    regelwerken: &Regelwerken,
    dienst: &LawExecutionService,
    casus: &str,
    law: &str,
    article: &str,
) -> Result<(String, String)> {
    let eigen = format!("{law}#{article}");
    let werk = regelwerken.get(law).ok_or_else(|| {
        Error::Setup(format!(
            "case '{casus}' needs regelwerk '{law}', which is not in the corpus"
        ))
    })?;
    let aanvraag = werk
        .nieuwste()
        .articles
        .iter()
        .find(|a| a.number == article)
        .ok_or_else(|| Error::Setup(format!("case '{casus}': '{law}' has no article {article}")))?;
    let doel = dienst
        .decision_requested_by(law, aanvraag, None)?
        .ok_or_else(|| {
            Error::Setup(format!(
                "case '{casus}': {eigen} establishes no application that asks for a decision"
            ))
        })?;
    // The engine finds only an article that takes the decision.
    let neemt = artikel(regelwerken, &doel)
        .and_then(|_| doel.split_once('#'))
        .map(|(l, a)| (l.to_string(), a.to_string()));
    neemt.ok_or_else(|| {
        Error::Setup(format!(
            "case '{casus}': {eigen} asks for the decision of {doel}, which its corpus does not \
             hold as an article that takes a decision"
        ))
    })
}

/// The inputs the stages of the procedure of the decision of `artikel` of
/// `law` require, and the fields of the acts they perform that get the date
/// of the act (`act_date: true` under `act_kinds`), such as `dagtekening`
/// for a judgment: the decision records them among its fields. It takes
/// the procedure the engine composes from the transitions in force
/// (RFC-062), and every regelwerk that declares the kind of act, not only
/// those in force as the cell does: the names only widen the set a receipt
/// fact may match.
fn fasen(
    regelwerken: &Regelwerken,
    dienst: &LawExecutionService,
    law: &str,
    artikel: &Article,
) -> Vec<String> {
    let stages = dienst
        .procedure_of(law, artikel, None)
        .ok()
        .flatten()
        .map(|p| p.stages)
        .unwrap_or_default();
    let acts: BTreeSet<&str> = stages.iter().filter_map(|s| s.kind.as_deref()).collect();
    let act_date = regelwerken
        .werken
        .iter()
        .flat_map(|w| w.artikelen())
        .filter_map(|a| a.machine_readable.as_ref()?.act_kinds.as_ref())
        .flatten()
        .filter(|k| acts.contains(k.kind.as_str()))
        .flat_map(|k| k.fields.iter().flatten())
        .filter(|f| f.act_date)
        .map(|f| f.name.clone());
    stages
        .iter()
        .flat_map(|stage| stage.requires.iter().flatten().map(|r| r.name.clone()))
        .chain(act_date)
        .collect()
}

/// The fact in which a cell records the receipt of a copy of a decision
/// under `besluit` (`<law>#<article>`), as `<law>#<article>#<fact>`: the one
/// fact an article of the regelwerken `gevonden` requires whose parameters
/// are all outputs of that decision or inputs a stage of the procedure for
/// its legal character requires (such as the day of a judgment), so a copy
/// holds each by name (Awb 8:79, `afschrift_van_de_uitspraak`). None when
/// no fact does; two are an error.
fn ontvangst(
    regelwerken: &Regelwerken,
    dienst: &LawExecutionService,
    casus: &str,
    gevonden: &[String],
    besluit: &str,
) -> Result<Option<String>> {
    let Some((law, article)) = besluit.split_once('#') else {
        return Ok(None);
    };
    let artikelen: Vec<&Article> = regelwerken
        .get(law)
        .into_iter()
        .flat_map(|w| w.artikelen())
        .filter(|a| a.number == article)
        .collect();
    let mut uitvoer: BTreeSet<String> = BTreeSet::new();
    for a in &artikelen {
        let rollen = dienst.article_roles(law, a, None)?;
        if let Some(d) = rollen.concluding() {
            uitvoer.extend(rollen.outputs_of(d).into_iter().map(str::to_string));
            uitvoer.extend(fasen(regelwerken, dienst, law, a));
        }
    }
    let mut feiten = BTreeSet::new();
    for id in gevonden {
        for a in regelwerken.get(id).into_iter().flat_map(|w| w.artikelen()) {
            for r in a.get_facts() {
                let (Some(feit), Some(parameters)) = (&r.fact, &r.parameters) else {
                    continue;
                };
                if !parameters.is_empty() && parameters.iter().all(|p| uitvoer.contains(p.as_str()))
                {
                    feiten.insert(format!("{id}#{}#{feit}", a.number));
                }
            }
        }
    }
    let mut feiten = feiten.into_iter();
    match (feiten.next(), feiten.next()) {
        (Some(a), Some(b)) => Err(Error::Setup(format!(
            "case '{casus}': both {a} and {b} hold the decision of {law}#{article}"
        ))),
        (f, _) => Ok(f),
    }
}

/// The answers of a cell `artikelen` read (`source.reduction`, RFC-048).
fn leest_antwoorden<'a>(artikelen: impl Iterator<Item = &'a Article>) -> BTreeSet<String> {
    artikelen
        .flat_map(|a| a.get_inputs())
        .filter_map(|i| i.source.as_ref()?.reduction.clone())
        .collect()
}

/// The regelwerken `artikelen` read from: `source.regulation`, and the law of
/// `source.article`, `source.decisions` and `source.facts` (not a
/// `$`-reference, which names the article only when it runs).
fn leest<'a>(artikelen: impl Iterator<Item = &'a Article>) -> BTreeSet<String> {
    let mut uit = BTreeSet::new();
    for a in artikelen {
        // A projection reads the records under the article each step names,
        // and its roots (`per`), and calls the law each input of a step names.
        let projection = a
            .machine_readable
            .as_ref()
            .and_then(|m| m.projection.as_ref());
        if let Some((id, _)) = projection
            .and_then(|p| p.per.as_deref())
            .and_then(|per| per.split_once('#'))
        {
            uit.insert(id.to_string());
        }
        let steps = projection.map(|p| p.steps.as_slice()).unwrap_or_default();
        for step in steps {
            if let Some((id, _)) = step.record.split_once('#') {
                uit.insert(id.to_string());
            }
            for source in step.input.iter().filter_map(|i| i.source.as_ref()) {
                if let Some(id) = &source.regulation {
                    uit.insert(id.clone());
                }
            }
        }
        for source in a.get_inputs().iter().filter_map(|i| i.source.as_ref()) {
            if let Some(id) = &source.regulation {
                uit.insert(id.clone());
            }
            // The aggregates of another reduction (schema v0.8.17), by the
            // reduction alone or by one of its articles (schema v0.8.19).
            if let Some(reference) = &source.projections {
                let (id, _) = regelrecht_law_model::split_projections(reference);
                uit.insert(id.to_string());
            }
            for verwijzing in [&source.article, &source.decisions, &source.facts]
                .into_iter()
                .flatten()
            {
                if let Some((id, _)) = verwijzing.split_once('#')
                    && !id.starts_with('$')
                {
                    uit.insert(id.to_string());
                }
            }
        }
    }
    uit
}

/// Whether `ander` acts on `werk`: it implements one of its open terms, or
/// has a hook or procedure that applies to what `werk` produces.
fn handelt_op(ander: &Regelwerk, werk: &Regelwerk) -> bool {
    let id = werk.id();
    // An override from another law is no edge: it applies only within the
    // execution that law starts (RFC-007, "contextual law"), so it matters
    // only when that law is in the case for another reason. The
    // Vreemdelingenwet's term on Awb 6:7 is no part of a parking card.
    let vult = ander.artikelen().any(|a| {
        a.get_implements()
            .into_iter()
            .flatten()
            .any(|i| i.law == id)
    });
    let haakt = ander
        .artikelen()
        .flat_map(|a| a.get_hooks().into_iter().flatten())
        .any(|h| werk.artikelen().any(|a| past(&h.applies_to, id, a)));
    let procedure = ander
        .versies
        .iter()
        .flat_map(|(_, law)| law.templates())
        .any(|p: &ProcedureDefinition| {
            werk.artikelen().any(|a| {
                a.get_produced()
                    .into_iter()
                    .any(|x| x.names_kind(&p.applies_to.legal_character))
            })
        });
    vult || haakt || procedure
}

/// Whether the hook filter `filter` applies to what the article `a` of the
/// law `id` produces. A hook on an act (schema v0.10.0, RFC-062) applies to
/// an item whose kind is that act: a decision of that legal character and
/// variant, or a submission of that kind, in the article `basis` names. An
/// act no item names, such as the announcement, is performed by a stage of
/// the decision's procedure; a hook on it applies to the decision of the
/// article its `basis` names, within its `legal_character` and `variant`.
/// Without `basis` it fires on every decision of the procedure, and the
/// edge to the deciding rulework runs through that procedure. Which item is
/// the decision follows from the template of its procedure (RFC-062), which
/// this reach does not resolve: it reads the kinds the items name, and does
/// not narrow a submission by the decision of its procedure, which may be in
/// another regelwerk. So it may say a hook applies where the engine would
/// not fire it, which only widens what a case reaches. A hook written before
/// v0.10.0 matches on its own fields.
fn past(filter: &HookFilter, id: &str, a: &Article) -> bool {
    if let Some(act) = filter.kind.as_deref() {
        if !names_or_absent(filter.basis.as_deref(), id, &a.number) {
            return false;
        }
        let variant = |p: &Produced<'_>| {
            filter
                .variant
                .as_deref()
                .is_none_or(|v| p.variant() == Some(v))
        };
        let produced = a.get_produced();
        if produced.iter().any(|p| p.names_kind(act)) {
            return produced
                .into_iter()
                .any(|p| p.names_kind(act) && variant(&p));
        }
        return filter.basis.is_some()
            && produced.into_iter().any(|p| {
                filter
                    .legal_character
                    .as_deref()
                    .is_none_or(|lc| p.names_kind(lc))
                    && variant(&p)
            });
    }
    a.get_produced().into_iter().any(|p| {
        let besluit = filter.legal_character.as_deref().is_some_and(|lc| {
            p.names_kind(lc)
                && filter
                    .decision_type
                    .as_deref()
                    .is_none_or(|t| p.decision_type() == Some(t))
                && names_or_absent(filter.basis.as_deref(), id, &a.number)
        });
        let indiening = filter.submission.as_deref().is_some_and(|k| {
            p.names_kind(k) && names_or_absent(filter.established_by.as_deref(), id, &a.number)
        });
        besluit || indiening
    })
}

/// Who decides under `article` of `law`: the authority the article names,
/// else the holder of the rulework (RFC-002). A reference (`#...`) names
/// the fixed text an action of the law gives that output ([`vaste_uitvoer`]);
/// on an article the loader refuses a list (RFC-051).
fn bevoegd(law: &ArticleBasedLaw, article: &str) -> Option<NamedAuthority> {
    let a = law.articles.iter().find(|a| a.number == article)?;
    match a
        .machine_readable
        .as_ref()
        .and_then(|mr| mr.competent_authority.as_ref())
        .or(law.competent_authority.as_ref())?
    {
        CompetentAuthority::Structured(one) => Some(one.clone()),
        CompetentAuthority::String(s) => {
            let name = match s.strip_prefix('#') {
                Some(output) => vaste_uitvoer(law, output)?,
                None => s.clone(),
            };
            Some(NamedAuthority {
                name,
                authority_type: None,
            })
        }
        CompetentAuthority::List(_) => None,
    }
}

/// The text an action of `law` gives the output `output` as a literal, such
/// as `bevoegd_gezag: Dienst Toeslagen`: what `#bevoegd_gezag` as the
/// competent authority of a law points at. Nothing when no action gives it a
/// fixed text.
fn vaste_uitvoer(law: &ArticleBasedLaw, output: &str) -> Option<String> {
    law.articles
        .iter()
        .filter_map(|a| a.machine_readable.as_ref()?.execution.as_ref())
        .flat_map(|e| e.actions.iter().flatten())
        .filter(|a| a.output.as_deref() == Some(output))
        .find_map(|a| match &a.value {
            Some(ActionValue::Literal(LawValue::String(t))) if !t.starts_with('$') => {
                Some(t.clone())
            }
            _ => None,
        })
}

/// Who decides under `article` of `law` ([`bevoegd`]), as the app names it:
/// a category is a kind of body, "het college van burgemeester en
/// wethouders", unless its name already says so ("het hoofd").
fn rol(law: &ArticleBasedLaw, article: &str) -> Option<String> {
    let one = bevoegd(law, article)?;
    let lidwoord = ["de ", "het ", "een "]
        .iter()
        .any(|l| one.name.to_lowercase().starts_with(l));
    Some(if one.kind() == AuthorityType::Category && !lidwoord {
        format!("het {}", one.name)
    } else {
        one.name
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    /// An article of a fictional law that establishes an application and
    /// grants on it.
    fn verlening() -> ArticleBasedLaw {
        ArticleBasedLaw::from_yaml_str(VERLENING).unwrap()
    }

    const VERLENING: &str = r"$id: wet_v
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '3'
    text: Verlening
    machine_readable:
      execution:
        produces:
          - type: AANVRAAG
            requests: wet_v#3
          - type: BESCHIKKING
            variant: TOEKENNING
            outputs: [verleend]
        output:
          - name: verleend
            type: boolean
        actions:
          - output: verleend
            value: true
";

    fn filter(yaml: &str) -> HookFilter {
        serde_yaml_ng::from_str(yaml).unwrap()
    }

    /// The decision of [`verlening`] with its variant following from
    /// `verleend`.
    fn verlening_met_variant_uit_uitvoer() -> Article {
        let yaml = VERLENING.replace(
            "variant: TOEKENNING",
            "variant: {output: verleend, cases: {'true': TOEKENNING, 'false': AFWIJZING}}",
        );
        ArticleBasedLaw::from_yaml_str(&yaml)
            .unwrap()
            .articles
            .remove(0)
    }

    /// Whether a decision grants what was asked is read from the boolean its
    /// variant follows from; a case names it for a fixed variant or one
    /// named by a text output, and never beside a variant that names it.
    #[test]
    fn the_granting_output_comes_from_the_variant_of_the_decision() {
        let uit_uitvoer = verlening_met_variant_uit_uitvoer();
        assert_eq!(uitkomst_van(&uit_uitvoer, "", "c").unwrap(), "verleend");
        assert!(uitkomst_van(&uit_uitvoer, "verleend", "c").is_err());

        let tekst = ArticleBasedLaw::from_yaml_str(
            &VERLENING.replace("variant: TOEKENNING", "variant: $verleend"),
        )
        .unwrap()
        .articles
        .remove(0);
        assert!(uitkomst_van(&tekst, "", "c").is_err());
        assert_eq!(uitkomst_van(&tekst, "verleend", "c").unwrap(), "verleend");

        let vast = verlening().articles.remove(0);
        assert_eq!(uitkomst_van(&vast, "verleend", "c").unwrap(), "verleend");
        assert!(uitkomst_van(&vast, "", "c").is_err());
    }

    /// A hook on an act (schema v0.10.0) applies to an article that produces
    /// an item of that kind, within its `basis` and `variant`.
    #[test]
    fn a_hook_on_an_act_applies_to_the_item_of_that_kind() {
        let law = verlening();
        let a = &law.articles[0];
        assert!(past(&filter("kind: AANVRAAG"), "wet_v", a));
        assert!(past(
            &filter("kind: BESCHIKKING\nvariant: TOEKENNING"),
            "wet_v",
            a
        ));
        assert!(past(&filter("kind: AANVRAAG\nbasis: wet_v#3"), "wet_v", a));
        assert!(!past(
            &filter("kind: BESCHIKKING\nvariant: AFWIJZING"),
            "wet_v",
            a
        ));
        assert!(!past(&filter("kind: AANVRAAG\nbasis: wet_v#4"), "wet_v", a));
        assert!(!past(&filter("kind: BEZWAAR"), "wet_v", a));
    }

    /// A hook on an act no item names, such as the announcement, applies to
    /// the decision of the article its `basis` names; without `basis` the
    /// edge runs through the procedure, not through the article.
    #[test]
    fn a_hook_on_the_announcement_applies_to_the_decision_its_basis_names() {
        let law = verlening();
        let a = &law.articles[0];
        assert!(past(
            &filter("kind: BEKENDMAKING\nbasis: wet_v#3"),
            "wet_v",
            a
        ));
        assert!(past(
            &filter("kind: BEKENDMAKING\nbasis: wet_v#3\nlegal_character: BESCHIKKING"),
            "wet_v",
            a
        ));
        assert!(!past(&filter("kind: BEKENDMAKING"), "wet_v", a));
        assert!(!past(
            &filter("kind: BEKENDMAKING\nbasis: wet_v#3\nvariant: AFWIJZING"),
            "wet_v",
            a
        ));
    }

    /// A law whose competent authority is a reference to an output that
    /// article 5 gives a fixed text, as the Wet op de zorgtoeslag does.
    fn wet_met_verwijzing(waarde: &str) -> ArticleBasedLaw {
        let yaml = r"$id: wet_v
regulatory_layer: WET
publication_date: '2025-01-01'
competent_authority: '#bevoegd_gezag'
articles:
  - number: '2'
    text: Recht
  - number: '5'
    text: Uitvoering
    machine_readable:
      execution:
        actions:
          - output: bevoegd_gezag
            value: WAARDE
";
        ArticleBasedLaw::from_yaml_str(&yaml.replace("WAARDE", waarde)).unwrap()
    }

    #[test]
    fn a_reference_as_competent_authority_names_the_fixed_text_of_its_output() {
        let law = wet_met_verwijzing("Dienst V");
        assert_eq!(
            bevoegd(&law, "2").map(|a| a.name),
            Some("Dienst V".to_string())
        );
        // An output computed from a variable names no one.
        assert!(bevoegd(&wet_met_verwijzing("$wie"), "2").is_none());
    }

    const FEIT: &str = "beleid_x#1#ingeschreven";
    const CORRECTIE: &str = "beleid_x#2#gecorrigeerd";

    /// A case whose other cell `register` begins with `begin` (executograms
    /// as YAML) and plays `stappen` (steps as YAML).
    fn casus(begin: &str, stappen: &str) -> Casus {
        let yaml = format!(
            "cel: gemeente\nartikel: wet#1\ncorpus: []\nuitkomst: verleend\ntitel: T\n\
             cel_naam: G\nspeeldatum: 2026-01-01\nvoorbeeld: {{}}\n\
             andere_cellen:\n  - cel: register\n    cel_naam: R\n    begin:\n      \
             datum: 2026-01-01\n      executogrammen: {begin}\n\
             scenarios:\n  - naam: S\n    eind: E\n    stappen: {stappen}\n"
        );
        let mut c: Casus = serde_yaml_ng::from_str(&yaml).unwrap();
        c.id = "test".into();
        c
    }

    fn inschrijving(kenmerk: &str) -> String {
        format!("{{feit: '{FEIT}', velden: {{}}, kenmerk: {kenmerk}}}")
    }

    fn correctie(naar: &str) -> String {
        format!("{{feit: '{CORRECTIE}', velden: {{}}, verwijst_naar: {naar}}}")
    }

    fn vastleggen(cel: &str, naar: &str) -> String {
        format!("[{{stap: vastleggen, cel: {cel}, feit: '{CORRECTIE}', verwijst_naar: {naar}}}]")
    }

    fn fout(c: &Casus) -> String {
        c.verwijzingen_kloppen().unwrap_err().to_string()
    }

    #[test]
    fn a_reference_to_an_earlier_kenmerk_holds() {
        let c = casus(
            &format!("[{}, {}]", inschrijving("a"), correctie("a")),
            &vastleggen("register", "a"),
        );
        c.verwijzingen_kloppen().unwrap();
        let (i, e) = c.met_kenmerk("register", "a").unwrap();
        assert_eq!((i, e.feit.as_str()), (0, FEIT));
        assert!(c.met_kenmerk("gemeente", "a").is_none());
    }

    #[test]
    fn a_begin_that_refers_to_an_unknown_kenmerk_is_refused() {
        let c = casus(
            &format!("[{}, {}]", inschrijving("a"), correctie("b")),
            "[]",
        );
        assert!(fout(&c).contains("refers to 'b', which is the kenmerk of no earlier"));
    }

    #[test]
    fn a_begin_that_refers_to_a_later_executogram_is_refused() {
        let c = casus(
            &format!("[{}, {}]", correctie("a"), inschrijving("a")),
            "[]",
        );
        assert!(fout(&c).contains("refers to 'a', which is the kenmerk of no earlier"));
    }

    #[test]
    fn a_kenmerk_given_twice_is_refused() {
        let c = casus(
            &format!("[{}, {}]", inschrijving("a"), inschrijving("a")),
            "[]",
        );
        assert!(fout(&c).contains("the kenmerk 'a' is given twice"));
    }

    #[test]
    fn a_step_that_refers_to_an_unknown_kenmerk_is_refused() {
        let c = casus(
            &format!("[{}]", inschrijving("a")),
            &vastleggen("register", "b"),
        );
        assert!(fout(&c).contains("refers to 'b', which is the kenmerk of no earlier step"));
    }

    #[test]
    fn a_record_step_without_a_cell_records_in_the_case_s_own_cell() {
        let c = casus(&format!("[{}]", inschrijving("a")), "[]");
        let h = |yaml: &str| serde_yaml_ng::from_str::<Handeling>(yaml).unwrap();
        assert_eq!(
            c.vastleggende_cel(&h("{stap: vastleggen}")),
            Some("gemeente")
        );
        assert_eq!(
            c.vastleggende_cel(&h("{stap: vastleggen, cel: gemeente}")),
            Some("gemeente")
        );
        assert_eq!(
            c.vastleggende_cel(&h("{stap: vastleggen, cel: register}")),
            Some("register")
        );
        assert_eq!(
            c.vastleggende_cel(&h("{stap: vastleggen, cel: elders}")),
            None
        );
    }

    #[test]
    fn a_step_that_refers_to_the_begin_of_another_cell_is_refused() {
        // 'a' is in the begin of the register, not of the case's own cell.
        for stappen in [
            vastleggen("gemeente", "a"),
            "[{stap: vastleggen, verwijst_naar: a}]".to_string(),
        ] {
            let c = casus(&format!("[{}]", inschrijving("a")), &stappen);
            assert!(
                fout(&c).contains("of no executogram in the begin of 'gemeente'"),
                "{}",
                fout(&c)
            );
        }
        let c = casus(
            &format!("[{}]", inschrijving("a")),
            &vastleggen("elders", "a"),
        );
        assert!(fout(&c).contains("names no cell of the case"));
    }

    #[test]
    fn the_own_cell_records_a_fact_about_an_earlier_decision_or_record() {
        let c = casus(
            "[]",
            &format!(
                "[{{stap: indienen, artikel: 'wet#1', kenmerk: aanvraag}}, {{stap: beslissen, verwijst_naar: aanvraag, kenmerk: besluit}}, \
                 {{stap: vastleggen, feit: '{FEIT}', kenmerk: betaling, verwijst_naar: besluit}}, \
                 {{stap: vastleggen, cel: gemeente, feit: '{CORRECTIE}', verwijst_naar: betaling}}]"
            ),
        );
        c.verwijzingen_kloppen().unwrap();
    }

    #[test]
    fn a_record_step_that_refers_to_a_submission_is_refused() {
        let c = casus(
            "[]",
            &format!(
                "[{{stap: indienen, artikel: 'wet#1', kenmerk: aanvraag}}, \
                 {{stap: vastleggen, feit: '{FEIT}', verwijst_naar: aanvraag}}]"
            ),
        );
        assert!(
            fout(&c).contains("the kenmerk of a submission"),
            "{}",
            fout(&c)
        );
    }

    #[test]
    fn a_record_step_that_refers_to_a_record_of_another_cell_is_refused() {
        let c = casus(
            "[]",
            &format!(
                "[{{stap: indienen, artikel: 'wet#1', kenmerk: aanvraag}}, {{stap: beslissen, verwijst_naar: aanvraag, kenmerk: besluit}}, \
                 {{stap: vastleggen, cel: register, feit: '{FEIT}', verwijst_naar: besluit}}]"
            ),
        );
        assert!(
            fout(&c).contains("a record in the chronicle of 'gemeente'"),
            "{}",
            fout(&c)
        );
        let c = casus(
            "[]",
            &format!(
                "[{{stap: vastleggen, cel: register, feit: '{FEIT}', kenmerk: r}}, \
                 {{stap: vastleggen, feit: '{CORRECTIE}', verwijst_naar: r}}]"
            ),
        );
        assert!(
            fout(&c).contains("a record in the chronicle of 'register'"),
            "{}",
            fout(&c)
        );
    }

    #[test]
    fn a_record_step_that_refers_to_a_later_step_is_refused() {
        let c = casus(
            "[]",
            &format!(
                "[{{stap: vastleggen, feit: '{FEIT}', verwijst_naar: besluit}}, \
                 {{stap: indienen, artikel: 'wet#1', kenmerk: aanvraag}}, {{stap: beslissen, verwijst_naar: aanvraag, kenmerk: besluit}}]"
            ),
        );
        assert!(
            fout(&c).contains("the kenmerk of no earlier step"),
            "{}",
            fout(&c)
        );
    }

    #[test]
    fn a_step_kenmerk_that_a_begin_gives_is_refused() {
        let c = casus(
            &format!("[{}]", inschrijving("a")),
            "[{stap: indienen, artikel: 'wet#1', kenmerk: a}]",
        );
        assert!(
            fout(&c).contains("which an executogram of a begin gives"),
            "{}",
            fout(&c)
        );
    }

    #[test]
    fn only_a_record_step_or_a_generic_step_gives_a_kenmerk() {
        let c = casus(
            "[]",
            "[{stap: toetsen, datum: 2026-02-01, kenmerk: a, \
             antwoorden: [{bron: 'beleid#1#saldo', verwacht: 0}]}]",
        );
        assert!(
            fout(&c).contains("gives a kenmerk; only a generic step"),
            "{}",
            fout(&c)
        );
        let c = casus("[]", "[{stap: vastleggen, artikel: 'wet#1'}]");
        assert!(
            fout(&c).contains("gives an article or `na`"),
            "{}",
            fout(&c)
        );
    }

    #[test]
    fn an_expected_answer_names_a_cell_of_the_case_and_an_output() {
        let c = casus(
            "[]",
            "[{stap: indienen, artikel: 'wet#1', antwoorden: [{bron: 'beleid#1#saldo', verwacht: 0}, \
             {bron: 'beleid#1#saldo', cel: register, invoer: {x: 1}, verwacht: 0}]}]",
        );
        c.verwijzingen_kloppen().unwrap();
        let c = casus(
            "[]",
            "[{stap: indienen, artikel: 'wet#1', antwoorden: [{bron: 'beleid#1#saldo', cel: elders, verwacht: 0}]}]",
        );
        assert!(
            fout(&c).contains("'elders', which is no cell of the case"),
            "{}",
            fout(&c)
        );
        let c = casus(
            "[]",
            "[{stap: indienen, artikel: 'wet#1', antwoorden: [{bron: 'beleid#saldo', verwacht: 0}]}]",
        );
        assert!(
            fout(&c).contains("which is no <regelwerk>#<article>#<output>"),
            "{}",
            fout(&c)
        );
    }

    #[test]
    fn a_check_step_only_checks_answers() {
        let c = casus(
            "[]",
            "[{stap: toetsen, datum: 2026-02-01, antwoorden: [{bron: 'beleid#1#saldo', verwacht: 0}]}]",
        );
        c.verwijzingen_kloppen().unwrap();
        let c = casus("[]", "[{stap: toetsen, datum: 2026-02-01}]");
        assert!(
            fout(&c).contains("without answers to check"),
            "{}",
            fout(&c)
        );
        let c = casus(
            "[]",
            "[{stap: toetsen, datum: 2026-02-01, invoer: {x: 1}, antwoorden: [{bron: 'beleid#1#saldo', verwacht: 0}]}]",
        );
        assert!(
            fout(&c).contains("a check step only checks answers"),
            "{}",
            fout(&c)
        );
        let toets = "antwoorden: [{bron: 'beleid#1#saldo', verwacht: 0}]";
        let c = casus("[]", &format!("[{{stap: toetsen, {toets}}}]"));
        assert!(
            fout(&c).contains("without the day it checks on"),
            "{}",
            fout(&c)
        );
        let c = casus(
            "[]",
            &format!(
                "[{{stap: indienen, artikel: 'wet#1', datum: 2026-03-01}}, {{stap: toetsen, datum: 2026-02-01, {toets}}}]"
            ),
        );
        assert!(
            fout(&c).contains("before the play date 2026-03-01"),
            "{}",
            fout(&c)
        );
    }

    #[test]
    fn an_answer_names_a_record_by_the_kenmerk_of_this_or_an_earlier_step() {
        let antwoord =
            "antwoorden: [{bron: 'beleid#1#saldo', invoer: {besluit: {kenmerk: b}}, verwacht: 0}]";
        let c = casus(
            "[]",
            &format!(
                "[{{stap: indienen, artikel: 'wet#1', kenmerk: aanvraag}}, {{stap: beslissen, verwijst_naar: aanvraag, kenmerk: b, {antwoord}}}, {{stap: toetsen, datum: 2026-02-01, {antwoord}}}]"
            ),
        );
        c.verwijzingen_kloppen().unwrap();
        let c = casus(
            "[]",
            &format!(
                "[{{stap: toetsen, datum: 2026-02-01, {antwoord}}}, {{stap: indienen, artikel: 'wet#1', kenmerk: aanvraag}}, {{stap: beslissen, verwijst_naar: aanvraag, kenmerk: b}}]"
            ),
        );
        assert!(
            fout(&c).contains("'b', which is the kenmerk of a later step"),
            "{}",
            fout(&c)
        );
        let c = casus(
            "[]",
            &format!("[{{stap: toetsen, datum: 2026-02-01, {antwoord}}}]"),
        );
        assert!(
            fout(&c).contains("'b', which is the kenmerk of no step"),
            "{}",
            fout(&c)
        );
    }

    /// A case with a login step through the cell `register` (`toegang`
    /// as given), playing `stappen`.
    fn met_inlogstap(toegang: &str, cel: &str, stappen: &str) -> Casus {
        let mut c = casus("[]", stappen);
        c.inloggen = Some(Inloggen {
            feit: "wdo#15#authenticatie_verricht".into(),
            sleutel: "kvk_nummer".into(),
            veld: "kvk_nummer".into(),
            naam: None,
            inlogstap: Some(Inlogstap {
                cel: cel.into(),
                toegang: toegang.into(),
                dienst: "dienst-1".into(),
                middel: None,
            }),
        });
        c
    }

    const TOEGANG: &str = "register_beleid#4#toegang_verleend";

    #[test]
    fn a_login_step_with_a_user_name_holds() {
        let stap = "[{stap: inloggen, invoer: {gebruikersnaam: a, wachtwoord: b, dienst: c}}, \
                    {stap: inloggen, invoer: {gebruikersnaam: a}, uitkomst: geweigerd}]";
        met_inlogstap(TOEGANG, "register", stap)
            .verwijzingen_kloppen()
            .unwrap();
    }

    #[test]
    fn a_login_step_that_does_more_than_log_in_is_refused() {
        for (stap, verwacht) in [
            ("{stap: inloggen}", "without the user name"),
            (
                "{stap: inloggen, invoer: {gebruikersnaam: 1}}",
                "without the user name",
            ),
            (
                "{stap: inloggen, invoer: {gebruikersnaam: a, kvk_nummer: '1'}}",
                "with 'kvk_nummer'",
            ),
            (
                "{stap: inloggen, cel: register, invoer: {gebruikersnaam: a}}",
                "names a cell, a fact",
            ),
            (
                "{stap: inloggen, verwijst_naar: a, invoer: {gebruikersnaam: a}}",
                "names a cell, a fact",
            ),
            (
                "{stap: inloggen, invoer: {gebruikersnaam: a}, uitvoer: {x: 1}}",
                "names a cell, a fact",
            ),
            (
                "{stap: inloggen, invoer: {gebruikersnaam: a}, uitkomst: toegewezen}",
                "an outcome other than geweigerd",
            ),
        ] {
            let c = met_inlogstap(TOEGANG, "register", &format!("[{stap}]"));
            assert!(fout(&c).contains(verwacht), "{stap}: {}", fout(&c));
        }
    }

    #[test]
    fn a_login_step_names_another_cell_and_an_output() {
        let c = met_inlogstap(TOEGANG, "gemeente", "[]");
        assert!(
            fout(&c).contains("no other cell of the case"),
            "{}",
            fout(&c)
        );
        let c = met_inlogstap("register_beleid#toegang", "register", "[]");
        assert!(
            fout(&c).contains("no <regelwerk>#<article>#<name>"),
            "{}",
            fout(&c)
        );
    }
}
