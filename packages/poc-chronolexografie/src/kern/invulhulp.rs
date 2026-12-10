//! What the app does with an invulhulp of the UI spec
//! ([`crate::ui_spec::Invulhulp`]): the fields and outputs of each screen as
//! the law gives them ([`invulhulpen`]), the checks of its screens against
//! the law ([`invulhulpen_zonder_grond`]), and executing the article of a
//! screen on what it holds ([`invullen`]). Nothing here records: an answer
//! of an invulhulp is no legal fact in a chronicle.

use std::collections::BTreeSet;

use chrono::NaiveDate;
use regelrecht_engine::LawExecutionService;
use regelrecht_law_model::Article;
use serde_json::{Map, Value, json};

use super::{
    Cellen, Corpus, Result, basis, bron_artikel, eenheid_van, euro_zonder_eurocent, in_te_vullen,
    uit_bronnen, uitvoer_vorm, veld,
};
use crate::ui_spec::{Invulscherm, Schermsoort, Veldvorm};
use regelrecht_cel::{Error, shape};

/// The parameters of `art`, the article `artikel`, as every form shows a
/// field ([`veld`]), with what the law says of each; not one the screen `s`
/// gives a fixed value (`fill: {value}`).
fn parameters(art: &Article, artikel: &str, s: &Invulscherm) -> Vec<Value> {
    art.get_parameters()
        .iter()
        .filter(|p| !s.vast.contains_key(&p.name))
        .map(|p| {
            let mut v = veld(&shape::Field::of(p, artikel.to_string()));
            v["beschrijving"] = json!(p.description);
            v
        })
        .collect()
}

/// The inputs of `art`, the article `artikel`, that the screen `s` binds to
/// an earlier screen (`fill`) or asks (`ask`), each as a field: the law
/// derives such a value elsewhere, and a value passed under an input's name
/// stands for its source, so the screen takes it from the earlier screen or
/// from whoever fills it in instead of looking it up. A bound one is marked
/// `invoer`.
fn invoer_velden(art: &Article, artikel: &str, s: &Invulscherm) -> Vec<Value> {
    art.get_inputs()
        .iter()
        .filter_map(|i| {
            let gebonden = s.koppelingen.contains_key(&i.name);
            (gebonden || s.gevraagd.contains(&i.name)).then(|| {
                let mut veld = json!({
                    "naam": i.name,
                    "type": i.input_type,
                    "mag_leeg": i.is_nullable(),
                    "basis": artikel,
                    "beschrijving": i.description,
                });
                if gebonden {
                    veld["invoer"] = json!(true);
                }
                veld
            })
        })
        .collect()
}

/// The outputs of `art`, each by name with its type, unit and description.
fn uitvoer(art: &Article) -> Vec<Value> {
    art.get_outputs()
        .iter()
        .map(|o| {
            let mut v = uitvoer_vorm(o);
            v["naam"] = json!(o.name);
            v
        })
        .collect()
}

/// One screen as a form shows it on `on`: what the UI spec says of it, the
/// fields the law asks (`velden`, with the inputs the screen binds) and, for an article to execute, its
/// outputs (`uitvoer`). What the law does not hold is no error that stops
/// the page: the screen carries it as `fout`, as a view beside a decision
/// does.
fn scherm(corpus: &Corpus, service: &LawExecutionService, s: &Invulscherm, on: NaiveDate) -> Value {
    let mut uit = json!(s);
    let artikel = s.artikel();
    let velden = match &s.soort {
        Schermsoort::Artikel(_) => bron_artikel(service, artikel, on).map(|art| {
            uit["uitvoer"] = json!(uitvoer(art));
            let mut velden = parameters(art, artikel, s);
            velden.extend(invoer_velden(art, artikel, s));
            velden
        }),
        Schermsoort::Indiening(_)
            if !corpus
                .afleiding
                .indieningen
                .iter()
                .any(|i| i.artikel == artikel) =>
        {
            Err(format!("{artikel} is no submission of this case"))
        }
        Schermsoort::Indiening(_) => basis(artikel)
            .and_then(|(law, nummer)| shape::derive(service, law, nummer, on))
            .map(|vorm| in_te_vullen(&vorm))
            .map_err(|e| e.to_string()),
    };
    match velden {
        Ok(velden) => uit["velden"] = json!(velden),
        Err(e) => uit["fout"] = json!(e),
    }
    uit
}

