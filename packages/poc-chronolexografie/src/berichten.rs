//! The templates of a source (`berichten.yaml` at the root of the source,
//! the file its manifest names under `berichten`), with the house style of
//! the authority (`berichtteksten.yaml`, under `berichtteksten`): how a
//! message to the citizen looks.
//!
//! What a message says follows from executing the law. A message that makes
//! a decision known holds the outputs of the decision (`produces.outputs`)
//! and every output of every hook that fires on stage `BEKENDMAKING` of that
//! decision, from the law or from the policy: those are the communications
//! the law requires with it. A template only gives each of those outputs a
//! place: the element of the design system that shows it (`nldd`), the fixed
//! words around it (`kop`, `tekst`), and per value of the output a phrase
//! when the value reads better in words. It computes nothing and holds no
//! legal knowledge.
//!
//! The statement of reasons is no output. Awb 3:47, first paragraph, and for
//! the decision on an objection 7:12, first paragraph, require that it is
//! stated at the announcement: a duty, not a value. Its content is the chain
//! of the decision, which a part shows with `uit: keten` and no output.
//!
//! A template is bound to one record: the decision of an article
//! (`besluit`), the submission an article establishes (`indiening`), or a
//! fact an article requires (`feit`). A message about a submission goes only
//! where an output of the policy says so (`volgt_uit`), since no article of
//! the law requires one: Awb 2:17 asks no acknowledgement in a portal.
//!
//! This module reads both files and refuses what cannot be a template. With
//! the law of a case, [`controleer`] checks per decision that must be made
//! known whether its template gives every required output a place, and
//! whether each place names an output the law has. A missing template is an
//! error, never a fallback to another kind of message.

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use regelrecht_engine::LawExecutionService;
use regelrecht_engine::resolver::hook_filter_admits;
use regelrecht_law_model::{Article, ArticleBasedLaw};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The elements of the design system a part may be shown with, as the
/// screen knows them (`gedeeld/Bericht.vue`): running text, a box (for the
/// decision and the remedy), a table (for an output whose value is a list
/// of rows), a list (of outputs and their values), and plain text.
pub const NLDD: [&str; 5] = [
    "nldd-rich-text",
    "nldd-box",
    "nldd-table",
    "nldd-list",
    "nldd-text",
];

/// What a part may show besides the value of its output: the chain of the
/// decision, from the trace of the engine (`keten`), as the content of the
/// statement of reasons (Awb 3:47, first paragraph, and 7:12, first
/// paragraph). A part with `uit` needs no output.
pub const UIT: [&str; 1] = ["keten"];

/// The stage of the procedure at which a decision is made known: every
/// output of a hook that fires there is a communication of the message.
pub const BEKENDMAKING: &str = "BEKENDMAKING";

/// The templates with the house style, as the forms carry them (`berichten`
/// in `GET /api/formulier`). Both are passed on as written, so a screen
/// reads the keys this module checked.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Berichtenspec {
    /// How a message goes out: the fact of sending and of forwarding, as
    /// written (`verzending`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verzending: Option<Value>,
    pub templates: Vec<Value>,
    /// The house style: `afzender`, `briefhoofd`, `kanalen` and
    /// `herroeping`, as written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tekstlaag: Option<Value>,
    /// Why the templates were refused for a case ([`controleer`]): then no
    /// record of it shows as a message, and a screen says why instead of
    /// offering to send one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub weigering: Vec<String>,
    /// The templates as read, for [`controleer`].
    #[serde(skip)]
    gelezen: Vec<Template>,
    /// Whether the source has a file of templates: then [`controleer`]
    /// holds it against the law, also when it holds none.
    #[serde(skip)]
    pub uit_bestand: bool,
}

impl Berichtenspec {
    /// Whether the source has no template.
    pub fn is_empty(&self) -> bool {
        self.templates.is_empty()
    }

