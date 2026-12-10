//! A value of a regelwerk that a text of the UI spec names, rather than
//! stating it itself. A label or a line of help writes
//! `{<regelwerk>#<article>#<name>}`, and the screen shows what that article
//! defines under that name (`definitions`) in the version in force on the
//! play date:
//!
//! ```yaml
//! label: Is uw vermogen lager dan {wet_op_de_zorgtoeslag#3#vermogensgrens_verzekerde}?
//! ```
//!
//! The value travels with its unit ([`super::eenheid_van`]): a screen writes
//! an amount in `unit: eurocent` in euros, as it does for a field with
//! `format: euro`, so the UI spec states no amount the law already gives.
//! Loading a source refuses a reference to a value the law does not define,
//! or to one that is no single value, such as a table
//! ([`wetswaarden_zonder_grond`]). It checks on the play date of the case; a
//! screen on another date shows a reference the version of that date does
//! not define as it stands. Only the texts of the fields (`fields`) and of
//! the invulhulpen (`assist`) may carry a reference: a screen fills in no
//! other.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use serde_json::{Value, json};

use super::{Corpus, Result, bron_artikel, eenheid_van};

/// Every reference `{<regelwerk>#<article>#<name>}` in `tekst`, as the text
/// between the braces. A placeholder without two `#`, such as `{iban}`,
/// names a field of the form and is no reference.
fn in_tekst(tekst: &str) -> impl Iterator<Item = &str> {
    tekst.split('{').skip(1).filter_map(|stuk| {
        let binnen = stuk.split_once('}')?.0;
        let delen: Vec<&str> = binnen.split('#').collect();
        let heel = delen.len() == 3
            && delen
                .iter()
                .all(|d| !d.is_empty() && !d.contains(char::is_whitespace));
        heel.then_some(binnen)
    })
}

/// Every reference in the strings of `waarde`, at any depth.
fn in_waarde<'a>(waarde: &'a Value, uit: &mut Vec<&'a str>) {
    match waarde {
        Value::String(s) => uit.extend(in_tekst(s)),
        Value::Array(a) => a.iter().for_each(|w| in_waarde(w, uit)),
        Value::Object(o) => o.values().for_each(|w| in_waarde(w, uit)),
        _ => {}
    }
}

/// The references in the texts of the UI spec: those of its fields
/// (`fields`) and those of its invulhulpen (`assist`).
fn verwijzingen(corpus: &Corpus) -> Vec<String> {
    let teksten = serde_json::to_value(&corpus.ui_spec.teksten).unwrap_or(Value::Null);
    let hulpen = serde_json::to_value(&corpus.ui_spec.invulhulpen).unwrap_or(Value::Null);
    let mut uit = Vec::new();
    in_waarde(&teksten, &mut uit);
    in_waarde(&hulpen, &mut uit);
    let mut uit: Vec<String> = uit.into_iter().map(str::to_string).collect();
    uit.sort();
    uit.dedup();
    uit
}

/// The value a reference names in the law in force on `on`, with its unit,
/// or why there is none.
fn waarde(corpus: &Corpus, verwijzing: &str, on: NaiveDate) -> std::result::Result<Value, String> {
    let service = corpus.service().map_err(|e| e.to_string())?;
    let (artikel, naam) = verwijzing
        .rsplit_once('#')
        .ok_or_else(|| format!("'{verwijzing}' names no value"))?;
    let art = bron_artikel(service, artikel, on)?;
    let definitie = art
        .get_definitions()
        .and_then(|d| d.get(naam))
        .ok_or_else(|| format!("{artikel} defines no '{naam}' (`definitions`)"))?;
    let waarde = serde_json::to_value(definitie.value()).map_err(|e| e.to_string())?;
    if waarde.is_array() || waarde.is_object() || waarde.is_null() {
        return Err(format!(
            "'{naam}' of {artikel} is no single value a text can name"
        ));
    }
    Ok(json!({ "waarde": waarde, "eenheid": eenheid_van(art, naam) }))
}

/// Per reference in the texts of the UI spec, the value it names on `on`
/// and its unit (`waarde`, `eenheid`). A reference without a value is left
/// out; loading a source has refused it ([`wetswaarden_zonder_grond`]).
pub fn wetswaarden(corpus: &Corpus, on: NaiveDate) -> BTreeMap<String, Value> {
    verwijzingen(corpus)
        .into_iter()
        .filter_map(|v| waarde(corpus, &v, on).ok().map(|w| (v, w)))
        .collect()
}

/// The references in the texts of the UI spec that name no value of the law
/// in force on `on`, each with why. Loading a source refuses the case on one
/// ([`crate::bundel::uit_bron`]), since the screen would show the reference
/// itself.
///
/// # Errors
///
/// When the corpus does not load.
pub fn wetswaarden_zonder_grond(corpus: &Corpus, on: NaiveDate) -> Result<Vec<String>> {
    corpus.service()?;
    Ok(verwijzingen(corpus)
        .into_iter()
        .filter_map(|v| {
            waarde(corpus, &v, on)
                .err()
                .map(|waarom| format!("the UI spec names {{{v}}}: {waarom}"))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::in_tekst;

    #[test]
    fn a_reference_names_a_regelwerk_an_article_and_a_value() {
        let tekst =
            "Lager dan {wet#3#grens}, of {wet#2.1#samen}? Rekening {iban}, {a#b} en {x# #y}.";
        assert_eq!(
            in_tekst(tekst).collect::<Vec<_>>(),
            ["wet#3#grens", "wet#2.1#samen"]
        );
    }
}
