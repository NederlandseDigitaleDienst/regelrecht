//! The message layer of a source (`berichtlaag`, the file its manifest
//! names under that key): per pattern of a message, which places it has and
//! what requires each, as a reference into the law; per channel, the
//! articles that govern it; and per legal character, the kind of message a
//! decision gets when the message spec has none.
//!
//! The layer holds no knowledge of an article of its own. A place the law
//! requires names the article and the output of the hook that says so
//! (`vereist_door: {artikel, uitvoer}`), such as the motivation that Awb
//! 3:47, first paragraph, has stated at the announcement; the hook in the
//! regelwerk is where the article is read. A place that is structure of a
//! message and no requirement of the law, such as the decision itself, says
//! so in words (`volgt_uit`). A requirement that holds only under a
//! condition names it (`als`, one of [`VOORWAARDEN`]): Awb 3:45 asks for the
//! remedies only when one is open, 10:10 for whom the decision is taken on
//! behalf of only under a mandate.
//!
//! What the references point at is checked against the corpus on the day of
//! a case ([`Berichtlaag::verwijzingen`]), so a layer that names an article
//! the law in force does not have is refused rather than shown.

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use regelrecht_engine::LawExecutionService;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The conditions a requirement may hold under, as a screen can tell them:
/// a remedy is open against the decision (`rechtsmiddel_open`, from
/// `Stand.rechtsmiddelen`), the authority decides under a mandate
/// (`in_mandaat`, from the text layer's `afzender`), or the law asks it
/// only where possible (`zo_mogelijk`, Awb 3:47 second paragraph): then a
/// message without that part is no breach, and a kind of message need not
/// have it.
pub const VOORWAARDEN: [&str; 3] = ["rechtsmiddel_open", "in_mandaat", "zo_mogelijk"];

/// The message layer as written.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Berichtlaag {
    /// Per pattern, per place of a message, what requires a part there.
    pub patronen: BTreeMap<String, BTreeMap<String, Eis>>,
    /// Per channel a message goes out by, the articles that govern it.
    #[serde(default)]
    pub kanalen: BTreeMap<String, Kanaal>,
    /// Per legal character, the kind of message a decision of it gets when
    /// the message spec has none.
    #[serde(default)]
    pub standaard: BTreeMap<String, Standaard>,
}

/// What requires a part in one place of a pattern: a hook output of the
/// law, or the structure of a message.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Eis {
    /// The article and the output of its hook that require the part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vereist_door: Option<Vindplaats>,
    /// The condition the requirement holds under ([`VOORWAARDEN`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub als: Option<String>,
    /// Why the part is there when no article requires it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volgt_uit: Option<String>,
}

impl Eis {
    /// Whether a kind of message of the pattern must have a part in this
    /// place: every place, except one the law asks only where possible.
    pub fn verplicht(&self) -> bool {
        self.als.as_deref() != Some("zo_mogelijk")
    }
}

/// A reference into the law: an article, `<law>#<article>`, and the output
/// of the hook that says what it requires.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Vindplaats {
    pub artikel: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uitvoer: Option<String>,
}

/// The articles that govern a channel.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Kanaal {
    pub grond: Vec<String>,
}

/// The kind of message of a legal character: a pattern, and its parts.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Standaard {
    pub patroon: String,
    pub delen: Vec<serde_yaml_ng::Value>,
}