    /// Per condition under which the law revokes a record (the `when` of
    /// an effect), the word the house style names such a revocation by
    /// (`herroeping`): "Vernietigd" for `rechtsgevolgen_vernietigd`. Empty
    /// without house style or that section.
    pub fn herroepingswoorden(&self) -> BTreeMap<String, String> {
        self.tekstlaag
            .as_ref()
            .and_then(|t| t.get("herroeping"))
            .and_then(Value::as_object)
            .map(|m| {
                m.iter()
                    .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The same templates refused for `waarom`: the house style stays, for
    /// what else reads it (the word for a revocation).
    pub fn geweigerd(&self, waarom: Vec<String>) -> Self {
        Self {
            verzending: self.verzending.clone(),
            tekstlaag: self.tekstlaag.clone(),
            weigering: waarom,
            uit_bestand: self.uit_bestand,
            ..Self::default()
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Spec {
    verzending: Option<Verzending>,
    #[serde(default)]
    templates: Vec<Template>,
}

/// How a message goes out: sending it is a fact the sender records in its
/// own chronicle, with the message frozen as it went (`inhoud`, `hash`); a
/// later build of the message does not change it. Forwarding it to another
/// cell is a fact whose receipt the core records in the chronicle of that
/// cell (a fact of the same article with the same parameters).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Verzending {
    /// `<regulation>#<article>#<fact>`: the fact of sending.
    feit: String,
    /// `<regulation>#<article>#<fact>`: the fact of forwarding.
    doorsturen: Option<String>,
    /// Further parameters of the fact and where their value comes from,
    /// such as whom the message is about.
    #[serde(default)]
    #[allow(dead_code)]
    velden: BTreeMap<String, serde_yaml_ng::Value>,
    /// Whether the screen that takes a decision sends its message right
    /// after it (`na_besluit: true`): only a message that is complete and
    /// goes through the portal, on the name of the decider. Without it
    /// sending is an act of its own, as before. The screen reads it; the
    /// server builds no message and sends none.
    #[serde(default)]
    #[allow(dead_code)]
    na_besluit: bool,
}

/// One template, bound to one record.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Template {
    id: String,
    /// What the message is called; the screen reads it.
    #[allow(dead_code)]
    naam: Option<String>,
    /// `<regulation>#<article>`: the decision this template makes known.
    besluit: Option<String>,
    /// `<regulation>#<article>`: the submission it is about.
    indiening: Option<String>,
    /// `<regulation>#<article>#<fact>`: the fact it is about.
    feit: Option<String>,
    /// With `indiening`: the output of a hook on the submission that says
    /// the message goes, such as an output of the policy.
    volgt_uit: Option<String>,
    /// The subject of the message.
    #[allow(dead_code)]
    titel: String,
    /// The subject by the value of an output, where it differs per value.
    onderwerp: Option<Keuze>,
    /// The fields of the record or its submission that address it.
    #[serde(default)]
    geadresseerde: Vec<String>,
    /// The role of the sender who signs (`afzender.rollen` of the house style).
    ondertekenaar: Option<String>,
    /// The output that names the way the message goes, such as
    /// `wijze_van_toezending`, which the policy gives: Awb 3:41, first
    /// paragraph, says only "door toezending of uitreiking".
    kanaal: Option<String>,
    #[allow(dead_code)]
    aanhef: Option<String>,
    #[allow(dead_code)]
    slot: Option<String>,
    delen: Vec<Deel>,
}

/// A phrase chosen by the value of an output.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Keuze {
    toont: String,
    tekst: BTreeMap<String, String>,
}

/// One part of a template: the output or outputs it shows, its element, its
/// heading and its words. A part that shows the chain (`uit`) may show no
/// output.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Deel {
    toont: Option<Toont>,
    nldd: String,
    #[allow(dead_code)]
    kop: Option<String>,
    tekst: Option<Tekst>,
    uit: Option<String>,
}

/// The output a part is about, or several shown as a list.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
enum Toont {
    Een(String),
    Meer(Vec<String>),
}

impl Toont {
    fn namen(&self) -> &[String] {
        match self {
            Self::Een(n) => std::slice::from_ref(n),
            Self::Meer(n) => n,
        }
    }
}

impl Deel {
    /// The outputs the part shows; none for a part that shows only the chain.
    fn namen(&self) -> &[String] {
        self.toont.as_ref().map_or(&[], Toont::namen)
    }
}

/// The words of a part: one text, or one per value of its output.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
enum Tekst {
    Vast(String),
    PerWaarde(BTreeMap<String, String>),
}

impl Tekst {
    fn teksten(&self) -> Vec<&str> {
        match self {
            Self::Vast(t) => vec![t.as_str()],
            Self::PerWaarde(m) => m.values().map(String::as_str).collect(),
        }
    }
}

impl Template {
    /// Every output name the template places: what its parts show, the
    /// keys in their words, the subject's output and the channel.
    fn geplaatst(&self) -> BTreeSet<String> {
        let mut uit: BTreeSet<String> = self
            .delen
            .iter()
            .flat_map(|d| {
                let teksten = d.tekst.iter().flat_map(Tekst::teksten);
                d.namen()
                    .iter()
                    .cloned()
                    .chain(teksten.flat_map(sleutels_in))
            })
            .collect();
        if let Some(o) = &self.onderwerp {
            uit.insert(o.toont.clone());
            uit.extend(o.tekst.values().flat_map(|t| sleutels_in(t)));
        }
        uit.extend(self.kanaal.iter().cloned());
        uit
    }

    /// The record the template is bound to, in words, without the template:
    /// two templates with the same binding are two templates on one record.
    fn binding(&self) -> String {
        let (rol, waar) = match (&self.besluit, &self.indiening, &self.feit) {
            (Some(a), _, _) => ("the decision of", a),
            (_, Some(a), _) => ("the submission of", a),
            (_, _, Some(f)) => ("the fact", f),
            _ => ("nothing", &self.id),
        };
        format!("{rol} {waar}")
    }

    /// The template and the record it is bound to, in words, for a message.
    fn record(&self) -> String {
        format!("template '{}' ({})", self.id, self.binding())
    }
}

/// The templates in `spec` with the house style in `teksten`. Without a
/// spec, none.
///
/// # Errors
///
/// When either is no YAML of its form, or a template is not one: bound to
/// no record or to more than one, two templates on one record, a part with
/// an unknown element or source, a key in braces that is no name, or a
/// message about a submission without the output that says it goes.
pub fn lees(spec: Option<&str>, teksten: Option<&str>) -> Result<Berichtenspec, String> {
    let ruw: serde_yaml_ng::Value = match spec {
        Some(spec) => serde_yaml_ng::from_str(spec).map_err(|e| format!("the templates: {e}"))?,
        None => serde_yaml_ng::Value::Mapping(serde_yaml_ng::Mapping::new()),
    };
    let gelezen: Spec =
        serde_yaml_ng::from_value(ruw.clone()).map_err(|e| format!("the templates: {e}"))?;
    let tekstlaag: Option<serde_yaml_ng::Value> = teksten
        .map(|t| serde_yaml_ng::from_str(t).map_err(|e| format!("the house style: {e}")))
        .transpose()?;
    if let Some(v) = &gelezen.verzending {
        for f in std::iter::once(&v.feit).chain(&v.doorsturen) {
            if !is_feit(f) {
                return Err(format!(
                    "the templates: the fact of sending '{f}' is no <regulation>#<article>#<fact>"
                ));
            }
        }
    }
    let rollen_ruw = tekstlaag
        .as_ref()
        .and_then(|t| t.get("afzender")?.get("rollen"));
    let rollen: BTreeSet<&str> = match rollen_ruw {
        None => BTreeSet::new(),
        Some(r) => r
            .as_mapping()
            .ok_or("the house style: `afzender.rollen` is no mapping of role to name")?
            .keys()
            .filter_map(serde_yaml_ng::Value::as_str)
            .collect(),
    };
    let mut records = BTreeSet::new();
    for t in &gelezen.templates {
        vorm(t)?;
        if let Some(rol) = t.ondertekenaar.as_deref().filter(|r| !rollen.contains(r)) {
            return Err(format!(
                "the templates: {} is signed by '{rol}', which is no role of the sender in the house style (`afzender.rollen`)",
                t.record()
            ));
        }
        if !records.insert(t.binding()) {
            return Err(format!(
                "the templates: two templates on {}; the second is '{}'",
                t.binding(),
                t.id
            ));
        }
    }
    let templates = ruw
        .get("templates")
        .and_then(serde_yaml_ng::Value::as_sequence)
        .map(|v| v.iter().map(naar_json).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();
    Ok(Berichtenspec {
        verzending: ruw.get("verzending").map(naar_json).transpose()?,
        templates,
        tekstlaag: tekstlaag.as_ref().map(naar_json).transpose()?,
        weigering: Vec::new(),
        gelezen: gelezen.templates,
        uit_bestand: spec.is_some(),
    })
}

/// Whether the template `t` has the form of one, without the law.
fn vorm(t: &Template) -> Result<(), String> {
    let waar = format!("the templates: {}", t.record());
    let gebonden = [t.besluit.is_some(), t.indiening.is_some(), t.feit.is_some()];
    if gebonden.iter().filter(|b| **b).count() != 1 {
        return Err(format!(
            "{waar} is bound to {} records; a template names one `besluit`, `indiening` or `feit`",
            gebonden.iter().filter(|b| **b).count()
        ));
    }
    for a in t.besluit.iter().chain(&t.indiening) {
        if a.split_once('#')
            .is_none_or(|(w, n)| w.is_empty() || n.is_empty())
        {
            return Err(format!("{waar}: '{a}' is no <regulation>#<article>"));
        }
    }
    if t.feit.as_deref().is_some_and(|f| !is_feit(f)) {
        return Err(format!(
            "{waar}: the fact is no <regulation>#<article>#<fact>"
        ));
    }
    if t.indiening.is_some() != t.volgt_uit.is_some() {
        return Err(format!(
            "{waar}: a message about a submission names the output that says it goes (`volgt_uit`), and only such a message does"
        ));
    }
    for d in &t.delen {
        if !NLDD.contains(&d.nldd.as_str()) {
            return Err(format!(
                "{waar}: a part shows '{}', which is none of {}",
                d.nldd,
                NLDD.join(", ")
            ));
        }
        if let Some(u) = d.uit.as_deref().filter(|u| !UIT.contains(u)) {
            return Err(format!(
                "{waar}: a part shows `uit: {u}`, which is none of {}",
                UIT.join(", ")
            ));
        }
        if d.namen().is_empty() && d.uit.is_none() {
            return Err(format!("{waar}: a part shows no output and no chain"));
        }
        if d.namen().is_empty() && matches!(d.tekst, Some(Tekst::PerWaarde(_))) {
            return Err(format!(
                "{waar}: a part without an output has no words per value"
            ));
        }
        if matches!(d.toont, Some(Toont::Meer(_))) && (d.tekst.is_some() || d.uit.is_some()) {
            return Err(format!(
                "{waar}: a part with several outputs lists them; words or a chain belong to a part with one"
            ));
        }
    }
    Ok(())
}

fn is_feit(f: &str) -> bool {
    f.splitn(3, '#').filter(|d| !d.is_empty()).count() == 3
}

fn naar_json(v: &serde_yaml_ng::Value) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| format!("the templates: {e}"))
}

/// The keys `{naam}` in `tekst`. A key is a name of letters, digits and
/// underscores; other braces are text.
pub fn sleutels_in(tekst: &str) -> BTreeSet<String> {
    let mut uit = BTreeSet::new();
    let mut rest = tekst;
    while let Some(begin) = rest.find('{') {
        let na = &rest[begin + 1..];
        let Some(eind) = na.find('}') else { break };
        let naam = &na[..eind];
        if !naam.is_empty() && naam.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            uit.insert(naam.to_string());
        }
        rest = &na[eind + 1..];
    }
    uit
}

