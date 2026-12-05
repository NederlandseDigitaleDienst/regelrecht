//! What a screen that shows a recorded submission says where the app fills
//! in the words otherwise: the value of a field (`record: {text}`), such as
//! the decision an application asks for, and the row that names the article
//! a record rests on (`record_ground` on an element):
//!
//! ```yaml
//! - id: AANVRAAG
//!   record_ground:
//!     'regeling_x#3': '{regeling_x#3} jo. {regeling_x#5|5}, {regeling_x#6|6} en {regeling_x#7|7}'
//!     'regeling_x#4': '{regeling_x#4} jo. {regeling_x#8|artikel 8}'
//!   fields:
//!     - name: gevraagd_besluit
//!       record:
//!         text: 'Bijdrage over {tijdvak} ({regeling_x#3})'
//!         on_form:
//!           'regeling_x#4': {text: 'Aanvulling over {tijdvak}'}
//! ```
//!
//! Such a text stands in the place of the value. In it `{field}` is the
//! value of a field of the record, `{<regelwerk>#<article>}` the name of
//! that article as a screen writes it, and `{<regelwerk>#<article>|words}`
//! those words; an article is a link where the UI spec links its regelwerk
//! (`law_links`). A form is the article of the record shown,
//! `<regelwerk>#<article>`: `record_ground` says it per form, and a field's
//! `record.on_form` goes over its `record.text` on that form. Without these
//! keys a screen shows what it showed before.
//!
//! Refused: an empty text, a `{` without its `}` or the other way round, a
//! placeholder that names nothing or holds a space in a field's name, an
//! article that is no `<regelwerk>#<article>`, empty words after a `|`, a
//! form that is no `<regelwerk>#<article>`, an unknown key, and two elements
//! that say it differently for one field or one form.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::{Element, element_name};

/// The text of a field of a record on one form (`record.on_form`). An
/// unknown key is refused.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OpFormulier {
    text: String,
}

/// What the UI spec says of the value of one field on a record: its text
/// (`record.text`) and per form the text that goes over it
/// (`record.on_form`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Veldwaarde {
    pub text: Option<String>,
    pub on_form: BTreeMap<String, String>,
}

/// Check the text `tekst` of `wat` (for a message): not empty, and every
/// placeholder a field, an article, or an article with words.
fn controleer(tekst: &str, wat: &str) -> Result<(), String> {
    if tekst.trim().is_empty() {
        return Err(format!(
            "the UI spec: {wat} is empty; leave it out for what the screen shows of itself"
        ));
    }
    let mut rest = tekst;
    loop {
        let open = rest.find('{');
        let dicht = rest.find('}');
        let (Some(open), Some(dicht)) = (open, dicht) else {
            if open.is_some() || dicht.is_some() {
                return Err(format!(
                    "the UI spec: {wat} holds a `{{` without its `}}`, or the other way round"
                ));
            }
            return Ok(());
        };
        if dicht < open {
            return Err(format!("the UI spec: {wat} holds a `}}` before its `{{`"));
        }
        let binnen = &rest[open + 1..dicht];
        if binnen.contains('{') {
            return Err(format!(
                "the UI spec: {wat} holds a `{{` inside a placeholder"
            ));
        }
        if binnen.contains('#') {
            let (artikel, woorden) = match binnen.split_once('|') {
                Some((a, w)) => (a, Some(w)),
                None => (binnen, None),
            };
            if !regelrecht_law_model::is_article_reference(artikel) {
                return Err(format!(
                    "the UI spec: {wat} names '{artikel}', which is no <regelwerk>#<article>"
                ));
            }
            if woorden.is_some_and(|w| w.trim().is_empty()) {
                return Err(format!(
                    "the UI spec: {wat} gives '{artikel}' no words after the `|`; leave the `|` \
                     out for the name of the article"
                ));
            }
        } else if binnen.is_empty() || binnen.contains(char::is_whitespace) || binnen.contains('|')
        {
            return Err(format!(
                "the UI spec: {wat} holds the placeholder '{{{binnen}}}', which is no field and \
                 no <regelwerk>#<article>"
            ));
        }
        rest = &rest[dicht + 1..];
    }
}

/// Whether `formulier` names a form as the article of a record.
fn is_formulier(formulier: &str) -> bool {
    regelrecht_law_model::is_article_reference(formulier)
}