impl Berichtlaag {
    /// The layer in `tekst`.
    ///
    /// # Errors
    ///
    /// When it is no YAML of its form, a place requires nothing or both a
    /// reference and a reason, a condition is none of [`VOORWAARDEN`], a
    /// reference is no `<law>#<article>`, or a default kind follows a
    /// pattern the layer has not.
    pub fn lees(tekst: &str) -> Result<Self, String> {
        let laag: Self =
            serde_yaml_ng::from_str(tekst).map_err(|e| format!("the message layer: {e}"))?;
        for (patroon, plekken) in &laag.patronen {
            for (plek, eis) in plekken {
                let waar = format!("the message layer: pattern '{patroon}', place '{plek}'");
                if eis.vereist_door.is_some() == eis.volgt_uit.is_some() {
                    return Err(format!(
                        "{waar} says what requires it (`vereist_door`) or why it is there (`volgt_uit`), one of the two"
                    ));
                }
                if let Some(als) = &eis.als
                    && !VOORWAARDEN.contains(&als.as_str())
                {
                    return Err(format!(
                        "{waar} holds under '{als}', which is none of {}",
                        VOORWAARDEN.join(", ")
                    ));
                }
            }
        }
        for v in laag.verwijzingen() {
            if !is_artikel(&v.artikel) {
                return Err(format!(
                    "the message layer: '{}' is no <regelwerk>#<article>",
                    v.artikel
                ));
            }
        }
        for (karakter, s) in &laag.standaard {
            if !laag.patronen.contains_key(&s.patroon) {
                return Err(format!(
                    "the message layer: the default for {karakter} follows the pattern '{}', which it has not",
                    s.patroon
                ));
            }
        }
        Ok(laag)
    }

    /// Every reference into the law the layer makes, each once: what the
    /// places of its patterns require, and the articles of its channels.
    pub fn verwijzingen(&self) -> BTreeSet<Vindplaats> {
        let eisen = self
            .patronen
            .values()
            .flat_map(BTreeMap::values)
            .filter_map(|e| e.vereist_door.clone());
        let kanalen = self.kanalen.values().flat_map(|k| {
            k.grond.iter().map(|a| Vindplaats {
                artikel: a.clone(),
                uitvoer: None,
            })
        });
        eisen.chain(kanalen).collect()
    }

    /// The references of the layer ([`Berichtlaag::verwijzingen`]) that the
    /// law in `service` does not hold on `on`, each with why: a rulework
    /// without a version in force, an article that version has not, or an
    /// output no hook of that article gives. Empty when every reference
    /// holds.
    pub fn ontbrekend(&self, service: &LawExecutionService, on: NaiveDate) -> Vec<String> {
        self.verwijzingen()
            .into_iter()
            .filter_map(|v| {
                let (law_id, number) = v.artikel.split_once('#')?;
                let Some(law) = service.resolver().get_law_for_date(law_id, Some(on)) else {
                    return Some(format!(
                        "{}: '{law_id}' has no version in force on {on}",
                        v.artikel
                    ));
                };
                let Some(article) = law.find_article_by_number(number) else {
                    return Some(format!(
                        "{}: the version of {} has no article {number}",
                        v.artikel,
                        law.valid_from.as_deref().unwrap_or("?")
                    ));
                };
                let uitvoer = v.uitvoer.as_deref()?;
                let gegeven = article.get_hooks().is_some_and(|h| !h.is_empty())
                    && article.get_outputs().iter().any(|o| o.name == uitvoer);
                (!gegeven)
                    .then(|| format!("{}: no hook of the article gives '{uitvoer}'", v.artikel))
            })
            .collect()
    }

    /// The places of the pattern `patroon`, or `None` when the layer has no
    /// such pattern.
    pub fn plekken(&self, patroon: &str) -> Option<&BTreeMap<String, Eis>> {
        self.patronen.get(patroon)
    }

    /// The part `deel` of a kind of message of the pattern `patroon`, with
    /// what requires it written in: the reference (`vereist_door` as the
    /// article, `vereist_uitvoer`, `vereist_als`) or the reason
    /// (`volgt_uit`) of its place. A part in a place the pattern does not
    /// name is passed on as it is.
    pub fn met_eis(&self, patroon: &str, mut deel: Map<String, Value>) -> Map<String, Value> {
        let eis = deel
            .get("plek")
            .and_then(Value::as_str)
            .and_then(|plek| self.patronen.get(patroon)?.get(plek));
        let Some(eis) = eis else {
            return deel;
        };
        if let Some(v) = &eis.vereist_door {
            deel.insert("vereist_door".into(), Value::String(v.artikel.clone()));
            if let Some(u) = &v.uitvoer {
                deel.insert("vereist_uitvoer".into(), Value::String(u.clone()));
            }
        }
        if let Some(als) = &eis.als {
            deel.insert("vereist_als".into(), Value::String(als.clone()));
        }
        if let Some(reden) = &eis.volgt_uit {
            deel.insert("volgt_uit".into(), Value::String(reden.clone()));
        }
        deel
    }