/// A decision the law requires to be made known: the article that takes
/// it, and what its message must show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bekendmaking {
    /// `<regulation>#<article>`.
    pub artikel: String,
    /// Per output the message must show, the article that requires it: the
    /// deciding article for its own outputs, the hook for a communication.
    pub verplicht: BTreeMap<String, String>,
    /// Every output a part may name for it: the required ones, the other
    /// outputs of the deciding article and of every hook on it.
    pub bekend: BTreeSet<String>,
}

/// The law of `service` on `on`, version by version: each regulation in its
/// version in force on that day.
fn versies(service: &LawExecutionService, on: NaiveDate) -> Vec<&ArticleBasedLaw> {
    let resolver = service.resolver();
    resolver
        .list_laws()
        .into_iter()
        .filter_map(|id| resolver.get_law_for_date(id, Some(on)))
        .collect()
}

/// The decisions that must be made known on a day ([`bekendmakingen`]), and
/// why a decision could not be placed among them.
#[derive(Debug, Default)]
pub struct Bekendmakingen {
    pub besluiten: Vec<Bekendmaking>,
    pub onbepaald: Vec<String>,
}

/// Every decision in the law of `service` on `on` whose procedure has the
/// stage [`BEKENDMAKING`], with what its message must show: the outputs of
/// the decision and every output of every hook whose `applies_to` fits its
/// legal character, decision type and article on that stage.
///
/// Beside them, why a decision could not be placed: its procedure is not
/// established on `on`.
pub fn bekendmakingen(service: &LawExecutionService, on: NaiveDate) -> Bekendmakingen {
    let wetten = versies(service, on);
    let mut onbepaald = Vec::new();
    let hooks: Vec<(&ArticleBasedLaw, &Article)> = wetten
        .iter()
        .flat_map(|w| w.articles.iter().map(move |a| (*w, a)))
        .filter(|(_, a)| a.get_hooks().is_some_and(|h| !h.is_empty()))
        .collect();
    let mut uit = Vec::new();
    for wet in &wetten {
        for artikel in &wet.articles {
            let Some(besluit) = artikel.get_decision() else {
                continue;
            };
            let Some(karakter) = besluit.legal_character() else {
                continue;
            };
            // A procedure the engine cannot establish on this day refuses
            // the decision there, so it is no silent "not made known" here.
            let stages: Vec<&str> = match service.procedure_of(&wet.id, artikel, Some(on)) {
                Ok(p) => p
                    .map(|p| p.stages.iter().map(|s| s.name.as_str()).collect())
                    .unwrap_or_default(),
                Err(e) => {
                    onbepaald.push(format!(
                        "the decision of {}#{}: {e}",
                        wet.id, artikel.number
                    ));
                    continue;
                }
            };
            if !stages.contains(&BEKENDMAKING) {
                continue;
            }
            let id = format!("{}#{}", wet.id, artikel.number);
            let mut verplicht: BTreeMap<String, String> = artikel
                .outputs_of(besluit)
                .into_iter()
                .map(|o| (o.to_string(), id.clone()))
                .collect();
            let mut bekend: BTreeSet<String> = artikel
                .get_outputs()
                .iter()
                .map(|o| o.name.clone())
                .collect();
            for (hw, ha) in &hooks {
                // Whether a hook of `ha` fires on this decision at `stage`,
                // as the engine decides it.
                let past = |stage: &str| {
                    ha.get_hooks().into_iter().flatten().any(|h| {
                        h.applies_to.legal_character.as_deref() == Some(karakter)
                            && hook_filter_admits(
                                &h.applies_to,
                                besluit.decision_type(),
                                stage,
                                &wet.id,
                                &artikel.number,
                            )
                    })
                };
                if !stages.iter().any(|s| past(s)) {
                    continue;
                }
                let namen = ha.get_outputs().iter().map(|o| o.name.clone());
                if past(BEKENDMAKING) {
                    let hook = format!("{}#{}", hw.id, ha.number);
                    for n in namen.clone() {
                        verplicht.entry(n).or_insert_with(|| hook.clone());
                    }
                }
                bekend.extend(namen);
            }
            bekend.extend(verplicht.keys().cloned());
            uit.push(Bekendmaking {
                artikel: id,
                verplicht,
                bekend,
            });
        }
    }
    Bekendmakingen {
        besluiten: uit,
        onbepaald,
    }
}

