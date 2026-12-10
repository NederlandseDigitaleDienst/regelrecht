//! An invulhulp (`assist` on an element): a row of screens that helps
//! someone work out what the law says for them before anything is
//! recorded ([`Invulhulp`]):
//!
//! ```yaml
//! - id: HULP
//!   element: Kom ik in aanmerking?
//!   assist:
//!     intro: Beantwoord een paar vragen. We bewaren niets.
//!     screens:
//!       - id: criteria
//!         title: Uw beperking
//!         article: regeling_x#1
//!       - id: aanvraag
//!         title: Uw aanvraag
//!         submission: besluit_y#49
//!         fill:
//!           kaart_als_bestuurder: {from: regeling_x#1#komt_in_aanmerking_als_bestuurder}
//! ```
//!
//! Each screen asks the inputs of one article. Which fields those are, the
//! law says: the parameters of the article (`article`), or the fields of the
//! submission it establishes (`submission`). How a field looks comes from the
//! rest of the UI spec, by field name as everywhere (`label`, `help`,
//! `on_form` with the article as its key). A screen with `article` has the
//! engine execute that article and shows its outputs; a screen with
//! `submission` is the application form, and a submission is the one thing an
//! invulhulp may end in.
//!
//! `fill: {<field>: {from: <regelwerk>#<article>#<output>}}` gives a field of
//! the screen the value an output had on an earlier screen. It reads the same
//! as a prefill elsewhere in the UI spec (`fill: {from}` on a field), but it
//! takes what that screen already gave, and executes nothing again: so the
//! article of the source must be the article of an earlier screen with
//! `article`. A submission screen has no output to give.
//!
//! `fill: {<field>: {value: <value>}}` gives a field a value the UI spec
//! fixes: the screen does not show it, and the value goes with every
//! execution. It is for a parameter that only says whose data the law looks
//! up, where the invulhulp asks or binds every input that would look it up.
//!
//! `ask: [<input>, ...]` makes the screen ask inputs of its article instead of
//! having the law derive them: someone who works out what the law says for
//! them states those facts themselves. An asked input is a field like a
//! parameter, and its value stands for its source; an asked input that may be
//! empty and is left empty is passed as empty, never looked up.
//!
//! An invulhulp records nothing: what a screen gives is no legal fact in a
//! chronicle, only an answer on the screen.
//!
//! Refused: an unknown key, a screen without an `id` or with an `id` twice, a
//! screen with both or neither of `article` and `submission`, an article that
//! is no `<regelwerk>#<article>`, a `fill` with both or neither of `from`
//! and `value`, a source that is no `<regelwerk>#<article>#<output>` or that
//! no earlier screen gives, `ask` on a submission screen or naming a field
//! that `fill` gives, two screens that execute one article, and two
//! invulhulpen under one id.
//! Whether the article has those parameters and outputs, the law says:
//! loading a source checks it
//! ([`crate::kern::invulhulpen_zonder_grond`]).

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use super::{Element, element_name};

/// An invulhulp: its screens, in order, under the element that holds it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Invulhulp {
    /// The element's id, by which a screen links to it.
    pub id: String,
    /// The element's name (`element`), as the screen is titled.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub titel: Option<String>,
    /// The sentence over the first screen (`intro`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aanhef: Option<String>,
    pub schermen: Vec<Invulscherm>,
}

/// One screen of an [`Invulhulp`].
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Invulscherm {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub titel: Option<String>,
    /// A line under the title (`help`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    /// What the screen asks the inputs of.
    #[serde(flatten)]
    pub soort: Schermsoort,
    /// Per field of the screen, the output of an earlier screen it takes
    /// (`fill`), as `<regelwerk>#<article>#<output>`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub koppelingen: BTreeMap<String, String>,
    /// Per field of the screen, the value the UI spec fixes for it
    /// (`fill: {value}`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub vast: BTreeMap<String, serde_json::Value>,
    /// The inputs of the article the screen asks instead of deriving them
    /// (`ask`).
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub gevraagd: BTreeSet<String>,
}

impl Invulscherm {
    /// The article the screen asks the inputs of, `<regelwerk>#<article>`.
    pub fn artikel(&self) -> &str {
        match &self.soort {
            Schermsoort::Artikel(a) | Schermsoort::Indiening(a) => a,
        }
    }
}

/// What a screen of an invulhulp asks the inputs of.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Schermsoort {
    /// An article the engine executes, `<regelwerk>#<article>`: the screen
    /// asks its parameters and shows its outputs.
    Artikel(String),
    /// The submission an article establishes, `<regelwerk>#<article>`: the
    /// screen is its application form.
    Indiening(String),
}