    /// The kind of message `soort` (as JSON) with what requires each of its
    /// parts written in ([`Berichtlaag::met_eis`]).
    pub fn soort_met_eisen(&self, mut soort: Value) -> Value {
        let patroon = soort
            .get("patroon")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        if let Some(delen) = soort.get_mut("delen").and_then(Value::as_array_mut) {
            for d in delen.iter_mut() {
                if let Value::Object(m) = std::mem::take(d) {
                    *d = Value::Object(self.met_eis(&patroon, m));
                }
            }
        }
        soort
    }

    /// Per legal character, the kind of message a decision of it gets when
    /// the message spec has none, as a screen reads a kind of message.
    ///
    /// # Errors
    ///
    /// When a part of a default is no YAML a screen can read.
    pub fn standaardsoorten(&self) -> Result<BTreeMap<String, Value>, String> {
        self.standaard
            .iter()
            .map(|(karakter, s)| {
                let delen = s
                    .delen
                    .iter()
                    .map(|d| serde_json::to_value(d).map_err(|e| format!("the message layer: {e}")))
                    .collect::<Result<Vec<_>, _>>()?;
                let soort = serde_json::json!({
                    "id": format!("standaard_{}", karakter.to_lowercase()),
                    "naam": "besluit",
                    "patroon": s.patroon,
                    "vastlegging": {"rol": "besluit", "artikel": "", "rechtskarakter": karakter},
                    "delen": delen,
                });
                Ok((karakter.clone(), self.soort_met_eisen(soort)))
            })
            .collect()
    }

    /// Per channel, the articles that govern it, as a screen reads them.
    pub fn kanaalgronden(&self) -> BTreeMap<String, Vec<String>> {
        self.kanalen
            .iter()
            .map(|(k, v)| (k.clone(), v.grond.clone()))
            .collect()
    }
}