/// Every name of an output or parameter in the law of `service` on `on`:
/// what a key in the words of a part, or a field that addresses the message,
/// may name.
fn alle_namen(service: &LawExecutionService, on: NaiveDate) -> BTreeSet<String> {
    versies(service, on)
        .into_iter()
        .flat_map(|w| &w.articles)
        .flat_map(|a| {
            a.get_outputs()
                .iter()
                .map(|o| o.name.clone())
                .chain(a.get_parameters().iter().map(|p| p.name.clone()))
        })
        .collect()
}

/// What in the templates of `spec` does not hold against the law of
/// `service` on `on`, each with why; empty when everything holds.
///
/// Per decision that must be made known ([`bekendmakingen`]): a missing
/// template, and an output that must be shown without a place: the outputs
/// of the decision and of every hook on its stage BEKENDMAKING, such as the
/// legal remedy Awb 3:45 names. No output name is special. Per template: a
/// record the law does not have on that day, a part, a key in its words, a
/// subject or a channel that names something its own record does not give
/// ([`eigen_namen`]), and an addressee field that names nothing in the law.
pub fn controleer(
    spec: &Berichtenspec,
    service: &LawExecutionService,
    on: NaiveDate,
) -> Vec<String> {
    let Bekendmakingen {
        besluiten,
        onbepaald: mut fouten,
    } = bekendmakingen(service, on);
    let namen = alle_namen(service, on);
    for b in &besluiten {
        let Some(t) = spec
            .gelezen
            .iter()
            .find(|t| t.besluit.as_deref() == Some(&b.artikel))
        else {
            fouten.push(format!(
                "the decision of {} is made known (stage {BEKENDMAKING}) and has no template",
                b.artikel
            ));
            continue;
        };
        let geplaatst = t.geplaatst();
        for (output, door) in &b.verplicht {
            if !geplaatst.contains(output) {
                fouten.push(format!("{}: '{output}' ({door}) has no place", t.record()));
            }
        }
    }
    for t in &spec.gelezen {
        if let Some(a) = &t.besluit
            && !besluiten.iter().any(|b| &b.artikel == a)
        {
            fouten.push(format!(
                "{}: the law has no decision of {a} that is made known on {on}",
                t.record()
            ));
        }
        if let Some(a) = &t.indiening {
            fouten.extend(indiening(t, a, service, on));
        }
        if let Some(f) = &t.feit {
            fouten.extend(feit(t, f, service, on));
        }
        if let Some(eigen) = eigen_namen(t, &besluiten, service, on) {
            for n in t.geplaatst().into_iter().filter(|n| !eigen.contains(n)) {
                fouten.push(format!(
                    "{} places '{n}', which its record does not give on {on}",
                    t.record()
                ));
            }
        }
        for n in t.geadresseerde.iter().filter(|n| !namen.contains(*n)) {
            fouten.push(format!(
                "{} is addressed by '{n}', which is no output or parameter of the law on {on}",
                t.record()
            ));
        }
    }
    fouten
}