/// `assist` as the UI spec writes it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Assist {
    intro: Option<String>,
    #[serde(default)]
    screens: Vec<Screen>,
}

/// One screen as the UI spec writes it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Screen {
    id: Option<String>,
    title: Option<String>,
    help: Option<String>,
    article: Option<String>,
    submission: Option<String>,
    #[serde(default)]
    fill: BTreeMap<String, Fill>,
    #[serde(default)]
    ask: Vec<String>,
}

/// Where a field of a screen takes its value from (`fill`): an output of an
/// earlier screen (`from`) or a value the UI spec fixes (`value`).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fill {
    from: Option<String>,
    value: Option<serde_json::Value>,
}

/// Every invulhulp among `elements`, in their order.
///
/// # Errors
///
/// What the module refuses, with the element and the screen it is in.
pub(super) fn lees(elements: &[Element]) -> Result<Vec<Invulhulp>, String> {
    let mut uit: Vec<Invulhulp> = Vec::new();
    for (i, e) in elements.iter().enumerate() {
        let Some(assist) = &e.assist else { continue };
        let naam = element_name(e.id.as_ref(), i);
        let assist: Assist = serde_yaml_ng::from_value(assist.clone())
            .map_err(|fout| format!("the UI spec: `assist` of {naam}: {fout}"))?;
        if uit.iter().any(|h| h.id == naam) {
            return Err(format!(
                "the UI spec: two elements hold an invulhulp as {naam}"
            ));
        }
        uit.push(Invulhulp {
            schermen: schermen(&naam, assist.screens)?,
            id: naam,
            titel: e.element.clone(),
            aanhef: assist.intro,
        });
    }
    Ok(uit)
}

/// The screens of the invulhulp of the element `naam`, each checked against
/// those before it.
fn schermen(naam: &str, screens: Vec<Screen>) -> Result<Vec<Invulscherm>, String> {
    if screens.is_empty() {
        return Err(format!("the UI spec: `assist` of {naam} has no `screens`"));
    }
    let mut ids: BTreeSet<String> = BTreeSet::new();
    // The articles an earlier screen executes: a source may read those only.
    let mut uitgevoerd: BTreeSet<String> = BTreeSet::new();
    let mut uit = Vec::new();
    for screen in screens {
        let Some(id) = screen.id.filter(|id| !id.is_empty()) else {
            return Err(format!("the UI spec: a screen of {naam} has no `id`"));
        };
        if !ids.insert(id.clone()) {
            return Err(format!("the UI spec: {naam} has two screens '{id}'"));
        }
        let waar = format!("the screen '{id}' of {naam}");
        let soort = match (screen.article, screen.submission) {
            (Some(a), None) => Schermsoort::Artikel(artikel(&waar, "article", a)?),
            (None, Some(a)) => Schermsoort::Indiening(artikel(&waar, "submission", a)?),
            _ => {
                return Err(format!(
                    "the UI spec: {waar} names one of `article` (an article to execute) and \
                     `submission` (the form of a submission)"
                ));
            }
        };
        let mut koppelingen = BTreeMap::new();
        let mut vast = BTreeMap::new();
        for (veld, fill) in screen.fill {
            let from = match fill {
                Fill {
                    from: Some(from),
                    value: None,
                } => from,
                Fill {
                    from: None,
                    value: Some(value),
                } => {
                    vast.insert(veld, value);
                    continue;
                }
                _ => {
                    return Err(format!(
                        "the UI spec: {waar} fills '{veld}' with one of `from` (an output of an \
                         earlier screen) and `value` (a fixed value)"
                    ));
                }
            };
            let bron = from
                .rsplit_once('#')
                .filter(|(a, o)| a.contains('#') && !o.is_empty())
                .map(|(a, _)| a);
            let Some(bron) = bron else {
                return Err(format!(
                    "the UI spec: {waar} fills '{veld}' from '{from}', not from \
                     '<regelwerk>#<article>#<output>'"
                ));
            };
            if !uitgevoerd.contains(bron) {
                return Err(format!(
                    "the UI spec: {waar} fills '{veld}' from '{from}', but no screen before it \
                     executes {bron}; an invulhulp reads what an earlier screen gave"
                ));
            }
            koppelingen.insert(veld, from);
        }
        // A source names an article, so two screens on one article would
        // leave it unclear whose answer a later screen reads.
        let gevraagd = gevraagd(&waar, &soort, screen.ask, &koppelingen, &vast)?;
        if let Schermsoort::Artikel(a) = &soort
            && !uitgevoerd.insert(a.clone())
        {
            return Err(format!(
                "the UI spec: {waar} executes {a}, which an earlier screen already executes"
            ));
        }
        uit.push(Invulscherm {
            id,
            titel: screen.title,
            help: screen.help,
            soort,
            koppelingen,
            vast,
            gevraagd,
        });
    }
    Ok(uit)
}