/// Every invulhulp of the case's UI spec as the screens show it on `on`: per
/// invulhulp what the UI spec says of it, and per screen its fields and
/// outputs as the law gives them ([`scherm`]).
///
/// # Errors
///
/// When the corpus does not load.
pub fn invulhulpen(corpus: &Corpus, on: NaiveDate) -> Result<Value> {
    let service = corpus.service()?;
    let hulpen: Vec<Value> = corpus
        .ui_spec
        .invulhulpen
        .iter()
        .map(|h| {
            let mut uit = json!(h);
            uit["schermen"] = h
                .schermen
                .iter()
                .map(|s| scherm(corpus, service, s, on))
                .collect();
            uit
        })
        .collect();
    Ok(Value::Array(hulpen))
}

/// The screens of the invulhulpen of `corpus` that the law in force on `on`
/// gives no ground for, each with why: an article that is not there, or
/// that is no submission of the case where the screen is a form; a field
/// `fill` names that the screen does not ask; a source whose article has no
/// such output. Loading a source refuses the case on one, since the screen
/// would never work.
///
/// # Errors
///
/// When the corpus does not load.
pub fn invulhulpen_zonder_grond(corpus: &Corpus, on: NaiveDate) -> Result<Vec<String>> {
    let service = corpus.service()?;
    let mut uit = Vec::new();
    // Every name an article screen shows, as a field or as a value: only those convert.
    let mut getoond: BTreeSet<String> = BTreeSet::new();
    for h in &corpus.ui_spec.invulhulpen {
        for s in &h.schermen {
            let waar = format!("the screen '{}' of the invulhulp {}", s.id, h.id);
            let gegeven = scherm(corpus, service, s, on);
            if let Some(fout) = gegeven["fout"].as_str() {
                uit.push(format!("{waar}: {fout}"));
                continue;
            }
            let velden: Vec<&str> = gegeven["velden"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v["naam"].as_str())
                .collect();
            if let Ok(art) = bron_artikel(service, s.artikel(), on) {
                // An amount in euros (`format: euro`) is one the law counts in
                // eurocent, on a field and on a value the screen shows.
                for v in ["velden", "uitvoer"]
                    .iter()
                    .flat_map(|k| gegeven[*k].as_array().into_iter().flatten())
                {
                    let naam = v["naam"].as_str().unwrap_or_default();
                    // A submission screen converts nothing (its form keeps eurocent).
                    if matches!(s.soort, Schermsoort::Artikel(_)) {
                        getoond.insert(naam.to_string());
                    }
                    let eenheid = eenheid_van(art, naam);
                    if corpus.ui_spec.veldvorm.get(naam) == Some(&Veldvorm::Euro)
                        && eenheid != Some("eurocent")
                    {
                        let bij = format!("{} (`type_spec.unit`)", s.artikel());
                        uit.push(format!(
                            "{waar}: {}",
                            euro_zonder_eurocent(naam, &bij, eenheid)
                        ));
                    }
                }
                for veld in &s.gevraagd {
                    if !art.get_inputs().iter().any(|i| &i.name == veld) {
                        uit.push(format!(
                            "{waar}: `ask` names '{veld}', which is no input of {}",
                            s.artikel()
                        ));
                    }
                }
                for veld in s.vast.keys() {
                    let van_artikel = art.get_parameters().iter().any(|p| &p.name == veld)
                        || art.get_inputs().iter().any(|i| &i.name == veld);
                    if !van_artikel {
                        uit.push(format!(
                            "{waar}: `fill` fixes '{veld}', which {} does not have",
                            s.artikel()
                        ));
                    }
                }
            }
            for (veld, bron) in &s.koppelingen {
                if !velden.contains(&veld.as_str()) {
                    uit.push(format!(
                        "{waar}: `fill` gives '{veld}', which {} does not ask",
                        s.artikel()
                    ));
                }
                let (artikel, output) = bron.rsplit_once('#').unwrap_or((bron, ""));
                match bron_artikel(service, artikel, on) {
                    Ok(art) if art.get_output_names().contains(&output) => {}
                    Ok(_) => uit.push(format!("{waar}: {artikel} has no output '{output}'")),
                    Err(fout) => uit.push(format!("{waar}: {fout}")),
                }
            }
        }
    }
    // An amount in euros the UI spec names but no screen shows would convert
    // nothing, and would hide a misspelt name.
    uit.extend(
        corpus
            .ui_spec
            .veldvorm
            .iter()
            .filter(|(naam, v)| **v == Veldvorm::Euro && !getoond.contains(*naam))
            .map(|(naam, _)| {
                format!("'{naam}' (`format: euro`): no article screen of an invulhulp shows such a field")
            }),
    );
    Ok(uit)
}