/// What the record of the template `t` gives on `on`, and so what its parts,
/// the keys in their words, its subject and its channel may name: for a
/// decision, its outputs and those of every hook on it
/// ([`Bekendmaking::bekend`]); for a submission, the outputs and fields of
/// the establishing article and the outputs of every hook on the
/// submission; for a fact, the parameters the fact holds. `None` when the
/// record is not there on `on`, which [`controleer`] reports apart.
fn eigen_namen(
    t: &Template,
    besluiten: &[Bekendmaking],
    service: &LawExecutionService,
    on: NaiveDate,
) -> Option<BTreeSet<String>> {
    if let Some(a) = &t.besluit {
        return besluiten
            .iter()
            .find(|b| &b.artikel == a)
            .map(|b| b.bekend.clone());
    }
    if let Some(a) = &t.indiening {
        let artikel = artikel_op(service, a, on)?;
        let kind = artikel.get_submission()?.submission_kind()?;
        let mut namen: BTreeSet<String> = artikel
            .get_outputs()
            .iter()
            .map(|o| o.name.clone())
            .chain(artikel.get_parameters().iter().map(|p| p.name.clone()))
            .collect();
        namen.extend(hook_outputs_on_submission(service, on, kind, a));
        return Some(namen);
    }
    let (artikel, naam) = t.feit.as_deref()?.rsplit_once('#')?;
    let feit = artikel_op(service, artikel, on)?.required_fact(naam)?;
    Some(feit.parameters.iter().flatten().cloned().collect())
}

/// The outputs of every hook on the submission of `kind` that article `a`
/// establishes, in the law on `on`.
fn hook_outputs_on_submission(
    service: &LawExecutionService,
    on: NaiveDate,
    kind: &str,
    a: &str,
) -> BTreeSet<String> {
    versies(service, on)
        .into_iter()
        .flat_map(|w| &w.articles)
        .filter(|h| {
            h.get_hooks().into_iter().flatten().any(|h| {
                h.applies_to.submission.as_deref() == Some(kind)
                    && h.applies_to
                        .established_by
                        .as_deref()
                        .is_none_or(|e| e == a)
            })
        })
        .flat_map(|h| h.get_outputs().iter().map(|o| o.name.clone()))
        .collect()
}

/// The article `<regulation>#<article>` in its version on `on`.
fn artikel_op<'s>(
    service: &'s LawExecutionService,
    verwijzing: &str,
    on: NaiveDate,
) -> Option<&'s Article> {
    let (wet, nummer) = verwijzing.split_once('#')?;
    service
        .resolver()
        .get_law_for_date(wet, Some(on))?
        .find_article_by_number(nummer)
}

/// What does not hold for the template `t` about the submission of `a`:
/// the article establishes none, or no hook on it gives the output that
/// says the message goes.
fn indiening(t: &Template, a: &str, service: &LawExecutionService, on: NaiveDate) -> Vec<String> {
    let Some(kind) = artikel_op(service, a, on)
        .and_then(Article::get_submission)
        .and_then(|s| s.submission_kind())
    else {
        return vec![format!(
            "{}: {a} establishes no submission on {on}",
            t.record()
        )];
    };
    let gegeven = hook_outputs_on_submission(service, on, kind, a);
    t.volgt_uit
        .iter()
        .filter(|v| !gegeven.contains(*v))
        .map(|v| {
            format!(
                "{}: no hook on the submission gives '{v}', the output that says the message goes",
                t.record()
            )
        })
        .collect()
}

