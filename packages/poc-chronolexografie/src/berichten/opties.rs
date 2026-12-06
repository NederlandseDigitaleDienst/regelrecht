//! The options of a template beyond its parts: the order of the letter
//! (`volgorde`) with a line under the signature (`slotregel`), another
//! heading under a condition (`kop_bij`), how a list marks its rows
//! (`punten_als`), the blocks of a table and their headings (`groep`,
//! `groepkop`), and keys with a source of their own ([`Sleutelbron`]), which
//! the fields of the fact of sending use too.
//!
//! None of them computes or knows law. What the law says of an option that
//! is no fault of a message is a remark ([`opmerkingen`]), not a reason to
//! refuse the templates.

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use regelrecht_engine::LawExecutionService;
use regelrecht_law_model::ParameterType;
use serde::Deserialize;

use super::{Berichtenspec, Deel, Template, Toont, artikel_op, is_feit, sleutels_in};

/// How a list may mark its rows: bullets (as without `punten_als`), letters
/// or numbers.
pub const PUNTEN: [&str; 3] = ["bolletjes", "letters", "cijfers"];

/// The places of a letter besides its parts that `volgorde` may name: the
/// closing (`slot`), the signature, and the line under it (`slotregel`).
pub const PLEKKEN: [&str; 3] = ["slot", "ondertekening", "slotregel"];

/// Where the value of a key or of a field of sending comes from: a field of
/// the record or of the records it answers (`veld`), an output of the
/// record (`uitkomst`), or a field (`veld`) of another record: the last fact
/// `feit` (`<regulation>#<article>#<fact>`) the same cell recorded about the
/// same submission, not after the record of the message.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Sleutelbron {
    veld: Option<String>,
    uitkomst: Option<String>,
    feit: Option<String>,
}

impl Sleutelbron {
    /// Whether the source has the form of one, without the law: one kind of
    /// source, and a fact names a field of it.
    pub(super) fn vorm(&self) -> Result<(), String> {
        match (&self.veld, &self.uitkomst, &self.feit) {
            (_, None, Some(f)) if !is_feit(f) => {
                Err(format!("reads a fact '{f}' that is no <regulation>#<article>#<fact>"))
            }
            (None, None, Some(_)) => Err("reads a fact (`feit`) and names no field of it (`veld`)".into()),
            (Some(_), None, _) | (None, Some(_), None) => Ok(()),
            _ => Err("has no source or more than one: a key reads `veld`, `uitkomst`, or `feit` with `veld`".into()),
        }
    }

    /// The name the record of the message itself must give, for an output
    /// of it; `None` for a field, which may stand in a record it answers,
    /// and for a field of another record.
    pub(super) fn eigen_naam(&self) -> Option<&str> {
        self.uitkomst.as_deref()
    }

    /// What does not hold for the source in the law of `service` on `on`: a
    /// fact the article does not require, or a field the fact does not
    /// hold; a field or output that is no name in the law.
    pub(super) fn fout(&self, service: &LawExecutionService, on: NaiveDate) -> Option<String> {
        if let Some(f) = &self.feit {
            let (artikel, naam) = f.rsplit_once('#')?;
            let Some(feit) = artikel_op(service, artikel, on).and_then(|a| a.required_fact(naam))
            else {
                return Some(format!("{artikel} requires no fact '{naam}' on {on}"));
            };
            let veld = self.veld.as_deref()?;
            let holds = feit.parameters.iter().flatten().any(|p| p == veld);
            return (!holds)
                .then(|| format!("the fact '{naam}' of {artikel} holds no field '{veld}'"));
        }
        let naam = self.veld.as_deref().or(self.uitkomst.as_deref())?;
        (!super::alle_namen(service, on).contains(naam))
            .then(|| format!("reads '{naam}', which is no output or parameter of the law on {on}"))
    }
}

/// Whether the options of the part `d` have the form of them.
pub(super) fn deel(d: &Deel, waar: &str) -> Result<(), String> {
    if let Some(p) = d.punten_als.as_deref().filter(|p| !PUNTEN.contains(p)) {
        return Err(format!(
            "{waar}: a part marks its rows as '{p}' (`punten_als`), which is none of {}",
            PUNTEN.join(", ")
        ));
    }
    if d.groepkop.is_some() && d.groep.is_none() {
        return Err(format!(
            "{waar}: a part gives the heading of a block (`groepkop`) and names no field that makes the blocks (`groep`)"
        ));
    }
    if d.groep.is_some()
        && (!matches!(d.toont, Some(Toont::Een(_))) || d.tekst.is_some() || d.uit.is_some())
    {
        return Err(format!(
            "{waar}: blocks (`groep`) belong to a part that shows one output as a table, without words or a chain"
        ));
    }
    if d.kop_bij.is_some() && d.kop.is_none() {
        return Err(format!(
            "{waar}: a part with another heading under a condition (`kop_bij`) has a heading of its own (`kop`)"
        ));
    }
    Ok(())
}

