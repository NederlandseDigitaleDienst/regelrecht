//! What the UI spec says of an application before a cell records it: that
//! an applicant has one application at a time
//! ([`crate::ui_spec::EenLopend`], `single_open`), and that a field holds a
//! value of a shape ([`crate::ui_spec::Veldvorm`], `format`). A submission
//! in this poc holds its fields to their shape ([`in_vorm`], from
//! [`crate::kern::record`]). Loading a source refuses a case whose UI spec
//! names a field the law does not ask so ([`perioden_zonder_veld`],
//! [`vormen_zonder_tekstveld`]).
//!
//! One application at a time ([`in_de_weg`], [`een_tegelijk`]) needs the
//! field that names who applies. The poc knows no such field, so it does not
//! call them: they are for a server that does, and holds every route by
//! which an application comes in to them.

use chrono::NaiveDate;
use regelrecht_cel::{Error, Gram, shape};
use regelrecht_engine::ParameterType;
use serde_json::{Map, Value};

use crate::kern::{Cellen, Corpus, Result, bron_artikel, eenheid_van, euro_zonder_eurocent};
use crate::ui_spec::{NaBesluit, Veldvorm};

/// The form of the submission under `artikel` (`<regelwerk>#<article>`) on `on`.
fn vorm(corpus: &Corpus, artikel: &str, on: NaiveDate) -> Result<shape::Shape> {
    let (law, article) = artikel
        .split_once('#')
        .ok_or_else(|| Error::Setup(format!("'{artikel}' names no article")))?;
    shape::derive(corpus.service()?, law, article, on)
}

/// The fields of `per` (`single_open`) the case's application does not hold in
/// the law in force on `on`, each with why. Loading a source refuses the case
/// on one ([`crate::bundel::uit_bron`]), since no application would ever hold
/// the same value in it.
///
/// # Errors
///
/// When the corpus does not load, or the application does not derive.
pub fn perioden_zonder_veld(corpus: &Corpus, on: NaiveDate) -> Result<Vec<String>> {
    let Some(regel) = &corpus.ui_spec.een_lopend else {
        return Ok(Vec::new());
    };
    let aanvraag = vorm(corpus, &corpus.casus.artikel, on)?;
    Ok(regel
        .per
        .iter()
        .filter(|veld| aanvraag.field(veld).is_none())
        .map(|veld| {
            format!(
                "'{veld}' (`per` of `single_open`): the application under {} holds no such field",
                corpus.casus.artikel
            )
        })
        .collect())
}