/// What does not hold for the template `t` about the fact `f`: the article
/// does not require it on `on`.
fn feit(t: &Template, f: &str, service: &LawExecutionService, on: NaiveDate) -> Vec<String> {
    let Some((artikel, naam)) = f.rsplit_once('#') else {
        return Vec::new();
    };
    let vereist = artikel_op(service, artikel, on).is_some_and(|a| a.required_fact(naam).is_some());
    if vereist {
        Vec::new()
    } else {
        vec![format!(
            "{}: {artikel} requires no fact '{naam}' on {on}",
            t.record()
        )]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEMPLATE: &str = "
templates:
  - id: besluit
    besluit: 'w#1'
    titel: Besluit
    kanaal: wijze
    delen:
      - toont: toegekend
        nldd: nldd-box
        kop: Ons besluit
        tekst: {'true': 'Wij kennen {bedrag} toe.', 'false': Wij wijzen af.}
      - {toont: rechtsmiddel, nldd: nldd-box, tekst: {BEZWAAR: 'Bezwaar tot {einde}.'}}
";

    #[test]
    fn a_template_reads_and_passes_on_as_written() {
        let s = lees(Some(TEMPLATE), Some("afzender: {organisatie: Het college}")).unwrap();
        assert_eq!(s.templates.len(), 1);
        assert_eq!(s.templates[0]["delen"][0]["nldd"], "nldd-box");
        assert_eq!(
            s.tekstlaag.as_ref().unwrap()["afzender"]["organisatie"],
            "Het college"
        );
        let geplaatst = s.gelezen[0].geplaatst();
        for n in ["toegekend", "bedrag", "rechtsmiddel", "einde", "wijze"] {
            assert!(geplaatst.contains(n), "{n}");
        }
    }

    #[test]
    fn a_template_is_bound_to_exactly_one_record() {
        let geen = TEMPLATE.replace("    besluit: 'w#1'\n", "");
        assert!(lees(Some(&geen), None).unwrap_err().contains("bound to 0"));
        let twee = TEMPLATE.replace("besluit: 'w#1'", "besluit: 'w#1'\n    feit: 'w#1#f'");
        assert!(lees(Some(&twee), None).unwrap_err().contains("bound to 2"));
        // A second template with an id of its own on the same decision.
        let tweede = TEMPLATE["\ntemplates:\n".len()..].replace("id: besluit", "id: ander_besluit");
        let dubbel = format!("{TEMPLATE}{tweede}");
        let e = lees(Some(&dubbel), None).unwrap_err();
        assert!(
            e.contains("two templates on the decision of w#1") && e.contains("'ander_besluit'"),
            "{e}"
        );
        // A template on another decision is no duplicate.
        let elders = tweede.replace("besluit: 'w#1'", "besluit: 'w#3'");
        assert!(lees(Some(&format!("{TEMPLATE}{elders}")), None).is_ok());
    }

    #[test]
    fn a_part_has_a_known_element_and_source() {
        let e = lees(
            Some(&TEMPLATE.replace(
                "nldd: nldd-box\n        kop",
                "nldd: nldd-zoiets\n        kop",
            )),
            None,
        )
        .unwrap_err();
        assert!(e.contains("nldd-zoiets"), "{e}");
        let e = lees(
            Some(&TEMPLATE.replace(
                "{toont: rechtsmiddel,",
                "{toont: rechtsmiddel, uit: elders,",
            )),
            None,
        )
        .unwrap_err();
        assert!(e.contains("uit: elders"), "{e}");
        let e = lees(
            Some(&TEMPLATE.replace("{toont: rechtsmiddel,", "{toont: [rechtsmiddel, einde],")),
            None,
        )
        .unwrap_err();
        assert!(e.contains("several outputs"), "{e}");
        let e = lees(
            Some(&TEMPLATE.replace(
                "{toont: rechtsmiddel, nldd: nldd-box,",
                "{toont: [rechtsmiddel, einde], nldd: nldd-list, uit: keten,",
            )),
            None,
        )
        .unwrap_err();
        assert!(e.contains("several outputs"), "{e}");
    }

    /// The statement of reasons is a duty, not an output (Awb 3:47, first
    /// paragraph): a part shows the chain without naming an output, and
    /// places nothing. A part with neither an output nor the chain shows
    /// nothing, and words per value need an output to choose by.
    #[test]
    fn a_part_shows_the_chain_without_an_output() {
        let keten = TEMPLATE.replace(
            "      - {toont: rechtsmiddel,",
            "      - {uit: keten, nldd: nldd-rich-text, kop: Waarom}\n      - {toont: rechtsmiddel,",
        );
        let s = lees(Some(&keten), Some(HUISSTIJL)).unwrap();
        assert_eq!(
            s.gelezen[0].geplaatst(),
            lees(Some(TEMPLATE), None).unwrap().gelezen[0].geplaatst()
        );
        assert_eq!(fouten(&keten), Vec::<String>::new());

        let leeg = keten.replace("{uit: keten, nldd:", "{nldd:");
        let e = lees(Some(&leeg), None).unwrap_err();
        assert!(e.contains("no output and no chain"), "{e}");
        let per_waarde = keten.replace("{uit: keten,", "{uit: keten, tekst: {'true': Ja},");
        let e = lees(Some(&per_waarde), None).unwrap_err();
        assert!(e.contains("no words per value"), "{e}");
    }

    #[test]
    fn a_message_about_a_submission_says_what_makes_it_go() {
        let t = "templates:\n  - {id: o, indiening: 'w#1', titel: O, delen: []}\n";
        assert!(lees(Some(t), None).unwrap_err().contains("volgt_uit"));
        let t = "templates:\n  - {id: o, indiening: 'w#1', volgt_uit: x, titel: O, delen: []}\n";
        assert!(lees(Some(t), None).is_ok());
        let t = "templates:\n  - {id: o, besluit: 'w#1', volgt_uit: x, titel: O, delen: []}\n";
        assert!(lees(Some(t), None).unwrap_err().contains("volgt_uit"));
    }

    #[test]
    fn a_fact_of_sending_names_regulation_article_and_fact() {
        let e = lees(Some("verzending: {feit: 'w#1'}\n"), None).unwrap_err();
        assert!(e.contains("fact of sending"), "{e}");
        assert!(lees(Some("verzending: {feit: 'w#1#f'}\n"), None).is_ok());
    }

    #[test]
    fn keys_are_names_in_braces() {
        assert_eq!(
            sleutels_in("{a} en {b_2}, maar {niet een} of {"),
            BTreeSet::from(["a".to_string(), "b_2".to_string()])
        );
    }

    #[test]
    fn a_refused_spec_keeps_its_house_style_and_says_why() {
        let s = lees(Some(TEMPLATE), Some("herroeping: {h: Herroepen}")).unwrap();
        let g = s.geweigerd(vec!["waarom".into()]);
        assert!(g.is_empty());
        assert_eq!(g.weigering, ["waarom"]);
        assert_eq!(g.herroepingswoorden()["h"], "Herroepen");
    }
    /// A law `w` whose article 1 takes a BESCHIKKING that is made known, with
    /// a hook on that stage (article 2) giving the remedy and the channel,
    /// an unrelated output `elders` (article 3), and a fact with one field
    /// (article 4).
    const WET: &str = r#"
$id: w
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
procedure:
  - id: beschikking
    default: true
    applies_to:
      legal_character: BESCHIKKING
    stages:
      - name: BESLUIT
      - name: BEKENDMAKING
articles:
  - number: '1'
    text: Het besluit
    machine_readable:
      execution:
        produces:
          legal_character: BESCHIKKING
        output:
          - name: toegekend
            type: boolean
          - name: bedrag
            type: number
        actions:
          - output: toegekend
            value: true
          - output: bedrag
            value: 1
  - number: '2'
    text: De bekendmaking
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to:
            legal_character: BESCHIKKING
            stage: BEKENDMAKING
      execution:
        output:
          - name: rechtsmiddel
            type: string
          - name: einde
            type: date
          - name: wijze
            type: string
        actions:
          - output: rechtsmiddel
            value: BEZWAAR
          - output: einde
            value: '2026-03-01'
          - output: wijze
            value: papier
  - number: '3'
    text: Iets anders
    machine_readable:
      execution:
        output:
          - name: elders
            type: number
        actions:
          - output: elders
            value: 2
  - number: '4'
    text: Het verzoek
    machine_readable:
      requires:
        - fact: verzocht
          description: Dat het verzoek ging.
          parameters:
            - wat
      execution:
        parameters:
          - name: wat
            type: string
        output:
          - name: verzoek_gedaan
            type: boolean
        actions:
          - output: verzoek_gedaan
            value: true
"#;

    fn fouten(spec: &str) -> Vec<String> {
        let mut service = LawExecutionService::new();
        service.load_law(WET).unwrap();
        let spec = lees(Some(spec), Some(HUISSTIJL)).unwrap();
        controleer(
            &spec,
            &service,
            NaiveDate::from_ymd_opt(2026, 6, 1).unwrap(),
        )
    }

    const HUISSTIJL: &str = "afzender: {rollen: {beslisser: Het college}}";

    /// A key, a subject or a channel names what the template's own record
    /// gives: an output the law has elsewhere is no value of this message.
    #[test]
    fn a_template_names_only_what_its_own_record_gives() {
        assert_eq!(fouten(TEMPLATE), Vec::<String>::new());

        let kanaal = fouten(&TEMPLATE.replace("kanaal: wijze", "kanaal: elders"));
        assert!(
            kanaal.iter().any(|f| f.contains("places 'elders'")),
            "{kanaal:?}"
        );
        let sleutel = fouten(&TEMPLATE.replace("{bedrag}", "{elders}"));
        assert!(
            sleutel.iter().any(|f| f.contains("places 'elders'")),
            "{sleutel:?}"
        );
        let onderwerp = fouten(&TEMPLATE.replace(
            "    kanaal: wijze\n",
            "    kanaal: wijze\n    onderwerp: {toont: elders, tekst: {'2': Twee}}\n",
        ));
        assert!(
            onderwerp.iter().any(|f| f.contains("places 'elders'")),
            "{onderwerp:?}"
        );
    }

    /// A message about a fact names the fields the fact holds.
    #[test]
    fn a_message_about_a_fact_names_the_fields_of_the_fact() {
        let feit = |toont: &str| {
            format!(
                "{TEMPLATE}  - {{id: verzoek, feit: 'w#4#verzocht', titel: V, delen: [{{toont: {toont}, nldd: nldd-text}}]}}\n"
            )
        };
        assert_eq!(fouten(&feit("wat")), Vec::<String>::new());
        let elders = fouten(&feit("bedrag"));
        assert!(
            elders
                .iter()
                .any(|f| f.contains("verzoek") && f.contains("places 'bedrag'")),
            "{elders:?}"
        );
    }

    /// The one who signs is a role of the sender in the house style.
    #[test]
    fn a_template_is_signed_by_a_role_of_the_house_style() {
        let getekend = TEMPLATE.replace(
            "    kanaal: wijze\n",
            "    kanaal: wijze\n    ondertekenaar: beslisser\n",
        );
        assert!(lees(Some(&getekend), Some(HUISSTIJL)).is_ok());
        let e = lees(
            Some(&getekend.replace("ondertekenaar: beslisser", "ondertekenaar: portier")),
            Some(HUISSTIJL),
        )
        .unwrap_err();
        assert!(
            e.contains("'portier'") && e.contains("afzender.rollen"),
            "{e}"
        );
        assert!(
            lees(Some(&getekend), None).is_err(),
            "without a house style no role is known"
        );
    }
    /// A fictional policy whose hook on the stage BEKENDMAKING of the
    /// decision of `w#1` gives a sentence of the statement of reasons as an
    /// output. Nothing in the platform writes that sentence.
    const BELEID_MET_MOTIVERING: &str = r#"
$id: beleid_motivering
regulatory_layer: UITVOERINGSBELEID
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: FICTIEF. Bij de bekendmaking staat waarom het bedrag zo hoog is.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to:
            legal_character: BESCHIKKING
            stage: BEKENDMAKING
            basis: w#1
      execution:
        output:
          - name: motivering_zin
            type: string
        actions:
          - output: motivering_zin
            value: Het bedrag volgt uit uw inkomen.
"#;

    /// A sentence of the statement of reasons that policy gives as an output
    /// of a hook on the announcement is part of the message: the template of
    /// the decision must give it a place, and it then shows it as any output.
    #[test]
    fn a_statement_of_reasons_from_policy_is_an_output_the_template_places() {
        let mut service = LawExecutionService::new();
        service.load_law(WET).unwrap();
        service.load_law(BELEID_MET_MOTIVERING).unwrap();
        let on = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
        let besluit = bekendmakingen(&service, on)
            .besluiten
            .into_iter()
            .find(|b| b.artikel == "w#1")
            .unwrap();
        assert_eq!(
            besluit.verplicht.get("motivering_zin").map(String::as_str),
            Some("beleid_motivering#1")
        );

        let zonder = lees(Some(TEMPLATE), Some(HUISSTIJL)).unwrap();
        let fouten = controleer(&zonder, &service, on);
        assert!(
            fouten
                .iter()
                .any(|f| f.contains("'motivering_zin' (beleid_motivering#1) has no place")),
            "{fouten:?}"
        );
        let met = TEMPLATE.replace(
            "      - {toont: rechtsmiddel,",
            "      - {toont: motivering_zin, nldd: nldd-rich-text, kop: Waarom}\n      - {toont: rechtsmiddel,",
        );
        let spec = lees(Some(&met), Some(HUISSTIJL)).unwrap();
        assert_eq!(controleer(&spec, &service, on), Vec::<String>::new());
    }

    /// A template list with `extra` appended to the one template of the
    /// decision of `w#1`.
    fn met(extra: &str) -> String {
        format!("{TEMPLATE}{extra}")
    }

    #[test]
    fn a_decision_made_known_without_a_template_is_an_error() {
        let f = fouten("templates: []\n");
        assert!(
            f.iter().any(|f| f
                == "the decision of w#1 is made known (stage BEKENDMAKING) and has no template"),
            "{f:?}"
        );
    }

    #[test]
    fn a_template_on_a_decision_the_law_does_not_make_known_is_an_error() {
        let f = fouten(&met(
            "  - {id: elders, besluit: 'w#3', titel: E, delen: [{toont: elders, nldd: nldd-text}]}\n",
        ));
        assert!(
            f.iter()
                .any(|f| f.contains("'elders'") && f.contains("the law has no decision of w#3")),
            "{f:?}"
        );
    }

    #[test]
    fn a_message_about_a_submission_names_an_article_that_establishes_one() {
        let f = fouten(&met(
            "  - {id: ontvangst, indiening: 'w#3', volgt_uit: elders, titel: O, delen: []}\n",
        ));
        assert!(
            f.iter()
                .any(|f| f.contains("w#3 establishes no submission")),
            "{f:?}"
        );
    }

    #[test]
    fn a_message_about_a_fact_names_a_fact_the_article_requires() {
        let f = fouten(&met(
            "  - {id: verzoek, feit: 'w#4#anders', titel: V, delen: [{toont: wat, nldd: nldd-text}]}\n",
        ));
        assert!(
            f.iter()
                .any(|f| f.contains("w#4 requires no fact 'anders'")),
            "{f:?}"
        );
    }

    #[test]
    fn an_addressee_names_an_output_or_parameter_of_the_law() {
        let f = fouten(&TEMPLATE.replace(
            "    kanaal: wijze\n",
            "    kanaal: wijze\n    geadresseerde: [wat, niemand]\n",
        ));
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(f[0].contains("is addressed by 'niemand'"), "{f:?}");
    }

    /// A hook whose `applies_to.basis` names another decision does not fire
    /// on this one: its output is no part of the message.
    #[test]
    fn a_hook_for_another_basis_adds_nothing_to_the_message() {
        let mut service = LawExecutionService::new();
        service.load_law(WET).unwrap();
        service
            .load_law(&BELEID_MET_MOTIVERING.replace("basis: w#1", "basis: w#9"))
            .unwrap();
        let on = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
        let besluit = bekendmakingen(&service, on)
            .besluiten
            .into_iter()
            .find(|b| b.artikel == "w#1")
            .unwrap();
        assert!(
            !besluit.verplicht.contains_key("motivering_zin"),
            "{besluit:?}"
        );
        assert!(!besluit.bekend.contains("motivering_zin"), "{besluit:?}");
        let spec = lees(Some(TEMPLATE), Some(HUISSTIJL)).unwrap();
        assert_eq!(controleer(&spec, &service, on), Vec::<String>::new());
    }

    /// A fictional general act `algemeen` that defines the procedure of a
    /// BESCHIKKING, in force from 2026-01-01 only.
    const ALGEMEEN: &str = r#"
$id: algemeen
regulatory_layer: WET
publication_date: '2025-12-01'
valid_from: '2026-01-01'
procedure:
  - id: beschikking
    default: true
    applies_to:
      legal_character: BESCHIKKING
    stages:
      - name: BESLUIT
      - name: BEKENDMAKING
articles:
  - number: '1'
    text: FICTIEF. Een besluit wordt bekendgemaakt.
"#;

    /// Before the act that defines its procedure is in force, a decision is
    /// not placed among those made known: why is reported, and the check
    /// names it, instead of passing the decision by as one without a message.
    #[test]
    fn a_decision_whose_procedure_is_not_in_force_is_reported() {
        let begin = WET.find("procedure:").unwrap();
        let eind = WET.find("articles:").unwrap();
        // `w` without a procedure of its own, and in force a year earlier.
        let zonder = format!("{}{}", &WET[..begin], &WET[eind..])
            .replace("valid_from: '2026-01-01'", "valid_from: '2025-01-01'")
            .replace(
                "publication_date: '2026-01-01'",
                "publication_date: '2025-01-01'",
            );
        let mut service = LawExecutionService::new();
        service.load_law(&zonder).unwrap();
        service.load_law(ALGEMEEN).unwrap();

        let ervoor = bekendmakingen(&service, NaiveDate::from_ymd_opt(2025, 12, 31).unwrap());
        assert!(ervoor.besluiten.is_empty(), "{:?}", ervoor.besluiten);
        assert_eq!(ervoor.onbepaald.len(), 1, "{:?}", ervoor.onbepaald);
        assert!(
            ervoor.onbepaald[0].starts_with("the decision of w#1:")
                && ervoor.onbepaald[0].contains("no version in force"),
            "{:?}",
            ervoor.onbepaald
        );

        let erna = bekendmakingen(&service, NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
        assert!(erna.onbepaald.is_empty(), "{:?}", erna.onbepaald);
        assert_eq!(
            erna.besluiten
                .iter()
                .map(|b| b.artikel.as_str())
                .collect::<Vec<_>>(),
            ["w#1"]
        );
    }

    #[test]
    fn a_refused_spec_carries_its_reasons_to_the_screen() {
        let s = lees(Some(TEMPLATE), None).unwrap();
        assert!(serde_json::to_value(&s).unwrap().get("weigering").is_none());
        let g = s.geweigerd(vec!["the decision of w#1 has no template".into()]);
        assert_eq!(
            serde_json::to_value(&g).unwrap()["weigering"],
            serde_json::json!(["the decision of w#1 has no template"])
        );
    }
}
