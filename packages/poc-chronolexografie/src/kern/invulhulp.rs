//! What the app does with an invulhulp of the UI spec
//! ([`crate::ui_spec::Invulhulp`]): the fields and outputs of each screen as
//! the law gives them ([`invulhulpen`]), the checks of its screens against
//! the law ([`invulhulpen_zonder_grond`]), and executing the article of a
//! screen on what it holds ([`invullen`]). Nothing here records: an answer
//! of an invulhulp is no legal fact in a chronicle.

use chrono::NaiveDate;
use regelrecht_engine::LawExecutionService;
use regelrecht_law_model::Article;
use serde_json::{Map, Value, json};

use super::{Cellen, Corpus, Result, basis, in_te_vullen, uit_bronnen};
use crate::ui_spec::{Invulscherm, Schermsoort};
use regelrecht_cel::{Error, shape};

/// The article `artikel` (`<regelwerk>#<article>`) in the law in force on
/// `on`, or why there is none.
fn artikel_op<'s>(
    service: &'s LawExecutionService,
    artikel: &str,
    on: NaiveDate,
) -> std::result::Result<&'s Article, String> {
    let (law, nummer) = artikel
        .split_once('#')
        .ok_or_else(|| format!("'{artikel}' names no article"))?;
    service
        .resolver()
        .get_law_for_date(law, Some(on))
        .ok_or_else(|| format!("'{law}' is not in force on {on}"))?
        .find_article_by_number(nummer)
        .ok_or_else(|| format!("'{law}' has no article {nummer} on {on}"))
}

/// The parameters of `art`, the article `artikel`, as a form asks them: by
/// name, type, whether they may stay empty, the article and what the law
/// says of each. The engine fills a required date it is not given with the
/// day ([`regelrecht_cel::Cell::consult`]), so such a date may stay empty
/// as well.
fn parameters(art: &Article, artikel: &str) -> Vec<Value> {
    art.get_parameters()
        .iter()
        .map(|p| {
            json!({
                "naam": p.name,
                "type": p.param_type,
                "mag_leeg": p.nullable.unwrap_or(false) || p.required == Some(false),
                "basis": artikel,
                "beschrijving": p.description,
            })
        })
        .collect()
}

/// The outputs of `art`, each with its type, unit and description.
fn uitvoer(art: &Article) -> Vec<Value> {
    art.get_outputs()
        .iter()
        .map(|o| {
            json!({
                "naam": o.name,
                "type": o.output_type,
                "eenheid": o.type_spec.as_ref().and_then(|t| t.unit.as_deref()),
                "beschrijving": o.description,
            })
        })
        .collect()
}

/// One screen as a form shows it on `on`: what the UI spec says of it, the
/// fields the law asks (`velden`) and, for an article to execute, its
/// outputs (`uitvoer`). What the law does not hold is no error that stops
/// the page: the screen carries it as `fout`, as a view beside a decision
/// does.
fn scherm(service: &LawExecutionService, s: &Invulscherm, on: NaiveDate) -> Value {
    let mut uit = json!(s);
    let artikel = s.artikel();
    let velden = match &s.soort {
        Schermsoort::Artikel(_) => artikel_op(service, artikel, on).map(|art| {
            uit["uitvoer"] = json!(uitvoer(art));
            parameters(art, artikel)
        }),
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
/// outputs as the law gives them ([`scherm`]); with the field the login
/// fills (`inlogveld`), which a screen never asks.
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
            uit["schermen"] = h.schermen.iter().map(|s| scherm(service, s, on)).collect();
            uit["inlogveld"] = json!(corpus.casus.inloggen.as_ref().map(|i| &i.veld));
            uit
        })
        .collect();
    Ok(Value::Array(hulpen))
}

/// The screens of the invulhulpen of `corpus` that the law in force on `on`
/// gives no ground for, each with why: an article that is not there, or
/// that establishes no submission where the screen is a form; a field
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
    for h in &corpus.ui_spec.invulhulpen {
        for s in &h.schermen {
            let waar = format!("the screen '{}' of the invulhulp {}", s.id, h.id);
            let gegeven = scherm(service, s, on);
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
            for (veld, bron) in &s.koppelingen {
                if !velden.contains(&veld.as_str()) {
                    uit.push(format!(
                        "{waar}: `fill` gives '{veld}', which {} does not ask",
                        s.artikel()
                    ));
                }
                let (artikel, output) = bron.rsplit_once('#').unwrap_or((bron, ""));
                match artikel_op(service, artikel, on) {
                    Ok(art) if art.get_output_names().contains(&output) => {}
                    Ok(_) => uit.push(format!("{waar}: {artikel} has no output '{output}'")),
                    Err(fout) => uit.push(format!("{waar}: {fout}")),
                }
            }
        }
    }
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
    let art = artikel_op(service, artikel, on).map_err(Error::Refused)?;
    let bronnen = art
        .get_outputs()
        .iter()
        .map(|o| (o.name.clone(), format!("{artikel}#{}", o.name)));
    Ok(Value::Object(uit_bronnen(
        service, cellen, bronnen, velden, on,
    )?))
}
