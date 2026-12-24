//! What the UI spec says of an application before a cell records it: that
//! a field holds a value of a shape ([`crate::ui_spec::Veldvorm`],
//! `format`). A submission in this poc holds its fields to their shape
//! ([`in_vorm`], from [`crate::kern::record`]). Loading a source refuses a
//! case whose UI spec names a field the law does not ask so
//! ([`vormen_zonder_tekstveld`]).
//!
//! Whether an application may be taken at all is not the UI spec's to say:
//! a cell records every application, and what follows from one, such as a
//! refusal because an earlier one still waits, the policy of the case says.

use chrono::NaiveDate;
use regelrecht_cel::{Error, shape};
use regelrecht_engine::ParameterType;
use serde_json::{Map, Value};

use crate::kern::{Corpus, Result};

/// The form of the submission under `artikel` (`<regelwerk>#<article>`) on `on`.
fn vorm(corpus: &Corpus, artikel: &str, on: NaiveDate) -> Result<shape::Shape> {
    let (law, article) = artikel
        .split_once('#')
        .ok_or_else(|| Error::Setup(format!("'{artikel}' names no article")))?;
    shape::derive(corpus.service()?, law, article, on)
}

/// The fields with a text shape (`format`) that no submission of the case
/// asks as a text in the law in force on `on`, each with why: a field no form
/// holds, or one of another type, such as a yes or no. Loading a source
/// refuses the case on one ([`crate::bundel::uit_bron`]), since no form would
/// ever check it. An amount in euros (`format: euro`) is no shape of a
/// submission: only the screens of an invulhulp convert it, and
/// [`crate::kern::invulhulpen_zonder_grond`] checks those.
///
/// # Errors
///
/// When the corpus does not load, or a submission does not derive.
pub fn vormen_zonder_tekstveld(corpus: &Corpus, on: NaiveDate) -> Result<Vec<String>> {
    if !corpus.ui_spec.veldvorm.values().any(|v| v.is_tekst()) {
        return Ok(Vec::new());
    }
    let mut vormen = Vec::new();
    for i in &corpus.afleiding.indieningen {
        vormen.push(vorm(corpus, &i.artikel, on)?);
    }
    Ok(corpus
        .ui_spec
        .veldvorm
        .iter()
        .filter(|(_, v)| v.is_tekst())
        .filter_map(|(veld, v)| {
            let types: Vec<ParameterType> = vormen
                .iter()
                .filter_map(|s| s.field(veld))
                .map(|f| f.type_)
                .collect();
            let fout = if types.is_empty() {
                "no submission of the case holds such a field"
            } else if types.iter().any(|t| *t != ParameterType::String) {
                "the law asks it as something other than a text"
            } else {
                return None;
            };
            Some(format!("'{veld}' (`format: {}`): {fout}", v.naam()))
        })
        .collect())
}

/// Hold `velden` of a submission to the shapes the UI spec gives them
/// (`format`): a text of the shape stays, as a record holds it (an IBAN
/// without spaces, in capitals). A field without a value has no shape:
/// whether it may be empty is not this check's to say.
///
/// # Errors
///
/// [`Error::Refused`] for a field whose value has another shape.
pub fn in_vorm(corpus: &Corpus, velden: &mut Map<String, Value>) -> Result<()> {
    for (veld, vorm) in &corpus.ui_spec.veldvorm {
        // An amount in euros is no shape of a submission (vormen_zonder_tekstveld).
        if !vorm.is_tekst() {
            continue;
        }
        let genormaliseerd = match velden.get(veld) {
            None | Some(Value::Null) => continue,
            Some(Value::String(s)) if s.trim().is_empty() => continue,
            Some(Value::String(s)) => vorm.genormaliseerd(s),
            Some(_) => Err("no text".to_string()),
        }
        .map_err(|waarom| Error::Refused(format!("'{veld}' is {waarom}")))?;
        velden.insert(veld.clone(), Value::String(genormaliseerd));
    }
    Ok(())
}