/// What the article `artikel` of a screen of an invulhulp gives on `on` with
/// `velden`, as the cell knows things then, per output: the value, each cell
/// that answered with something, and why it gives none, if so. Executed as a
/// prefill is ([`super::voorinvullen`]), so nothing is recorded.
///
/// # Errors
///
/// Refused when no screen of an invulhulp of the UI spec executes `artikel`:
/// an invulhulp is no way to run any article of the corpus. Also when the
/// corpus does not load, the article is not in force on `on`, or a value
/// cannot be stored.
pub fn invullen(
    corpus: &Corpus,
    cellen: &Cellen,
    artikel: &str,
    velden: &Map<String, Value>,
    on: NaiveDate,
) -> Result<Value> {
    let van_een_scherm = corpus
        .ui_spec
        .invulhulpen
        .iter()
        .flat_map(|h| &h.schermen)
        .any(|s| s.soort == Schermsoort::Artikel(artikel.to_string()));
    if !van_een_scherm {
        return Err(Error::Refused(format!(
            "no screen of an invulhulp executes {artikel}"
        )));
    }
    let service = corpus.service()?;
    let art = bron_artikel(service, artikel, on).map_err(Error::Refused)?;
    let schermen: Vec<&Invulscherm> = corpus
        .ui_spec
        .invulhulpen
        .iter()
        .flat_map(|h| &h.schermen)
        .filter(|s| s.soort == Schermsoort::Artikel(artikel.to_string()))
        .collect();
    let mut velden = velden.clone();
    for s in &schermen {
        for (veld, waarde) in &s.vast {
            velden.insert(veld.clone(), waarde.clone());
        }
        // An asked input left empty is empty, not looked up.
        for i in art.get_inputs() {
            if s.gevraagd.contains(&i.name) && i.is_nullable() {
                velden.entry(i.name.clone()).or_insert(Value::Null);
            }
        }
    }
    // The inputs a screen executing this article binds to an earlier screen,
    // asks or fixes: their value stands for their source, and no other
    // field's does. The set spans every invulhulp of the case: two that bind
    // different inputs of one article would each accept the other's.
    let gebonden: BTreeSet<String> = schermen
        .iter()
        .flat_map(|s| s.koppelingen.keys().chain(&s.gevraagd).chain(s.vast.keys()))
        .filter(|veld| art.get_inputs().iter().any(|i| &i.name == *veld))
        .cloned()
        .collect();
    let bronnen = art
        .get_outputs()
        .iter()
        .map(|o| (o.name.clone(), format!("{artikel}#{}", o.name)));
    Ok(Value::Object(uit_bronnen(
        service, cellen, bronnen, &velden, &gebonden, on,
    )?))
}