/// The inputs the screen `waar` asks (`ask`): only of an article to execute,
/// and none that `fill` already gives.
fn gevraagd(
    waar: &str,
    soort: &Schermsoort,
    ask: Vec<String>,
    koppelingen: &BTreeMap<String, String>,
    vast: &BTreeMap<String, serde_json::Value>,
) -> Result<BTreeSet<String>, String> {
    if !ask.is_empty() && matches!(soort, Schermsoort::Indiening(_)) {
        return Err(format!(
            "the UI spec: {waar} is a form and asks what the submission asks; `ask` is for a \
             screen with `article`"
        ));
    }
    let mut uit = BTreeSet::new();
    for veld in ask {
        if koppelingen.contains_key(&veld) || vast.contains_key(&veld) {
            return Err(format!(
                "the UI spec: {waar} both asks '{veld}' and fills it"
            ));
        }
        uit.insert(veld);
    }
    Ok(uit)
}

/// `a`, the `key` of a screen at `waar`, if it is `<regelwerk>#<article>`.
fn artikel(waar: &str, key: &str, a: String) -> Result<String, String> {
    let goed = a
        .split_once('#')
        .is_some_and(|(r, n)| !r.is_empty() && !n.is_empty() && !n.contains('#'));
    if goed {
        Ok(a)
    } else {
        Err(format!(
            "the UI spec: {waar} has `{key}: {a}`; name an article as <regelwerk>#<article>"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::super::lees as lees_spec;
    use super::*;

    /// The UI spec with one element that holds `assist`, written below it.
    fn spec(assist: &str) -> String {
        format!(
            "elements:\n  - id: HULP\n    element: Kom ik in aanmerking?\n    assist:\n{assist}"
        )
    }

    fn invulhulpen(assist: &str) -> Result<Vec<Invulhulp>, String> {
        lees_spec(&spec(assist)).map(|s| s.invulhulpen)
    }

    const TWEE_SCHERMEN: &str = "      intro: We bewaren niets.
      screens:
        - id: criteria
          title: Uw beperking
          article: regeling_x#1
        - id: aanvraag
          submission: besluit_y#49
          fill:
            kaart_als_bestuurder: {from: regeling_x#1#komt_in_aanmerking_als_bestuurder}
";

    #[test]
    fn reads_screens_in_order_with_their_bindings() {
        let hulpen = invulhulpen(TWEE_SCHERMEN);
        let Ok([hulp]) = hulpen.as_deref() else {
            panic!("one invulhulp expected: {hulpen:?}");
        };
        assert_eq!(hulp.id, "HULP");
        assert_eq!(hulp.titel.as_deref(), Some("Kom ik in aanmerking?"));
        assert_eq!(hulp.aanhef.as_deref(), Some("We bewaren niets."));
        let ids: Vec<&str> = hulp.schermen.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["criteria", "aanvraag"]);
        assert_eq!(
            hulp.schermen[0].soort,
            Schermsoort::Artikel("regeling_x#1".into())
        );
        assert_eq!(
            hulp.schermen[1].soort,
            Schermsoort::Indiening("besluit_y#49".into())
        );
        assert_eq!(hulp.schermen[1].artikel(), "besluit_y#49");
        assert_eq!(
            hulp.schermen[1]
                .koppelingen
                .get("kaart_als_bestuurder")
                .map(String::as_str),
            Some("regeling_x#1#komt_in_aanmerking_als_bestuurder")
        );
    }

    #[test]
    fn serializes_the_kind_of_a_screen_as_its_key() {
        let hulpen = invulhulpen(TWEE_SCHERMEN).unwrap_or_default();
        let json = serde_json::to_value(&hulpen).unwrap_or_default();
        assert_eq!(json[0]["schermen"][0]["artikel"], "regeling_x#1");
        assert_eq!(json[0]["schermen"][1]["indiening"], "besluit_y#49");
        assert!(json[0]["schermen"][0].get("koppelingen").is_none());
    }

    #[test]
    fn a_spec_without_assist_has_no_invulhulp() {
        let spec = lees_spec("elements:\n  - id: UI1\n    fields: []\n");
        assert_eq!(spec.map(|s| s.invulhulpen.len()), Ok(0));
    }

    /// Whether reading `assist` is refused with a message that holds `deel`.
    fn geweigerd(assist: &str, deel: &str) {
        match invulhulpen(assist) {
            Err(e) => assert!(e.contains(deel), "'{e}' does not say '{deel}'"),
            Ok(h) => panic!("accepted: {h:?}"),
        }
    }

    #[test]
    fn refuses_a_binding_to_a_later_screen() {
        geweigerd(
            "      screens:
        - id: eerst
          article: regeling_x#2
          fill:
            a: {from: regeling_x#1#b}
        - id: dan
          article: regeling_x#1
",
            "no screen before it executes regeling_x#1",
        );
    }

    #[test]
    fn refuses_a_binding_to_a_submission_screen() {
        geweigerd(
            "      screens:
        - id: eerst
          submission: besluit_y#49
        - id: dan
          article: regeling_x#1
          fill:
            a: {from: besluit_y#49#b}
",
            "no screen before it executes besluit_y#49",
        );
    }

    #[test]
    fn refuses_two_screens_on_one_article() {
        geweigerd(
            "      screens:
        - id: eerst
          article: regeling_x#1
        - id: weer
          article: regeling_x#1
",
            "an earlier screen already executes",
        );
    }

    #[test]
    fn refuses_a_source_without_an_output() {
        geweigerd(
            "      screens:
        - id: eerst
          article: regeling_x#1
        - id: dan
          article: regeling_x#2
          fill:
            a: {from: regeling_x#1}
",
            "not from '<regelwerk>#<article>#<output>'",
        );
    }

    #[test]
    fn refuses_a_screen_with_both_kinds_or_neither() {
        geweigerd(
            "      screens:
        - id: eerst
          article: regeling_x#1
          submission: besluit_y#49
",
            "names one of `article`",
        );
        geweigerd(
            "      screens:\n        - id: eerst\n",
            "names one of `article`",
        );
    }

    #[test]
    fn refuses_an_article_that_is_no_article() {
        geweigerd(
            "      screens:\n        - id: eerst\n          article: regeling_x\n",
            "name an article as <regelwerk>#<article>",
        );
    }

    #[test]
    fn refuses_two_screens_under_one_id_and_a_screen_without_one() {
        geweigerd(
            "      screens:
        - id: eerst
          article: regeling_x#1
        - id: eerst
          article: regeling_x#2
",
            "two screens 'eerst'",
        );
        geweigerd(
            "      screens:\n        - article: regeling_x#1\n",
            "has no `id`",
        );
    }

    #[test]
    fn refuses_an_unknown_key_and_an_empty_list() {
        geweigerd(
            "      screens:\n        - id: eerst\n          artikel: regeling_x#1\n",
            "unknown field `artikel`",
        );
        geweigerd(
            "      screens:
        - id: eerst
          article: regeling_x#1
        - id: dan
          article: regeling_x#2
          fill:
            a: {from: regeling_x#1#b, by: system}
",
            "unknown field `by`",
        );
        geweigerd("      intro: Alleen een aanhef.\n", "has no `screens`");
    }

    #[test]
    fn reads_asked_inputs_and_fixed_values() {
        let hulpen = invulhulpen(
            "      screens:
        - id: eerst
          article: regeling_x#1
          fill:
            bsn: {value: invulhulp}
          ask: [inkomen]
",
        );
        let Ok([hulp]) = hulpen.as_deref() else {
            panic!("one invulhulp expected: {hulpen:?}");
        };
        let scherm = &hulp.schermen[0];
        assert_eq!(scherm.gevraagd, BTreeSet::from(["inkomen".to_string()]));
        assert_eq!(
            scherm.vast.get("bsn"),
            Some(&serde_json::json!("invulhulp"))
        );
        assert!(scherm.koppelingen.is_empty());
    }

    #[test]
    fn refuses_a_fill_with_both_or_neither_and_asking_what_is_filled() {
        geweigerd(
            "      screens:
        - id: eerst
          article: regeling_x#1
          fill:
            a: {value: 1, from: regeling_x#1#b}
",
            "one of `from`",
        );
        geweigerd(
            "      screens:
        - id: eerst
          article: regeling_x#1
          fill:
            a: {}
",
            "one of `from`",
        );
        geweigerd(
            "      screens:
        - id: eerst
          article: regeling_x#1
          fill:
            a: {value: 1}
          ask: [a]
",
            "both asks 'a' and fills it",
        );
        geweigerd(
            "      screens:
        - id: eerst
          submission: besluit_y#49
          ask: [a]
",
            "`ask` is for a screen with `article`",
        );
    }
}