/// Per form the text of the row that names the article a record rests on
/// (`record_ground`), over every element.
pub(super) fn grondslag(elements: &[Element]) -> Result<BTreeMap<String, String>, String> {
    let mut uit: BTreeMap<String, (String, String)> = BTreeMap::new();
    for (i, element) in elements.iter().enumerate() {
        let naam = element_name(element.id.as_ref(), i);
        let Some(v) = &element.record_ground else {
            continue;
        };
        let per: BTreeMap<String, String> =
            serde_yaml_ng::from_value(v.clone()).map_err(|fout| {
                format!(
                    "the UI spec: `record_ground` of {naam} is a map of a form, \
                     <regelwerk>#<article>, to a text: {fout}"
                )
            })?;
        if per.is_empty() {
            return Err(format!(
                "the UI spec: `record_ground` of {naam} names no form"
            ));
        }
        for (formulier, tekst) in per {
            if !is_formulier(&formulier) {
                return Err(format!(
                    "the UI spec: `record_ground` of {naam} names the form '{formulier}', which \
                     is no <regelwerk>#<article>"
                ));
            }
            controleer(
                &tekst,
                &format!("`record_ground` of {naam} for '{formulier}'"),
            )?;
            match uit.get(&formulier) {
                Some((eerder, door)) if *eerder != tekst => {
                    return Err(format!(
                        "the UI spec: {door} and {naam} give different `record_ground` for \
                         '{formulier}'"
                    ));
                }
                Some(_) => {}
                None => {
                    uit.insert(formulier, (tekst, naam.clone()));
                }
            }
        }
    }
    Ok(uit.into_iter().map(|(f, (t, _))| (f, t)).collect())
}

/// Per field the text of its value on a record (`record.text`,
/// `record.on_form`), over every element.
pub(super) fn per_veld(elements: &[Element]) -> Result<BTreeMap<String, Veldwaarde>, String> {
    let mut uit: BTreeMap<String, Veldwaarde> = BTreeMap::new();
    let mut door: BTreeMap<(String, String), String> = BTreeMap::new();
    for (i, element) in elements.iter().enumerate() {
        let naam = element_name(element.id.as_ref(), i);
        for field in &element.fields {
            let Some(record) = &field.record else {
                continue;
            };
            if record.text.is_none() && record.on_form.is_none() {
                continue;
            }
            let Some(veld) = field.name.as_deref().filter(|v| !v.is_empty()) else {
                return Err(format!(
                    "the UI spec: {naam} gives `record.text` to a field without a `name`"
                ));
            };
            let gegeven = record
                .text
                .iter()
                .map(|t| (String::new(), t.clone()))
                .chain(
                    record
                        .on_form
                        .iter()
                        .flatten()
                        .map(|(f, t)| (f.clone(), t.text.clone())),
                );
            for (formulier, tekst) in gegeven {
                let wat = if formulier.is_empty() {
                    format!("`record.text` of '{veld}' in {naam}")
                } else if is_formulier(&formulier) {
                    format!("`record.on_form` '{formulier}' of '{veld}' in {naam}")
                } else {
                    return Err(format!(
                        "the UI spec: {naam} gives '{veld}' a text `record.on_form` \
                         '{formulier}', which is no <regelwerk>#<article>"
                    ));
                };
                controleer(&tekst, &wat)?;
                let waarde = uit.entry(veld.to_string()).or_default();
                let eerder = if formulier.is_empty() {
                    waarde.text.replace(tekst.clone())
                } else {
                    waarde.on_form.insert(formulier.clone(), tekst.clone())
                };
                let sleutel = (veld.to_string(), formulier);
                if eerder.is_some_and(|e| e != tekst) {
                    return Err(format!(
                        "the UI spec: {} and {naam} give '{veld}' a different text on a record",
                        door.get(&sleutel).map_or("an element", String::as_str)
                    ));
                }
                door.entry(sleutel).or_insert_with(|| naam.clone());
            }
        }
    }
    Ok(uit)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::controleer;

    #[test]
    fn a_text_holds_fields_and_articles_between_braces() {
        for goed in [
            "Vaste tekst",
            "Over {tijdvak}",
            "{regeling_x#3} jo. {regeling_x#5|5}, {regeling_x#6|6} en {regeling_x#7|artikel 7}",
            "{awb#4:13}{tijdvak}",
        ] {
            controleer(goed, "de tekst").unwrap();
        }
        for (fout, waarom) in [
            (" ", "is empty"),
            ("Over {tijdvak", "without its"),
            ("Over tijdvak}", "without its"),
            ("Over }tijdvak{", "before its"),
            ("Over {{tijdvak}}", "inside a placeholder"),
            ("Over {}", "no field"),
            ("Over {het tijdvak}", "no field"),
            ("Over {tijdvak|woorden}", "no field"),
            ("{Regeling X#3}", "no <regelwerk>#<article>"),
            ("{regeling_x#3 lid 2}", "no <regelwerk>#<article>"),
            ("{regeling_x#3| }", "no words"),
        ] {
            let e = controleer(fout, "de tekst").unwrap_err();
            assert!(e.contains(waarom), "{fout}: {e}");
        }
    }
}