/// The fields with a shape (`format`) that no submission of the case asks as a
/// text in the law in force on `on`, each with why: a field no form holds, or
/// one of another type, such as a yes or no. Loading a source refuses the case
/// on one ([`crate::bundel::uit_bron`]), since no form would ever check it.
///
/// # Errors
///
/// When the corpus does not load, or a submission does not derive.
pub fn vormen_zonder_tekstveld(corpus: &Corpus, on: NaiveDate) -> Result<Vec<String>> {
    if corpus.ui_spec.veldvorm.is_empty() {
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
        .filter_map(|(veld, v)| {
            let types: Vec<ParameterType> = vormen
                .iter()
                .filter_map(|s| s.field(veld))
                .map(|f| f.type_)
                .collect();
            // An amount in euros may be a field of no submission: a value an
            // invulhulp shows, or a field of its screens. Where a submission
            // holds it, the law counts it in eurocent.
            let fout = if !v.is_tekst() {
                let eenheden: Vec<(&str, Option<&str>)> = vormen
                    .iter()
                    .filter_map(|s| s.field(veld))
                    .map(|f| {
                        let waar = f.first_declared_by();
                        let art = corpus
                            .service()
                            .ok()
                            .and_then(|svc| bron_artikel(svc, waar, on).ok());
                        (waar, art.and_then(|a| eenheid_van(a, veld)))
                    })
                    .collect();
                match eenheden.iter().find(|(_, e)| *e != Some("eurocent")) {
                    Some((waar, eenheid)) => {
                        return Some(euro_zonder_eurocent(veld, waar, *eenheid));
                    }
                    None => return None,
                }
            } else if types.is_empty() {
                "no submission of the case holds such a field".to_string()
            } else if types.iter().any(|t| *t != ParameterType::String) {
                "the law asks it as something other than a text".to_string()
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
        if !vorm.is_tekst() {
            match velden.get(veld) {
                None | Some(Value::Null) => {}
                Some(w) => Veldvorm::eurocent(w)
                    .map_err(|waarom| Error::Refused(format!("'{veld}' is {waarom}")))?,
            }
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

/// Whether two values of a field of `per` are the same period: the same
/// value, a number and the same number as text (a year typed and a year
/// computed), or both absent.
fn zelfde(a: Option<&Value>, b: Option<&Value>) -> bool {
    fn kaal(v: Option<&Value>) -> Option<String> {
        match v? {
            Value::Null => None,
            Value::String(s) => Some(s.trim().to_string()),
            Value::Number(n) => Some(match n.as_f64() {
                Some(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{f:.0}"),
                _ => n.to_string(),
            }),
            other => Some(other.to_string()),
        }
    }
    kaal(a) == kaal(b)
}

/// The application that stands in the way of a new one under `artikel` with
/// `velden`, where the UI spec holds an applicant to one at a time
/// (`single_open`) and `artikel` is the case's own: the first record under
/// that article, in any cell, that holds the same applicant in `aanvrager`
/// (the field that identifies who applies) and the same values in the
/// fields of `per`, and that waits for a decision ([`crate::stand::Antwoord::wacht`]: not
/// decided on yet, or decided on by a decision that was revoked with a new
/// one to follow). One that is decided on stands in the way only where the
/// UI spec says so (`after_decision: refuse`). `None` when nothing does.
///
/// # Errors
///
/// When the corpus does not load, or a record names no article.
pub fn in_de_weg<'c>(
    corpus: &Corpus,
    cellen: &'c Cellen,
    artikel: &str,
    aanvrager: &str,
    velden: &Map<String, Value>,
) -> Result<Option<&'c Gram>> {
    let Some(regel) = &corpus.ui_spec.een_lopend else {
        return Ok(None);
    };
    if artikel != corpus.casus.artikel {
        return Ok(None);
    }
    let Some(wie) = velden.get(aanvrager).filter(|w| !w.is_null()) else {
        return Ok(None);
    };
    for cel in std::iter::once(&cellen.eigen).chain(&cellen.andere) {
        let eerder: Vec<&Gram> = cel
            .grams()
            .iter()
            .filter(|g| {
                g.basis == artikel
                    && g.fields.get(aanvrager) == Some(wie)
                    && regel
                        .per
                        .iter()
                        .all(|p| zelfde(g.fields.get(p), velden.get(p)))
            })
            .collect();
        if eerder.is_empty() {
            continue;
        }
        let stand = corpus.stand(cel.grams())?;
        let staat = eerder
            .into_iter()
            .find(|g| match stand.antwoorden.get(&g.id) {
                // No submission, so no application.
                None => false,
                Some(a) => a.wacht().is_some() || regel.na_besluit == NaBesluit::Refuse,
            });
        if staat.is_some() {
            return Ok(staat);
        }
    }
    Ok(None)
}

/// [`in_de_weg`] as a refusal: what a server answers a new application
/// with, naming the one that stands in the way.
///
/// # Errors
///
/// [`Error::Refused`] when an application stands in the way, and as
/// [`in_de_weg`].
pub fn een_tegelijk(
    corpus: &Corpus,
    cellen: &Cellen,
    artikel: &str,
    aanvrager: &str,
    velden: &Map<String, Value>,
) -> Result<()> {
    let Some(eerder) = in_de_weg(corpus, cellen, artikel, aanvrager, velden)? else {
        return Ok(());
    };
    let per = corpus
        .ui_spec
        .een_lopend
        .as_ref()
        .map(|r| r.per.as_slice())
        .unwrap_or_default();
    let periode = if per.is_empty() {
        String::new()
    } else {
        format!(" with the same {}", per.join(", "))
    };
    Err(Error::Refused(format!(
        "the applicant already has an application{periode} (`single_open`): {} of {}; \
         a new one is not taken",
        eerder.id, eerder.recorded_on
    )))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_period_is_the_same_value_as_text_or_as_a_number() {
        let (a, b, c, d) = (json!(2027), json!("2027"), json!(2027.0), json!(" 2027 "));
        for (x, y) in [(&a, &b), (&a, &c), (&b, &d), (&a, &a)] {
            assert!(zelfde(Some(x), Some(y)), "{x} {y}");
        }
        assert!(zelfde(None, Some(&Value::Null)));
        assert!(zelfde(None, None));
        assert!(!zelfde(Some(&a), Some(&json!(2028))));
        assert!(!zelfde(Some(&a), None));
        assert!(!zelfde(Some(&json!(true)), Some(&json!(false))));
    }
}