/// Whether the options of the template `t` have the form of them: the order
/// names each part by its `id` once and nothing else than a part or a place
/// ([`PLEKKEN`]), and every key with a source has the form of one.
pub(super) fn template(t: &Template, waar: &str) -> Result<(), String> {
    let mut ids = BTreeSet::new();
    for id in t.delen.iter().filter_map(|d| d.id.as_deref()) {
        if PLEKKEN.contains(&id) || !ids.insert(id) {
            return Err(format!(
                "{waar}: two parts or a part and a place are called '{id}'"
            ));
        }
    }
    if let Some(volgorde) = &t.volgorde {
        let mut gezien = BTreeSet::new();
        for n in volgorde {
            if !ids.contains(n.as_str()) && !PLEKKEN.contains(&n.as_str()) {
                return Err(format!(
                    "{waar}: the order (`volgorde`) names '{n}', which is no part and none of {}",
                    PLEKKEN.join(", ")
                ));
            }
            if !gezien.insert(n.as_str()) {
                return Err(format!("{waar}: the order (`volgorde`) names '{n}' twice"));
            }
        }
        if t.delen
            .iter()
            .any(|d| d.id.as_deref().is_none_or(|id| !gezien.contains(id)))
        {
            return Err(format!(
                "{waar}: with an order (`volgorde`) every part has an `id` the order names"
            ));
        }
    }
    if t.slotregel.is_none() && t.volgorde.iter().flatten().any(|n| n == "slotregel") {
        return Err(format!(
            "{waar}: the order (`volgorde`) names the closing line, and the template has none (`slotregel`)"
        ));
    }
    for (naam, bron) in &t.sleutels {
        bron.vorm()
            .map_err(|e| format!("{waar}: the key '{naam}' {e}"))?;
    }
    Ok(())
}

/// Per template of `spec`, what the law of `service` on `on` says of it that
/// is no fault of any message: words for a value a true-or-false output
/// never has, blocks of an output that is no list of rows or by a field
/// that is no column of them, and a heading of a block that names what is
/// neither a column of the output nor a name the law has. A screen shows them to the
/// employee as remarks; they refuse nothing and hold no message back.
pub fn opmerkingen(
    spec: &Berichtenspec,
    service: &LawExecutionService,
    on: NaiveDate,
) -> BTreeMap<String, Vec<String>> {
    let uitvoer: BTreeMap<&str, &regelrecht_law_model::Output> = super::versies(service, on)
        .into_iter()
        .flat_map(|w| &w.articles)
        .flat_map(|a| a.get_outputs())
        .map(|o| (o.name.as_str(), o))
        .collect();
    let namen = super::alle_namen(service, on);
    let mut uit = BTreeMap::new();
    for t in &spec.gelezen {
        let mut over: Vec<String> = Vec::new();
        for d in &t.delen {
            let Some(Toont::Een(naam)) = &d.toont else {
                continue;
            };
            let Some(o) = uitvoer.get(naam.as_str()) else {
                continue;
            };
            if o.output_type == ParameterType::Boolean
                && let Some(super::Tekst::PerWaarde(m)) = &d.tekst
            {
                for w in m.keys().filter(|w| *w != "true" && *w != "false") {
                    over.push(format!(
                        "the words for '{w}' of '{naam}' never show: '{naam}' is true or false"
                    ));
                }
            }
            let kolommen: Option<BTreeSet<&str>> = o
                .columns
                .as_ref()
                .map(|k| k.iter().map(|c| c.name.as_str()).collect());
            if let Some(groep) = &d.groep {
                if o.output_type != ParameterType::Array {
                    over.push(format!(
                        "'{naam}' is no list of rows, so its blocks (`groep: {groep}`) never show"
                    ));
                } else if kolommen
                    .as_ref()
                    .is_some_and(|k| !k.contains(groep.as_str()))
                {
                    over.push(format!(
                        "the blocks of '{naam}' go by '{groep}', which is no column of its rows"
                    ));
                }
            }
            for regel in d.groepkop.iter().flatten() {
                for n in sleutels_in(regel) {
                    let kolom = kolommen.as_ref().is_none_or(|k| k.contains(n.as_str()));
                    if !kolom && !namen.contains(&n) && !t.sleutels.contains_key(&n) {
                        over.push(format!(
                            "the heading of a block of '{naam}' names '{n}', which is no column of its rows and no name of the law"
                        ));
                    }
                }
            }
        }
        if !over.is_empty() {
            uit.insert(t.id.clone(), over);
        }
    }
    uit
}