/// Whether `s` is `<regelwerk>#<article>`, both parts filled.
fn is_artikel(s: &str) -> bool {
    s.split_once('#')
        .is_some_and(|(w, a)| !w.is_empty() && !a.is_empty() && !a.contains('#'))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const LAAG: &str = "
patronen:
  beschikking:
    dictum: {volgt_uit: de beslissing zelf}
    motivering: {vereist_door: {artikel: 'awb#3:47', uitvoer: motivering_vermelden}}
    rechtsmiddelen: {vereist_door: {artikel: 'awb#3:45', uitvoer: bezwaar_of_beroep_vermelden_indien_open}, als: rechtsmiddel_open}
kanalen:
  papier: {grond: ['awb#3:41']}
standaard:
  BESCHIKKING:
    patroon: beschikking
    delen:
      - {id: motivering, plek: motivering, bron: {wet: keten}}
";

    #[test]
    fn a_part_gets_what_requires_its_place_written_in() {
        let laag = Berichtlaag::lees(LAAG).unwrap();
        let soorten = laag.standaardsoorten().unwrap();
        let deel = &soorten["BESCHIKKING"]["delen"][0];
        assert_eq!(deel["vereist_door"], "awb#3:47");
        assert_eq!(deel["vereist_uitvoer"], "motivering_vermelden");
        let rm = laag.met_eis(
            "beschikking",
            serde_json::from_str(r#"{"plek": "rechtsmiddelen"}"#).unwrap(),
        );
        assert_eq!(rm["vereist_als"], "rechtsmiddel_open");
        let dictum = laag.met_eis(
            "beschikking",
            serde_json::from_str(r#"{"plek": "dictum"}"#).unwrap(),
        );
        assert_eq!(dictum["volgt_uit"], "de beslissing zelf");
        assert!(!dictum.contains_key("vereist_door"));
    }

    /// The message layer of the RegelHet against the Awb of the poc corpus:
    /// every reference holds on a day in 2026, and on a day in 2025 the
    /// articles on electronic traffic and the new hooks are not there (the
    /// version of 2021 holds neither).
    #[test]
    fn a_reference_the_law_does_not_hold_on_the_day_is_reported() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let awb = root.join("corpus/regulation/nl/wet/algemene_wet_bestuursrecht");
        let mut service = LawExecutionService::new();
        for versie in ["2021-07-01.yaml", "2026-01-01.yaml"] {
            let yaml = std::fs::read_to_string(awb.join(versie)).unwrap();
            service.load_law(&yaml).unwrap();
        }
        let laag = Berichtlaag::lees(
            &std::fs::read_to_string(root.join("../regelhet/awb_berichtlaag.yaml")).unwrap(),
        )
        .unwrap();
        let dag = |d: &str| NaiveDate::parse_from_str(d, "%Y-%m-%d").unwrap();
        assert_eq!(
            laag.ontbrekend(&service, dag("2026-10-13")),
            Vec::<String>::new()
        );
        let in_2025 = laag.ontbrekend(&service, dag("2025-06-01"));
        assert!(in_2025.iter().any(|m| m.contains("#2:8")), "{in_2025:?}");
        assert!(in_2025.iter().any(|m| m.contains("#3:47")), "{in_2025:?}");
        // An output no hook of the article gives is refused too.
        let verkeerd = Berichtlaag::lees(
            &std::fs::read_to_string(root.join("../regelhet/awb_berichtlaag.yaml"))
                .unwrap()
                .replace(
                    "uitvoer: motivering_vermelden",
                    "uitvoer: motivering_vermeld",
                ),
        )
        .unwrap();
        let ontbreekt = verkeerd.ontbrekend(&service, dag("2026-10-13"));
        assert!(
            ontbreekt
                .iter()
                .any(|m| m.contains("no hook of the article gives 'motivering_vermeld'")),
            "{ontbreekt:?}"
        );
    }

    #[test]
    fn a_place_the_law_asks_only_where_possible_is_no_place_a_kind_must_have() {
        let laag = Berichtlaag::lees(
            "patronen:\n  p:\n    grondslag: {vereist_door: {artikel: 'awb#3:47'}, als: zo_mogelijk}\n    dictum: {volgt_uit: x}\n",
        )
        .unwrap();
        let plekken = laag.plekken("p").unwrap();
        assert!(!plekken["grondslag"].verplicht());
        assert!(plekken["dictum"].verplicht());
    }

    #[test]
    fn every_reference_is_listed_once() {
        let laag = Berichtlaag::lees(LAAG).unwrap();
        let artikelen: Vec<_> = laag.verwijzingen().into_iter().map(|v| v.artikel).collect();
        assert_eq!(artikelen, ["awb#3:41", "awb#3:45", "awb#3:47"]);
    }

    #[test]
    fn a_place_says_what_requires_it_or_why_it_is_there_and_not_both() {
        let beide = LAAG.replace(
            "dictum: {volgt_uit: de beslissing zelf}",
            "dictum: {volgt_uit: x, vereist_door: {artikel: 'awb#1:3'}}",
        );
        assert!(
            Berichtlaag::lees(&beide)
                .unwrap_err()
                .contains("one of the two")
        );
        let geen = LAAG.replace("dictum: {volgt_uit: de beslissing zelf}", "dictum: {}");
        assert!(Berichtlaag::lees(&geen).is_err());
        let voorwaarde = LAAG.replace("als: rechtsmiddel_open", "als: altijd");
        assert!(
            Berichtlaag::lees(&voorwaarde)
                .unwrap_err()
                .contains("altijd")
        );
    }
}
