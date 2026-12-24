//! The bundle the app plays from in the browser: the files of this crate's
//! own corpus ([`CORPUS`]), by their path in the repository, built into the
//! page.
//!
//! That corpus has the layout of a source: the cases (`casussen/`), each
//! with its own regelwerken, the fictional policy of a fictional
//! municipality or school (`casussen/<id>/regulation/nl/`), the cells
//! (`cells/`, with their reductions), and in `regulation/nl/` what belongs
//! to no single case and is not in the regelrecht corpus: the Wet digitale
//! overheid and the policy both parking cases share. The laws and regulations of the State that the
//! regelrecht corpus holds are not among them: the cases run those of the
//! regelrecht corpus ([`UIT_REGELRECHT`]),
//! such as the one complete Awb, a second root after this crate's corpus
//! ([`REGELRECHT`]). The register
//! (`pocs/registry.yaml`, `corpus` of `chronolexografie`) names both
//! directories for the build, which copies every file under them except the
//! scenarios. A test below holds that every
//! shared regelwerk and cell in it is one a case lists ([`mappen`]), so
//! nothing dead ends up in the browser; a case's own regelwerken count for
//! that case anyway.
//!
//! Next to it the page may hold sources ([`Bron`]): a corpus the portal
//! fetches when the page loads, such as a branch of another repository
//! (`sources` of `chronolexografie` in the register). A source holds its own
//! cases (`casussen/`), regelwerken (`regulation/nl/`) and cells (`cells/`,
//! with their reductions).
//! A case from a source runs on that source alone: one corpus at a time,
//! so its own Awb and regelwerken are the ones that count, and nothing of
//! this crate's corpus takes their place. The cases of this crate never
//! see a source ([`met_bronnen`]).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use regelrecht_cel::{Bundle, Error};
use serde::{Deserialize, Serialize};

#[cfg(doc)]
use crate::casus::Casus;
use crate::casus::{Regelwerken, casussen as lees_casussen};
use crate::kern::{Corpus, Result};
use crate::ui_spec;

/// Where a source holds its UI spec: at its root, where the portal puts
/// the file its manifest names (`UI_SPEC` in
/// `packages/corpus/src/source_manifest.rs`).
pub const UI_SPEC: &str = "ui_spec.yaml";

/// Where a source holds its templates and the house style of its authority
/// ([`crate::berichten`]): at its root, where the portal puts the files its
/// manifest names (`BERICHTEN` and `BERICHTTEKSTEN` in
/// `packages/corpus/src/source_manifest.rs`).
pub const BERICHTEN: &str = "berichten.yaml";
pub const BERICHTTEKSTEN: &str = "berichtteksten.yaml";

/// This crate's corpus, under the repository root: the cases under
/// `casussen`, the regelwerken under `regulation/nl` and the cells under
/// `cells`, with their reductions.
pub const CORPUS: &str = "packages/poc-chronolexografie/corpus";

/// The case files, under the repository root.
pub const CASUSSEN: &str = "packages/poc-chronolexografie/corpus/casussen";

/// The regelrecht corpus, under the repository root: the second root of the
/// bundle, after [`CORPUS`]. A regelwerk with the same `$id` in both runs
/// from [`CORPUS`].
pub const REGELRECHT: &str = "corpus";

/// The directories of the regelrecht corpus that the cases run and the
/// bundle takes along, under the repository root. Only these: the bundle
/// goes to the browser.
pub const UIT_REGELRECHT: &[&str] = &[
    "corpus/regulation/nl/wet/algemene_wet_bestuursrecht",
    "corpus/regulation/nl/wet/leerplichtwet_1969",
    "corpus/regulation/nl/amvb/besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw",
    "corpus/regulation/nl/ministeriele_regeling/regeling_gehandicaptenparkeerkaart",
    "corpus/regulation/nl/ministeriele_regeling/regeling_vaststelling_schoolvakanties_20252030",
];

/// Every case of this crate, read from the repository at `repo` as the
/// build bundles it ([`bestanden_van_schijf`], [`casussen`]).
///
/// # Errors
///
/// When a file cannot be read, or the bundle makes no cases.
pub fn van_schijf(repo: &Path) -> Result<Vec<Corpus>> {
    casussen(bestanden_van_schijf(repo)?)
}

/// The files of the bundle, read from the repository at `repo` as the build
/// bundles them: those under [`CORPUS`] and [`UIT_REGELRECHT`], except the
/// scenarios, each by its path in the repository.
///
/// # Errors
///
/// When a file cannot be read.
pub fn bestanden_van_schijf(repo: &Path) -> Result<BTreeMap<String, String>> {
    let mut files = BTreeMap::new();
    for dir in std::iter::once(CORPUS).chain(UIT_REGELRECHT.iter().copied()) {
        verzamel(repo, Path::new(dir), &mut files)?;
    }
    Ok(files)
}

/// Every file under `dir` (relative to `repo`) except the scenarios, by its
/// path under `repo`, as the build bundles them
/// (frontend/scripts/copy-assets.js).
fn verzamel(repo: &Path, dir: &Path, uit: &mut BTreeMap<String, String>) -> Result<()> {
    let lees = |e: std::io::Error| Error::Setup(format!("{}: {e}", dir.display()));
    for entry in std::fs::read_dir(repo.join(dir)).map_err(lees)? {
        let path = entry.map_err(lees)?.path();
        let Some(naam) = path.file_name() else {
            continue;
        };
        let rel = dir.join(naam);
        if path.is_dir() {
            if naam != "scenarios" {
                verzamel(repo, &rel, uit)?;
            }
        } else {
            let text = std::fs::read_to_string(&path).map_err(lees)?;
            uit.insert(rel.to_string_lossy().replace('\\', "/"), text);
        }
    }
    Ok(())
}

/// Every case on the bundle `files`, each a path under the repository root
/// with its text.
pub fn casussen(files: BTreeMap<String, String>) -> Result<Vec<Corpus>> {
    let bundle = Bundle::new(files).map_err(|e| Error::Setup(format!("the bundle: {e}")))?;
    Corpus::alle_in(
        Arc::new(bundle),
        &[PathBuf::from(CORPUS), PathBuf::from(REGELRECHT)],
        Path::new(CASUSSEN),
    )
}

/// Where a source's files are in the bundle a case from it plays on:
/// `bron/<name>/...`.
pub const BRONNEN: &str = "bron";

/// A source as the page gives it: its files by their path in the source, or
/// why the page could not get them (`fout`), such as a portal without the
/// token. `versie` says which state of the source it is, for the visitor;
/// `melding` what the portal says about it, such as that this is its last
/// good copy because GitHub failed.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bron {
    pub naam: String,
    #[serde(default)]
    pub versie: Option<String>,
    #[serde(default)]
    pub bestanden: BTreeMap<String, String>,
    #[serde(default)]
    pub fout: Option<String>,
    #[serde(default)]
    pub melding: Option<String>,
}

/// What became of a source, as the app shows it: unavailable or broken
/// (`fout`, with the file it names), a case from it that did not load
/// (`fouten`), and what loading set aside (`meldingen`), such as a case
/// with the id of a case before it.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct BronStand {
    pub naam: String,
    pub versie: Option<String>,
    pub fout: Option<String>,
    pub fouten: Vec<String>,
    pub meldingen: Vec<String>,
    /// The ids of the cases it adds.
    pub casussen: Vec<String>,
}

/// Every case on the bundle `files` ([`casussen`]), and every case of the
/// `bronnen`, each on its own source alone. A broken
/// regelrecht bundle fails as before; a broken source does not: what went
/// wrong is in its [`BronStand`], and the other cases play on. A case from
/// a source with the id of a case before it is set aside, with a message.
///
/// An empty bundle holds no cases of its own: a page that plays only the
/// cases of its sources gives `{}`.
///
/// # Errors
///
/// When a bundle that is not empty makes no cases ([`casussen`]).
pub fn met_bronnen(
    files: BTreeMap<String, String>,
    bronnen: Vec<Bron>,
) -> Result<(Vec<Corpus>, Vec<BronStand>)> {
    let mut alle = if files.is_empty() {
        Vec::new()
    } else {
        casussen(files)?
    };
    let mut standen = Vec::new();
    for bron in bronnen {
        let mut stand = BronStand {
            naam: bron.naam.clone(),
            versie: bron.versie.clone(),
            fout: bron.fout.clone(),
            meldingen: bron.melding.iter().cloned().collect(),
            ..BronStand::default()
        };
        if stand.fout.is_none() {
            match uit_bron(&bron, &mut stand) {
                Ok(erbij) => {
                    for corpus in erbij {
                        let id = corpus.casus.id.clone();
                        if alle.iter().any(|c| c.casus.id == id) {
                            stand.meldingen.push(format!(
                                "case '{id}' is also a case before this source; the app plays that one"
                            ));
                            continue;
                        }
                        stand.casussen.push(id);
                        alle.push(corpus);
                    }
                }
                Err(e) => stand.fout = Some(e.to_string()),
            }
        }
        standen.push(stand);
    }
    Ok((alle, standen))
}

/// The cases of `bron`, each on the source under `bron/<name>` alone. A case
/// that does not load is in `stand.fouten`.
///
/// # Errors
///
/// When the name of the source is no name, its files make no bundle, or its
/// regelwerken or case files do not read.
pub fn uit_bron(bron: &Bron, stand: &mut BronStand) -> Result<Vec<Corpus>> {
    let wortel = Path::new(BRONNEN).join(&bron.naam);
    // A name is one path component of a-z, 0-9 and '-', so it stays under
    // `bron/`.
    let geldig = bron
        .naam
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if bron.naam.is_empty() || !geldig {
        return Err(Error::Setup(format!(
            "'{}' is no name of a source",
            bron.naam
        )));
    }
    let alles: BTreeMap<String, String> = bron
        .bestanden
        .iter()
        .map(|(pad, tekst)| (format!("{}/{pad}", wortel.display()), tekst.clone()))
        .collect();
    let bundle: Arc<Bundle> = Arc::new(
        Bundle::new(alles).map_err(|e| Error::Setup(format!("source '{}': {e}", bron.naam)))?,
    );
    let roots = [wortel.clone()];
    // A UI spec that does not read costs the prefill and the views beside a
    // decision, not the cases: they play with empty forms, and the source
    // says why.
    let spec = match bron.bestanden.get(UI_SPEC).map(|t| ui_spec::lees(t)) {
        Some(Ok(spec)) => spec,
        Some(Err(e)) => {
            stand.meldingen.push(format!(
                "{UI_SPEC}: {e}; the forms are not prefilled and no answers show beside a decision"
            ));
            ui_spec::UiSpec::default()
        }
        None => ui_spec::UiSpec::default(),
    };
    // Templates that do not read cost the messages, not the cases: the
    // source says why, and each record shows without its message.
    let berichten = match crate::berichten::lees(
        bron.bestanden.get(BERICHTEN).map(String::as_str),
        bron.bestanden.get(BERICHTTEKSTEN).map(String::as_str),
    ) {
        Ok(b) => b,
        Err(e) => {
            stand
                .meldingen
                .push(format!("{e}; no record shows as a message"));
            crate::berichten::Berichtenspec::default().geweigerd(vec![e])
        }
    };
    let regelwerken = Regelwerken::load(&*bundle, &roots)?;
    stand
        .meldingen
        .extend(regelwerken.meldingen.iter().cloned());
    let mut uit = Vec::new();
    for mut casus in lees_casussen(&*bundle, &wortel.join("casussen"))? {
        casus.bron = Some(bron.naam.clone());
        let id = casus.id.clone();
        match Corpus::load(bundle.clone(), &roots, &regelwerken, casus) {
            Ok(mut c) => {
                // A case with a UI spec of its own in the source
                // (`casussen/<id>/ui_spec.yaml`) shows that one, as a case of
                // this crate does; the others show the source's. One that
                // does not read refuses the case: it was written for it.
                let eigen = format!("casussen/{id}/{UI_SPEC}");
                c.ui_spec = match bron.bestanden.get(&eigen).map(|t| ui_spec::lees(t)) {
                    Some(Ok(eigen_spec)) => eigen_spec,
                    Some(Err(e)) => {
                        stand.fouten.push(format!("case '{id}': {eigen}: {e}"));
                        continue;
                    }
                    None => spec.clone(),
                };
                // A UI spec that asks what the law gives no ground for, such
                // as a lookup of a fact no article of the executor requires,
                // refuses the case; so does one that cannot be checked, since
                // what it would show is then unchecked.
                let gaten = match crate::kern::ui_spec_zonder_grond(&c) {
                    Ok(gaten) => gaten,
                    Err(e) => vec![format!("the UI spec could not be checked: {e}")],
                };
                if !gaten.is_empty() {
                    stand
                        .fouten
                        .push(format!("case '{id}': {}", gaten.join("; ")));
                    continue;
                }
                c.berichten = berichten.clone();
                // A coupling between a hook and its host that cannot work
                // as written still loads and plays; the source says so. A
                // service that does not load is the case's own error, when
                // it plays. The service is kept in the corpus
                // ([`Corpus::service`]), so what the checks of the templates
                // find is taken out before the corpus changes.
                let mut fouten = Vec::new();
                let mut opmerkingen = std::collections::BTreeMap::new();
                if let Ok(service) = c.service() {
                    // Templates that do not hold against the law of the case
                    // on its day are refused: the case plays, and no record
                    // of it shows as a message. A source without a file of
                    // templates makes no message and is no case of this
                    // check; one with an empty file is.
                    if c.berichten.uit_bestand {
                        fouten =
                            crate::berichten::controleer(&c.berichten, service, c.casus.speeldatum);
                        // What the law says of a template that is no fault of
                        // a message: a remark for the employee, no refusal.
                        opmerkingen = crate::berichten::opmerkingen(
                            &c.berichten,
                            service,
                            c.casus.speeldatum,
                        );
                    }
                    for warning in service.hook_coupling_warnings() {
                        let warning = warning.to_string();
                        if !stand.meldingen.contains(&warning) {
                            stand.meldingen.push(warning);
                        }
                    }
                }
                c.berichten.opmerkingen = opmerkingen;
                if !fouten.is_empty() {
                    stand.meldingen.push(format!(
                        "case '{id}': the templates do not hold against the law on {} ({}); no record shows as a message",
                        c.casus.speeldatum,
                        fouten.join("; ")
                    ));
                    c.berichten = c.berichten.geweigerd(fouten);
                }
                uit.push(c);
            }
            Err(e) => stand.fouten.push(format!("case '{id}': {e}")),
        }
    }
    Ok(uit)
}

/// The directories, under the repository root, that the bundle of `alle`
/// holds: the case files, and per case its corpus ([`Casus::corpus`]) and
/// the directories of its own cell and the other cells of its sphere
/// (RFC-048).
pub fn mappen(alle: &[Corpus]) -> BTreeSet<String> {
    let mut uit = BTreeSet::from([CASUSSEN.to_string()]);
    for c in alle {
        uit.extend(c.casus.corpus.iter().map(|m| {
            let gedeeld = format!("{REGELRECHT}/{m}");
            if UIT_REGELRECHT.contains(&gedeeld.as_str()) {
                gedeeld
            } else {
                format!("{CORPUS}/{m}")
            }
        }));
        let cellen =
            std::iter::once(&c.casus.cel).chain(c.casus.andere_cellen.iter().map(|a| &a.cel));
        uit.extend(cellen.map(|cel| format!("{CORPUS}/cells/{cel}")));
    }
    // The reductions of a cell are in its directory already.
    let binnen = |m: &String| {
        uit.iter()
            .any(|ander| ander != m && m.starts_with(&format!("{ander}/")))
    };
    uit.iter().filter(|m| !binnen(m)).cloned().collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::kern::Recording;

    fn repo() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// The `corpus` the register lists for this app.
    fn in_het_register() -> BTreeSet<String> {
        #[derive(serde::Deserialize)]
        struct Register {
            pocs: Vec<Poc>,
        }
        #[derive(serde::Deserialize)]
        struct Poc {
            slug: String,
            #[serde(default)]
            corpus: Vec<String>,
        }
        let yaml = std::fs::read_to_string(repo().join("pocs/registry.yaml")).unwrap();
        let register: Register = serde_yaml_ng::from_str(&yaml).unwrap();
        let poc = register
            .pocs
            .into_iter()
            .find(|p| p.slug == "chronolexografie")
            .expect("chronolexografie in pocs/registry.yaml");
        poc.corpus.into_iter().collect()
    }

    fn verzamel(dir: &Path, uit: &mut BTreeMap<String, String>) {
        super::verzamel(&repo(), dir, uit).unwrap();
    }

    #[test]
    fn the_register_names_this_crates_corpus_and_the_regelrecht_directories() {
        let verwacht = std::iter::once(CORPUS)
            .chain(UIT_REGELRECHT.iter().copied())
            .map(str::to_string)
            .collect();
        assert_eq!(in_het_register(), verwacht);
    }

    /// The bundled cases hold to what loading a source holds a case to: a
    /// UI spec that asks nothing the law gives no ground for.
    #[test]
    fn a_bundled_case_asks_nothing_the_law_gives_no_ground_for() {
        for c in van_schijf(&repo()).unwrap() {
            let gaten = crate::kern::ui_spec_zonder_grond(&c).unwrap();
            assert!(gaten.is_empty(), "case '{}': {gaten:?}", c.casus.id);
        }
    }

    #[test]
    fn every_directory_of_the_corpus_is_one_a_case_needs() {
        // The build bundles the whole directory, so a regelwerk or a cell
        // that no case runs would go to the browser for nothing.
        let alle = van_schijf(&repo()).unwrap();
        let nodig = mappen(&alle);
        let aanwezig: BTreeSet<String> = gebundeld()
            .keys()
            .map(|pad| pad.rsplit_once('/').unwrap().0.to_string())
            .collect();
        for map in aanwezig {
            assert!(
                nodig
                    .iter()
                    .any(|n| map == *n || map.starts_with(&format!("{n}/"))),
                "{map} is in the corpus, but no case needs it"
            );
        }
    }

    #[test]
    fn the_bundle_plays_every_case_as_the_whole_corpus_does() {
        // The derivation over the bundle sees only the directories the
        // register lists, and still finds what it finds over the whole
        // corpus: nothing a case needs is missing from the bundle.
        let mut files = BTreeMap::new();
        for dir in in_het_register() {
            verzamel(Path::new(&dir), &mut files);
        }
        let gebundeld = casussen(files).unwrap();
        let op_schijf = van_schijf(&repo()).unwrap();
        assert_eq!(gebundeld.len(), op_schijf.len());
        for (b, d) in gebundeld.iter().zip(&op_schijf) {
            assert_eq!(b.beschrijving(), d.beschrijving(), "{}", d.casus.id);
            let lengtes = |c: &Corpus| -> Vec<usize> {
                c.cell().unwrap().kronieken().iter().map(Vec::len).collect()
            };
            assert_eq!(lengtes(b), lengtes(d), "{}", d.casus.id);
        }
    }

    #[test]
    fn a_bundle_without_a_file_a_case_needs_fails_at_the_start() {
        let mut files = BTreeMap::new();
        for dir in in_het_register() {
            verzamel(Path::new(&dir), &mut files);
        }
        // Without its catalogue the school has no cell.
        let mut without_cell = files.clone();
        without_cell.remove(&format!("{CORPUS}/cells/obs_de_klimop/cel.yaml"));
        let e = casussen(without_cell).unwrap_err().to_string();
        assert!(e.contains(&format!("{CORPUS}/cells/obs_de_klimop")), "{e}");
        // Without a reduction its catalogue names, the cell does not open.
        files.remove(&format!("{CORPUS}/{VERLOF}"));
        let e = casussen(files).unwrap_err().to_string();
        assert!(
            e.contains("reductie_verlof_al_verleend_in_schooljaar")
                && e.contains("only the answers of its own reductions"),
            "{e}"
        );
    }

    /// The own regelwerk of the case of the business permit, by its path
    /// under [`CORPUS`].
    const KVK_BELEID: &str = "casussen/bedrijfsparkeervergunning/regulation/nl/uitvoeringsbeleid/\
         beleid_handelsregister_kamer_van_koophandel/2026-01-01.yaml";

    #[test]
    fn the_own_regelwerken_of_a_case_count_without_being_named() {
        // Moved to the shared regulation and named by no case, the policy
        // counts for none, and the case that needs it no longer loads.
        let e = verplaatst(
            KVK_BELEID,
            "regulation/nl/uitvoeringsbeleid/beleid_handelsregister_kamer_van_koophandel/2026-01-01.yaml",
            str::to_string,
        );
        assert!(
            e.contains(
                "case 'bedrijfsparkeervergunning' needs regelwerk \
                 'beleid_handelsregister_kamer_van_koophandel', which is not in the corpus"
            ),
            "{e}"
        );
    }

    #[test]
    fn a_case_that_names_the_own_regelwerken_of_another_is_refused() {
        let mut files = gebundeld();
        let pad = format!("{CASUSSEN}/gehandicaptenparkeerkaart.yaml");
        let tekst = files[&pad].replacen(
            "corpus:\n",
            "corpus:\n  - casussen/bedrijfsparkeervergunning/regulation/nl/uitvoeringsbeleid/beleid_handelsregister_kamer_van_koophandel\n",
            1,
        );
        files.insert(pad, tekst);
        let e = casussen(files).unwrap_err().to_string();
        assert!(e.contains("count only for that case"), "{e}");
    }

    #[test]
    fn another_directory_under_the_cases_is_ignored() {
        let mut files = gebundeld();
        files.insert(format!("{CASUSSEN}/notities/README.md"), "notities".into());
        assert_eq!(
            casussen(files).unwrap().len(),
            casussen(gebundeld()).unwrap().len()
        );
    }

    #[test]
    fn own_regelwerken_without_a_case_are_refused() {
        let e = verplaatst(
            KVK_BELEID,
            "casussen/los/regulation/nl/uitvoeringsbeleid/beleid_handelsregister_kamer_van_koophandel/2026-01-01.yaml",
            str::to_string,
        );
        assert!(e.contains("no case los.yaml"), "{e}");
    }

    /// The bundle of this crate as the build makes it.
    fn gebundeld() -> BTreeMap<String, String> {
        let mut files = BTreeMap::new();
        for dir in in_het_register() {
            verzamel(Path::new(&dir), &mut files);
        }
        files
    }

    /// A source on disk as the portal gives it: a folder, or a manifest
    /// (packages/corpus/src/source_manifest.rs).
    fn uit_map(pad: &Path) -> BTreeMap<String, String> {
        regelrecht_corpus::source_manifest::lokaal(pad).unwrap()
    }

    /// The Awb of this crate's corpus and the reductions of no cell, by
    /// their path in a source.
    fn awb() -> BTreeMap<String, String> {
        gebundeld()
            .into_iter()
            .filter_map(|(pad, tekst)| {
                let pad = pad
                    .strip_prefix(&format!("{CORPUS}/"))
                    .or_else(|| pad.strip_prefix(&format!("{REGELRECHT}/")))?
                    .to_string();
                (pad.starts_with("regulation/nl/wet/algemene_wet_bestuursrecht/")
                    || pad.starts_with("cells/reductions/"))
                .then_some((pad, tekst))
            })
            .collect()
    }

    /// The test source in `tests/bron-voorbeeld`, with a copy of the Awb: a
    /// source brings every regelwerk its cases run.
    fn voorbeeld() -> Bron {
        let mut bestanden =
            uit_map(&repo().join("packages/poc-chronolexografie/tests/bron-voorbeeld"));
        bestanden.extend(awb());
        Bron {
            naam: "voorbeeld".into(),
            versie: Some("abc1234".into()),
            bestanden,
            ..Bron::default()
        }
    }

    /// The form of the application of the chosen case on `dag`: the form of
    /// the submission its article establishes (`vormen.indieningen`).
    fn aanvraagvorm(spel: &mut crate::spel::Spel, dag: chrono::NaiveDate) -> serde_json::Value {
        let artikel = spel.casus().unwrap()["artikel"]
            .as_str()
            .unwrap()
            .to_string();
        spel.vormen(dag).unwrap()["indieningen"][&artikel].clone()
    }

    /// Play the case `id` as its example says: apply, and decide with the
    /// example findings; the decision's outputs.
    fn speel(spel: &mut crate::spel::Spel, id: &str) -> serde_json::Value {
        speel_besluit(spel, id)["outputs"].clone()
    }

    /// The decision `speel` records, whole: its fields as well as its outputs.
    fn speel_besluit(spel: &mut crate::spel::Spel, id: &str) -> serde_json::Value {
        speel_besluit_met_bekendmaking(spel, id)["besluit"].clone()
    }

    /// [`speel_besluit`], with the announcement beside the decision.
    fn speel_besluit_met_bekendmaking(spel: &mut crate::spel::Spel, id: &str) -> serde_json::Value {
        let casus = spel.kiezen(id).unwrap();
        let map = |v: &serde_json::Value| v.as_object().cloned().unwrap_or_default();
        let dag = casus["speeldatum"].as_str().unwrap().parse().unwrap();
        let artikel = casus["artikel"].as_str().unwrap();
        let gram = spel
            .record(
                Recording::of(
                    artikel,
                    &map(&casus["voorbeeld"]["indieningen"][casus["artikel"].as_str().unwrap()]),
                ),
                dag,
            )
            .unwrap();
        spel.record(
            Recording::requested(
                Some(gram["id"].as_str().unwrap()),
                &map(&casus["voorbeeld"]["besluiten"][casus["besluit"].as_str().unwrap()]),
            ),
            dag,
        )
        .unwrap()
    }

    #[test]
    fn an_empty_bundle_plays_only_the_cases_of_its_sources() {
        let (alle, standen) = met_bronnen(BTreeMap::new(), vec![voorbeeld()]).unwrap();
        assert!(standen[0].fout.is_none(), "{:?}", standen[0]);
        let ids: Vec<&str> = alle.iter().map(|c| c.casus.id.as_str()).collect();
        assert_eq!(ids, ["voorbeeld_subsidie"]);
        let (alle, standen) = met_bronnen(BTreeMap::new(), Vec::new()).unwrap();
        assert!(alle.is_empty() && standen.is_empty());
    }

    #[test]
    fn a_case_from_a_source_plays_to_a_decision() {
        let (alle, standen) = met_bronnen(gebundeld(), vec![voorbeeld()]).unwrap();
        let mut spel = crate::spel::Spel::met_bronnen(alle, standen);
        let lijst = spel.casussen().unwrap();
        assert_eq!(lijst["bronnen"][0]["naam"], "voorbeeld");
        let outputs = speel(&mut spel, "voorbeeld_subsidie");
        assert_eq!(outputs["subsidie_verleend"], serde_json::json!(true));
    }

    /// The test source in `tests/bron-voorinvullen`, with a copy of the Awb:
    /// a register cell answers the name at a number, and its UI spec
    /// prefills the application's name from it.
    fn voorinvullen_bron() -> Bron {
        let mut bestanden =
            uit_map(&repo().join("packages/poc-chronolexografie/tests/bron-voorinvullen"));
        bestanden.extend(awb());
        Bron {
            naam: "voorinvullen".into(),
            versie: Some("abc1234".into()),
            bestanden,
            ..Bron::default()
        }
    }

    /// The game on `bron` with its case `voorbeeld_inschrijving` chosen: the
    /// game, the case and its playing date.
    fn voorinvullen_spel(bron: Bron) -> (crate::spel::Spel, serde_json::Value, chrono::NaiveDate) {
        let (alle, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        assert!(standen[0].fout.is_none(), "{:?}", standen[0]);
        let mut spel = crate::spel::Spel::met_bronnen(alle, standen);
        let casus = spel.kiezen("voorbeeld_inschrijving").unwrap();
        let dag = casus["speeldatum"].as_str().unwrap().parse().unwrap();
        (spel, casus, dag)
    }

    const NAAM_UIT_REGISTER: &str = "voorbeeld_inschrijving#2#naam_volgens_register";
    const BESTUUR_UIT_REGISTER: &str = "voorbeeld_inschrijving#3#bestuur_volgens_register";

    /// A field that holds a table (schema v0.8.20) gives the form its
    /// columns, and the register prefills it with the rows it recorded.
    #[test]
    fn a_table_field_gives_the_form_its_columns_and_is_prefilled() {
        let (mut spel, casus, dag) = voorinvullen_spel(voorinvullen_bron());
        let vormen = aanvraagvorm(&mut spel, dag);
        let velden = vormen["velden"].as_array().unwrap();
        let bestuur = velden.iter().find(|v| v["naam"] == "bestuur").unwrap();
        assert_eq!(bestuur["type"], "array");
        assert_eq!(bestuur["mag_leeg"], true);
        assert_eq!(
            bestuur["kolommen"],
            serde_json::json!([
                { "naam": "naam", "type": "string" },
                { "naam": "functie", "type": "string" },
                { "naam": "sinds", "type": "date" },
                { "naam": "vergoeding", "type": "amount" },
            ])
        );
        // A field without columns names none.
        let nummer = velden.iter().find(|v| v["naam"] == "nummer").unwrap();
        assert!(nummer.get("kolommen").is_none(), "{nummer}");

        let bronnen = vormen["prefill"].as_object().unwrap().clone();
        let invoer = casus["voorbeeld"]["indieningen"][casus["artikel"].as_str().unwrap()]
            .as_object()
            .unwrap()
            .clone();
        let ingevuld = spel.voorinvullen(&bronnen, &invoer, dag).unwrap();
        assert_eq!(
            ingevuld["bestuur"]["waarde"],
            serde_json::json!([
                { "naam": "Lid Een", "functie": "voorzitter", "sinds": "2026-01-01", "vergoeding": 12500 },
                { "naam": "Lid Twee", "functie": "penningmeester", "sinds": "2026-01-15", "vergoeding": null },
            ])
        );
        assert_eq!(
            ingevuld["bestuur"]["herkomst"][0]["door"],
            "voorbeeld_register"
        );

        // What the form submits with that table is an application the cell
        // records: the rows fit the columns.
        let mut aanvraag = invoer.clone();
        aanvraag.insert("bestuur".into(), ingevuld["bestuur"]["waarde"].clone());
        let artikel = casus["artikel"].as_str().unwrap().to_string();
        spel.record(Recording::of(&artikel, &aanvraag), dag)
            .unwrap();
        // A row with a column the law does not declare is refused.
        aanvraag.insert("bestuur".into(), serde_json::json!([{ "onbekend": 1 }]));
        let e = spel
            .record(Recording::of(&artikel, &aanvraag), dag)
            .unwrap_err();
        assert!(
            e.to_string().contains("bestuur") && e.to_string().contains("onbekend"),
            "{e}"
        );
    }

    /// A lookup reads the chronicle of every cell, but only a fact that an
    /// article the executor decides under requires: that article is its
    /// ground to need the data. A fact of the register, which only the
    /// register's own articles require, is named.
    #[test]
    fn a_lookup_reads_only_a_fact_an_article_of_the_executor_requires() {
        let mut bron = voorinvullen_bron();
        let wet = "regulation/nl/uitvoeringsbeleid/voorbeeld_inschrijving/2026-01-01.yaml";
        // Article 4, under the executor's authority, requires a fact of its own.
        let tekst = bron.bestanden[wet].replace(
            "    url: https://example.invalid/voorbeeld_inschrijving#4\n    machine_readable:\n",
            "    url: https://example.invalid/voorbeeld_inschrijving#4\n    machine_readable:\n      \
             requires:\n        - fact: brief_verzonden\n          description: De brief.\n          \
             parameters: [kenmerk]\n",
        );
        assert_ne!(tekst, bron.bestanden[wet]);
        bron.bestanden.insert(wet.into(), tekst);
        let spec = "elements:
  - {id: T1, table: {rows: {fact: 'voorbeeld_inschrijving#4#brief_verzonden'}, columns: [{name: k,
      lookup: {fact: 'voorbeeld_inschrijving#4#brief_verzonden', match: {kenmerk: kenmerk}, value: kenmerk}}]}}
  - {id: T2, table: {rows: {fact: 'voorbeeld_inschrijving#4#brief_verzonden'}, columns: [{name: n,
      lookup: {fact: 'voorbeeld_register#1#vereniging_ingeschreven', match: {nummer: kenmerk}, value: naam}}]}}
";
        let alle = geladen_met(bron.clone(), spec);
        let c = alle
            .iter()
            .find(|c| c.casus.id == "voorbeeld_inschrijving")
            .unwrap();
        let fout = crate::kern::opzoekingen_zonder_veld(c, c.casus.speeldatum).unwrap();
        assert_eq!(fout.len(), 1, "{fout:?}");
        assert!(
            fout[0].contains("'T2'")
                && fout[0].contains("voorbeeld_register#1#vereniging_ingeschreven")
                && fout[0].contains("no ground to read it"),
            "{fout:?}"
        );

        // Loading the source refuses the case on it, and names why.
        bron.bestanden.insert(UI_SPEC.into(), spec.into());
        let (alle, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        assert!(
            !alle.iter().any(|c| c.casus.id == "voorbeeld_inschrijving"),
            "the case loaded"
        );
        let fouten = standen[0].fouten.join("\n");
        assert!(
            fouten.contains("case 'voorbeeld_inschrijving'")
                && fouten.contains("'T2'")
                && !fouten.contains("'T1'")
                && fouten.contains("no ground to read it"),
            "{fouten}"
        );
    }

    /// The cases of `bron` loaded without its UI spec, each then given the
    /// UI spec `spec` as it reads: what a check finds in a UI spec that
    /// loading the source would refuse the case on.
    fn geladen_met(mut bron: Bron, spec: &str) -> Vec<Corpus> {
        bron.bestanden.remove(UI_SPEC);
        let (mut alle, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        assert!(
            standen[0].fout.is_none() && standen[0].fouten.is_empty(),
            "{:?}",
            standen[0]
        );
        let spec = ui_spec::lees(spec).unwrap();
        for c in &mut alle {
            c.ui_spec = spec.clone();
        }
        alle
    }

    /// A table that makes a row per item (`each`) names a list of its fact;
    /// any other field, or a fact its article does not require, is named.
    #[test]
    fn a_table_with_each_names_a_list_of_its_fact() {
        let bron = voorinvullen_bron();
        let spec = "elements:
  - {id: T1, table: {rows: {fact: 'voorbeeld_register#2#bestuur_vastgesteld', each: bestuur}}}
  - {id: T2, table: {rows: {fact: 'voorbeeld_register#2#bestuur_vastgesteld', each: nummer}}}
  - {id: T3, table: {rows: {fact: 'voorbeeld_register#2#bestuur_vastgesteld', each: onbekend}}}
  - {id: T4, table: {rows: {fact: 'voorbeeld_register#2#geen_feit', each: bestuur}}}
  - {id: T5, table: {rows: {fact: 'voorbeeld_register#2#bestuur_vastgesteld'}}}
";
        let alle = geladen_met(bron, spec);
        let c = alle
            .iter()
            .find(|c| c.casus.id == "voorbeeld_inschrijving")
            .unwrap();
        let fout = crate::kern::tabellen_zonder_lijst(c, c.casus.speeldatum).unwrap();
        assert_eq!(fout.len(), 3, "{fout:?}");
        assert!(
            fout[0].contains("'T2'") && fout[0].contains("no list"),
            "{fout:?}"
        );
        assert!(
            fout[1].contains("'T3'") && fout[1].contains("holds no field"),
            "{fout:?}"
        );
        assert!(
            fout[2].contains("'T4'") && fout[2].contains("no fact"),
            "{fout:?}"
        );
    }

    #[test]
    fn the_form_of_a_case_from_a_source_names_what_its_ui_spec_prefills() {
        let (mut spel, casus, dag) = voorinvullen_spel(voorinvullen_bron());
        let vormen = aanvraagvorm(&mut spel, dag);
        assert_eq!(
            vormen["prefill"],
            serde_json::json!({
                "naam_opgegeven": NAAM_UIT_REGISTER,
                "bestuur": BESTUUR_UIT_REGISTER,
                "aanhef": "voorbeeld_inschrijving#4#aanhef",
                "referentie": "voorbeeld_inschrijving#4#referentie",
            })
        );
        // What the form then asks: the name from the register cell.
        let bronnen = vormen["prefill"].as_object().unwrap().clone();
        let velden = casus["voorbeeld"]["indieningen"][casus["artikel"].as_str().unwrap()]
            .as_object()
            .unwrap()
            .clone();
        let ingevuld = spel.voorinvullen(&bronnen, &velden, dag).unwrap();
        assert_eq!(ingevuld["naam_opgegeven"]["waarde"], "Vereniging Voorbeeld");
        assert_eq!(
            ingevuld["naam_opgegeven"]["herkomst"][0]["door"],
            "voorbeeld_register"
        );
    }

    /// What the UI spec has the system fill reaches the form with how it
    /// fills it, and what it hides with its name; neither is a prefill. The
    /// application holds a hidden field like any other.
    #[test]
    fn the_form_of_a_case_from_a_source_names_what_the_system_fills_and_what_it_hides() {
        let mut bron = voorinvullen_bron();
        bron.bestanden.insert(
            "ui_spec.yaml".into(),
            format!(
                "elements:
  - id: UI1
    fields:
      - {{name: naam_opgegeven, visibility: asked, fill: {{from: '{NAAM_UIT_REGISTER}'}}}}
      - {{name: nummer, visibility: shown, fill: {{by: system}}}}
      - {{name: aanhef, visibility: shown, fill: {{by: system, from: 'voorbeeld_inschrijving#4#aanhef'}}}}
      - {{name: kenmerk, visibility: hidden, fill: {{by: system, value: K-1}}}}
      - {{name: referentie, visibility: shown, fill: {{by: system, submission: requested_decision}}}}
      - {{name: afkorting, visibility: hidden}}
      - {{name: geen_veld_van_de_aanvraag, visibility: hidden, fill: {{by: system, submission: date}}}}
"
            ),
        );
        let (mut spel, casus, dag) = voorinvullen_spel(bron);
        let vormen = aanvraagvorm(&mut spel, dag);
        assert_eq!(
            vormen["prefill"],
            serde_json::json!({ "naam_opgegeven": NAAM_UIT_REGISTER })
        );
        // A name the application does not ask stays out, and so does the
        // login field: the login fills it.
        assert_eq!(
            vormen["systeem"],
            serde_json::json!({
                "aanhef": { "soort": "bron", "bron": "voorbeeld_inschrijving#4#aanhef" },
                "kenmerk": { "soort": "waarde", "waarde": "K-1" },
                "referentie": {
                    "soort": "gevraagd_besluit",
                    "waarde": "voorbeeld_inschrijving#1"
                },
            })
        );
        assert_eq!(
            vormen["verborgen"],
            serde_json::json!(["afkorting", "kenmerk"])
        );
        // The cell computes the system's source as it computes a prefill.
        let bronnen = serde_json::Map::from_iter([(
            "aanhef".to_string(),
            serde_json::json!("voorbeeld_inschrijving#4#aanhef"),
        )]);
        let velden = casus["voorbeeld"]["indieningen"][casus["artikel"].as_str().unwrap()]
            .as_object()
            .unwrap()
            .clone();
        let ingevuld = spel.voorinvullen(&bronnen, &velden, dag).unwrap();
        assert_eq!(ingevuld["aanhef"]["waarde"], "Geacht bestuur");
        // The hidden field the system fills is in what the cell records.
        let mut aanvraag = velden.clone();
        aanvraag.insert("kenmerk".into(), serde_json::json!("K-1"));
        let artikel = casus["artikel"].as_str().unwrap().to_string();
        let gram = spel
            .record(Recording::of(&artikel, &aanvraag), dag)
            .unwrap();
        assert_eq!(gram["fields"]["kenmerk"], "K-1");
    }

    /// A field the form leaves empty and the law lets be null reaches a
    /// source as null, as the scenarios pass it: "no abbreviation", not an
    /// unknown value. A field the law does not let be null stays out, and a
    /// source that reads it gives an unknown value (RFC-036).
    #[test]
    fn an_empty_field_the_law_lets_be_null_reaches_a_source_as_null() {
        let (mut spel, casus, dag) = voorinvullen_spel(voorinvullen_bron());
        let vormen = aanvraagvorm(&mut spel, dag);
        let bronnen = vormen["prefill"].as_object().unwrap().clone();
        let invoer = casus["voorbeeld"]["indieningen"][casus["artikel"].as_str().unwrap()]
            .as_object()
            .unwrap()
            .clone();
        assert!(!invoer.contains_key("afkorting"), "{invoer:?}");
        let ingevuld = spel.voorinvullen(&bronnen, &invoer, dag).unwrap();
        assert_eq!(ingevuld["aanhef"]["waarde"], "Geacht bestuur");
        assert_eq!(ingevuld["referentie"]["waarde"]["__unknown"], true);
        assert_eq!(
            ingevuld["referentie"]["waarde"]["missing"][0]["name"],
            "kenmerk"
        );
        // A value the applicant gives still counts.
        let mut met_afkorting = invoer.clone();
        met_afkorting.insert("afkorting".into(), serde_json::json!("VV"));
        let ingevuld = spel.voorinvullen(&bronnen, &met_afkorting, dag).unwrap();
        assert_eq!(
            ingevuld["aanhef"]["waarde"],
            "Geacht bestuur, met afkorting"
        );
    }

    /// The login field stays out when it is empty, even when the law lets it
    /// be absent: a source that reads it gives an unknown value, rather than
    /// answering for an applicant without a number.
    #[test]
    fn an_empty_login_field_stays_out_of_the_sources() {
        let mut bron = voorinvullen_bron();
        let pad = "regulation/nl/uitvoeringsbeleid/voorbeeld_inschrijving/2026-01-01.yaml";
        // The login field `nummer` may be absent here, and the reference of
        // article 4 reads it instead of the case's own mark.
        let mut tekst = bron.bestanden[pad].clone();
        for (was, wordt) in [
            (
                "          - name: nummer\n            type: string\n            description: Het nummer",
                "          - name: nummer\n            type: string\n            required: false\n            nullable: true\n            description: Het nummer",
            ),
            (
                "          - name: kenmerk\n            type: string\n            required: false\n        output:",
                "          - name: nummer\n            type: string\n            required: false\n            nullable: true\n        output:",
            ),
            (
                "            value: $kenmerk\n",
                "            value: $nummer\n",
            ),
            (
                "          - name: referentie\n            type: string\n        actions:",
                "          - name: referentie\n            type: string\n            nullable: true\n        actions:",
            ),
        ] {
            assert!(tekst.contains(was), "{was}");
            tekst = tekst.replace(was, wordt);
        }
        bron.bestanden.insert(pad.into(), tekst);
        let (mut spel, _, dag) = voorinvullen_spel(bron);
        let vormen = aanvraagvorm(&mut spel, dag);
        let bronnen = vormen["prefill"].as_object().unwrap().clone();
        let ingevuld = spel
            .voorinvullen(&bronnen, &serde_json::Map::new(), dag)
            .unwrap();
        // Not null, as for an applicant without a number: unknown.
        assert_eq!(
            ingevuld["referentie"]["waarde"]["missing"][0]["name"], "nummer",
            "{}",
            ingevuld["referentie"]
        );
    }

    /// The application the form submits holds an empty field the law lets
    /// be null as null, as a scenario's step does, so free play and a
    /// scenario record the same application.
    #[test]
    fn an_application_holds_an_empty_field_the_law_lets_be_null_as_null() {
        let (mut spel, casus, dag) = voorinvullen_spel(voorinvullen_bron());
        let invoer = casus["voorbeeld"]["indieningen"][casus["artikel"].as_str().unwrap()]
            .as_object()
            .unwrap()
            .clone();
        let artikel = casus["artikel"].as_str().unwrap().to_string();
        let gram =
            serde_json::to_value(spel.record(Recording::of(&artikel, &invoer), dag).unwrap())
                .unwrap();
        assert_eq!(gram["fields"]["afkorting"], serde_json::Value::Null);
        assert!(
            gram["fields"]
                .as_object()
                .unwrap()
                .contains_key("afkorting"),
            "{gram}"
        );
        assert!(
            !gram["fields"].as_object().unwrap().contains_key("kenmerk"),
            "{gram}"
        );
    }

    #[test]
    fn a_case_without_a_ui_spec_prefills_nothing() {
        let (alle, standen) = met_bronnen(gebundeld(), vec![voorbeeld()]).unwrap();
        let mut spel = crate::spel::Spel::met_bronnen(alle, standen);
        spel.kiezen("voorbeeld_subsidie").unwrap();
        let vormen = aanvraagvorm(&mut spel, "2026-10-21".parse().unwrap());
        assert_eq!(vormen["prefill"], serde_json::json!({}));
    }

    /// A UI spec whose list of elements has a name the poc does not know
    /// prefills nothing, and the source says so instead of keeping quiet.
    #[test]
    fn a_ui_spec_without_elements_is_reported_on_the_source() {
        let mut bron = voorinvullen_bron();
        bron.bestanden.insert(
            "ui_spec.yaml".into(),
            "element:\n  - {id: UI1, fields: [{name: naam_opgegeven}]}\n".into(),
        );
        let (_, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        assert!(standen[0].fout.is_none(), "{:?}", standen[0]);
        let melding = standen[0].meldingen.join("\n");
        assert!(
            melding.contains("ui_spec.yaml") && melding.contains("no `elements`"),
            "{melding}"
        );
    }

    #[test]
    fn a_source_prefills_from_a_ui_spec_per_field() {
        let mut bron = voorinvullen_bron();
        bron.bestanden.insert(
            "ui_spec.yaml".into(),
            format!(
                "elements:\n  - id: UI1\n    fields:\n      - {{name: naam_opgegeven, fill: {{from: '{NAAM_UIT_REGISTER}'}}}}\n      - {{name: kanaal, fill: {{by: system}}}}\n"
            ),
        );
        let (alle, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        assert!(standen[0].meldingen.is_empty(), "{:?}", standen[0]);
        let mut spel = crate::spel::Spel::met_bronnen(alle, standen);
        spel.kiezen("voorbeeld_inschrijving").unwrap();
        let vormen = aanvraagvorm(&mut spel, "2026-10-21".parse().unwrap());
        assert_eq!(
            vormen["prefill"]
                .as_object()
                .map(|m| m.keys().cloned().collect::<Vec<_>>()),
            Some(vec!["naam_opgegeven".to_string()])
        );
    }

    #[test]
    fn a_ui_spec_that_prefills_a_field_twice_costs_the_prefill_not_the_cases() {
        let mut bron = voorinvullen_bron();
        bron.bestanden.insert(
            "ui_spec.yaml".into(),
            "elementen:\n  - {id: UI1, prefill: {naam_opgegeven: 'a#1#x'}}\n  - {id: UI5, prefill: {naam_opgegeven: 'a#1#y'}}\n".into(),
        );
        let (alle, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        assert!(standen[0].fout.is_none(), "{:?}", standen[0]);
        let melding = standen[0].meldingen.join("\n");
        assert!(
            melding.contains("ui_spec.yaml") && melding.contains("UI5"),
            "{melding}"
        );
        let mut spel = crate::spel::Spel::met_bronnen(alle, standen);
        spel.kiezen("voorbeeld_inschrijving").unwrap();
        let vormen = aanvraagvorm(&mut spel, "2026-10-21".parse().unwrap());
        assert_eq!(vormen["prefill"], serde_json::json!({}));
    }

    /// The case names who logs in: the applicant picks a record of the fact
    /// in a cell of the case, as the cell knows it on the day, and its key
    /// goes into the field of the application.
    #[test]
    fn the_form_offers_the_records_of_the_login_fact_known_on_the_day() {
        let (alle, standen) = met_bronnen(gebundeld(), vec![voorinvullen_bron()]).unwrap();
        let mut spel = crate::spel::Spel::met_bronnen(alle, standen);
        spel.kiezen("voorbeeld_inschrijving").unwrap();
        let vormen = aanvraagvorm(&mut spel, "2026-10-21".parse().unwrap());
        let inloggen = &vormen["inloggen"];
        assert_eq!(inloggen["veld"], "nummer");
        assert_eq!(inloggen["sleutel"], "nummer");
        assert_eq!(inloggen["naam"], "naam");
        assert_eq!(
            inloggen["keuzes"],
            serde_json::json!([{
                "waarde": "00000001",
                "naam": "Vereniging Voorbeeld",
                "cel": "voorbeeld_register",
                "vastgelegd_op": "2026-02-02",
                "velden": { "nummer": "00000001", "naam": "Vereniging Voorbeeld" },
            }])
        );
        // Later the register knows the second one too.
        let later = aanvraagvorm(&mut spel, "2026-11-02".parse().unwrap());
        let keuzes = later["inloggen"]["keuzes"].as_array().unwrap();
        assert_eq!(keuzes.len(), 2);
        assert_eq!(keuzes[1]["naam"], "Vereniging Later");
        // A key recorded again offers one choice, with what was recorded last.
        let daarna = aanvraagvorm(&mut spel, "2026-11-03".parse().unwrap());
        let keuzes = daarna["inloggen"]["keuzes"].as_array().unwrap();
        let namen: Vec<&str> = keuzes.iter().map(|k| k["naam"].as_str().unwrap()).collect();
        assert_eq!(namen, ["Vereniging Later", "Vereniging Voorbeeld Hernoemd"]);
    }

    #[test]
    fn a_case_without_a_login_offers_none() {
        let (alle, standen) = met_bronnen(gebundeld(), vec![voorbeeld()]).unwrap();
        let mut spel = crate::spel::Spel::met_bronnen(alle, standen);
        spel.kiezen("voorbeeld_subsidie").unwrap();
        let vormen = aanvraagvorm(&mut spel, "2026-10-21".parse().unwrap());
        assert_eq!(vormen["inloggen"], serde_json::Value::Null);
    }

    /// A case of this crate keeps its UI spec in its own directory. In the
    /// business parking permit the applicant logs in as an authentication
    /// of the accredited service, and the form prefills the name and the
    /// address the trade register gives for the number of whoever logs in.
    #[test]
    fn a_case_of_this_crate_prefills_from_its_own_ui_spec_after_the_login() {
        let (alle, standen) = met_bronnen(gebundeld(), Vec::new()).unwrap();
        let mut spel = crate::spel::Spel::met_bronnen(alle, standen);
        let casus = spel.kiezen("bedrijfsparkeervergunning").unwrap();
        let dag = casus["speeldatum"].as_str().unwrap().parse().unwrap();
        let vormen = aanvraagvorm(&mut spel, dag);
        let inloggen = &vormen["inloggen"];
        assert_eq!(inloggen["feit"], "wet_digitale_overheid#15#AUTHENTICATIE");
        assert_eq!(inloggen["veld"], "kvk_nummer");
        let kapsalon = inloggen["keuzes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|k| k["waarde"] == "99990077")
            .unwrap();
        assert_eq!(kapsalon["cel"], "erkende_dienst_inlogmiddel");
        assert_eq!(kapsalon["velden"]["betrouwbaarheidsniveau"], "substantieel");
        let bronnen = vormen["prefill"].as_object().unwrap().clone();
        assert_eq!(
            bronnen.keys().collect::<Vec<_>>(),
            ["adres_aanvrager", "naam_aanvrager"]
        );
        for (kvk, naam, adres) in [
            (
                "99990011",
                "Bakkerij De Wilg",
                "Kerkstraat 1, 7711 AB Wilgendaal",
            ),
            (
                "99990077",
                "Kapsalon De Krul",
                "Kerkstraat 5, 7711 AB Wilgendaal",
            ),
        ] {
            let velden = serde_json::json!({ "kvk_nummer": kvk });
            let ingevuld = spel
                .voorinvullen(&bronnen, velden.as_object().unwrap(), dag)
                .unwrap();
            assert_eq!(ingevuld["naam_aanvrager"]["waarde"], naam);
            assert_eq!(ingevuld["adres_aanvrager"]["waarde"], adres);
            assert_eq!(
                ingevuld["naam_aanvrager"]["herkomst"][0]["door"],
                "kamer_van_koophandel"
            );
        }
    }

    /// Two logins on one day are no error: of that day the lowest level
    /// counts, since which login carried the application does not show.
    #[test]
    fn of_two_logins_on_the_day_of_receipt_the_lowest_level_counts() {
        // Both orders: low first catches a rule that takes the last login of
        // the day, high first one that takes the first.
        for volgorde in [["laag", "hoog"], ["hoog", "laag"]] {
            let (alle, standen) = met_bronnen(gebundeld(), Vec::new()).unwrap();
            let mut spel = crate::spel::Spel::met_bronnen(alle, standen);
            let casus = spel.kiezen("bedrijfsparkeervergunning").unwrap();
            let dag = casus["speeldatum"].as_str().unwrap().parse().unwrap();
            for niveau in volgorde {
                let velden = serde_json::json!({
                    "kvk_nummer": "99990011",
                    "pseudoniem": "ps-a71c0e",
                    "dienst": "urn:etoegang:DV:00000009999999999000:services:1",
                    "betrouwbaarheidsniveau": niveau,
                    "datum_authenticatie": casus["speeldatum"],
                });
                spel.record(
                    Recording::of(
                        "wet_digitale_overheid#15#AUTHENTICATIE",
                        velden.as_object().unwrap(),
                    )
                    .by(Some("erkende_dienst_inlogmiddel")),
                    dag,
                )
                .unwrap();
            }
            let aanvraag = casus["voorbeeld"]["indieningen"][casus["artikel"].as_str().unwrap()]
                .as_object()
                .unwrap()
                .clone();
            let artikel = casus["artikel"].as_str().unwrap();
            let gram = spel.record(Recording::of(artikel, &aanvraag), dag).unwrap();
            let besluit = spel
                .record(
                    Recording::requested(
                        Some(gram["id"].as_str().unwrap()),
                        &serde_json::Map::new(),
                    ),
                    dag,
                )
                .unwrap();
            assert_eq!(
                besluit["besluit"]["outputs"]["bedrijfsparkeervergunning_verleend"], false,
                "{volgorde:?}: {besluit}"
            );
            // Refused for the level, not on another ground.
            let id = besluit["besluit"]["id"].as_str().unwrap();
            let waarom = spel.waarom(id).unwrap().to_string();
            assert!(
                waarom.contains("betrouwbaarheidsniveau_authenticatie")
                    && waarom.contains("\"laag\""),
                "{volgorde:?}: {waarom}"
            );
        }
    }

    /// The decision asks the accredited service whether it confirmed the
    /// authorisation for this service, and the why of the decision names
    /// the cell that answered. The hair salon is authorised for another
    /// service only, so the college refuses.
    #[test]
    fn the_why_of_a_refusal_names_the_accredited_service_that_answered() {
        let (alle, standen) = met_bronnen(gebundeld(), Vec::new()).unwrap();
        let mut spel = crate::spel::Spel::met_bronnen(alle, standen);
        let casus = spel.kiezen("bedrijfsparkeervergunning").unwrap();
        let dag = casus["speeldatum"].as_str().unwrap().parse().unwrap();
        let mut aanvraag = casus["voorbeeld"]["indieningen"][casus["artikel"].as_str().unwrap()]
            .as_object()
            .unwrap()
            .clone();
        aanvraag.insert("kvk_nummer".into(), "99990077".into());
        let artikel = casus["artikel"].as_str().unwrap();
        let gram = spel.record(Recording::of(artikel, &aanvraag), dag).unwrap();
        let id = gram["id"].as_str().unwrap().to_string();
        let besluit = spel
            .record(
                Recording::requested(Some(&id), &serde_json::Map::new()),
                dag,
            )
            .unwrap();
        let id = besluit["besluit"]["id"].as_str().unwrap();
        assert_eq!(
            besluit["besluit"]["outputs"]["bedrijfsparkeervergunning_verleend"],
            false
        );
        let waarom = spel.waarom(id).unwrap().to_string();
        assert!(
            waarom.contains("erkende_dienst_inlogmiddel")
                && waarom.contains("vertegenwoordiging_bevestigd"),
            "{waarom}"
        );
    }

    #[test]
    fn a_login_on_a_field_the_form_does_not_ask_or_a_key_the_fact_does_not_hold_is_refused() {
        for (was, wat, verwacht) in [
            (
                "veld: nummer",
                "veld: elders",
                "'elders', which is no field of the application",
            ),
            (
                "sleutel: nummer",
                "sleutel: bestaat_niet",
                "holds no 'bestaat_niet'",
            ),
            (
                "naam: naam",
                "naam: bestaat_niet",
                "holds no 'bestaat_niet'",
            ),
        ] {
            let mut bron = voorinvullen_bron();
            let pad = "casussen/voorbeeld_inschrijving.yaml";
            let tekst = bron.bestanden[pad].replace(&format!("  {was}\n"), &format!("  {wat}\n"));
            bron.bestanden.insert(pad.into(), tekst);
            let (alle, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
            let mut spel = crate::spel::Spel::met_bronnen(alle, standen);
            spel.kiezen("voorbeeld_inschrijving").unwrap();
            let e = spel.vormen("2026-10-21".parse().unwrap()).unwrap_err();
            assert!(e.to_string().contains(verwacht), "{wat}: {e}");
        }
    }

    /// A field the UI spec prefills that the form of this case does not
    /// ask is no field of its form: another case of the source may ask it.
    #[test]
    fn a_field_the_form_does_not_ask_is_left_out() {
        let mut bron = voorinvullen_bron();
        bron.bestanden.insert(
            "ui_spec.yaml".into(),
            format!("elementen:\n  - prefill: {{naam_opgegeven: '{NAAM_UIT_REGISTER}', elders: 'a#1#x'}}\n"),
        );
        let (alle, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        let mut spel = crate::spel::Spel::met_bronnen(alle, standen);
        spel.kiezen("voorbeeld_inschrijving").unwrap();
        let vormen = aanvraagvorm(&mut spel, "2026-10-21".parse().unwrap());
        assert_eq!(
            vormen["prefill"],
            serde_json::json!({ "naam_opgegeven": NAAM_UIT_REGISTER })
        );
    }

    /// With `POC_BRON_NAPP` set to a local source folder or manifest (as for `just
    /// poc-chronolexografie`), every case in it loads and plays its example to
    /// a decision. Without it there is nothing to check.
    #[test]
    fn the_local_source_in_poc_bron_napp_plays() {
        let Some(dir) = std::env::var_os("POC_BRON_NAPP") else {
            return;
        };
        // A relative path counts from the repository root, as for `just`.
        let dir = repo().join(dir);
        let bron = Bron {
            naam: "napp".into(),
            versie: Some("lokaal".into()),
            bestanden: uit_map(&dir),
            ..Bron::default()
        };
        let (alle, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        let stand = &standen[0];
        assert!(stand.fout.is_none() && stand.fouten.is_empty(), "{stand:?}");
        assert!(!stand.casussen.is_empty(), "{stand:?}");
        let ids = stand.casussen.clone();
        let mut spel = crate::spel::Spel::met_bronnen(alle, standen);
        for id in ids {
            speel(&mut spel, &id);
        }
    }

    #[test]
    fn a_case_from_a_source_plays_on_its_source_alone() {
        let (alle, standen) = met_bronnen(gebundeld(), vec![voorbeeld()]).unwrap();
        let c = alle
            .iter()
            .find(|c| c.casus.id == "voorbeeld_subsidie")
            .expect("the case of the source");
        assert_eq!(c.casus.bron.as_deref(), Some("voorbeeld"));
        // The regulation, the cell and the objection from the source.
        assert_eq!(c.afleiding.regelwerken[0], "voorbeeld_bron_subsidie");
        assert!(
            c.afleiding
                .indiening("algemene_wet_bestuursrecht#7:11")
                .is_some()
        );
        assert_eq!(c.afleiding.rol, "Voorbeeldautoriteit");
        assert!(c.cell().is_ok());
        assert_eq!(
            standen,
            vec![BronStand {
                naam: "voorbeeld".into(),
                versie: Some("abc1234".into()),
                casussen: vec!["voorbeeld_subsidie".into()],
                ..BronStand::default()
            }]
        );
    }

    #[test]
    fn the_cases_of_this_crate_do_not_see_a_source() {
        let zonder = casussen(gebundeld()).unwrap();
        let (met, _) = met_bronnen(gebundeld(), vec![voorbeeld()]).unwrap();
        assert_eq!(met.len(), zonder.len() + 1);
        for (m, z) in met.iter().zip(&zonder) {
            assert_eq!(m.casus.id, z.casus.id);
            assert_eq!(m.casus.bron, None);
            assert_eq!(m.afleiding.regelwerken, z.afleiding.regelwerken);
        }
    }

    #[test]
    fn an_unavailable_source_leaves_the_other_cases_alone() {
        let weg = Bron {
            naam: "voorbeeld".into(),
            fout: Some("bron niet beschikbaar".into()),
            ..Bron::default()
        };
        let (alle, standen) = met_bronnen(gebundeld(), vec![weg]).unwrap();
        assert_eq!(alle.len(), casussen(gebundeld()).unwrap().len());
        assert_eq!(standen[0].fout.as_deref(), Some("bron niet beschikbaar"));
        assert!(standen[0].casussen.is_empty());
    }

    #[test]
    fn a_broken_file_in_a_source_names_the_file() {
        let mut bron = voorbeeld();
        let pad = "regulation/nl/uitvoeringsbeleid/voorbeeld_bron_subsidie/2026-01-01.yaml";
        bron.bestanden.insert(pad.into(), "$id: [kapot".into());
        let (alle, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        assert!(alle.iter().all(|c| c.casus.bron.is_none()));
        let fout = standen[0].fout.clone().unwrap();
        assert!(fout.contains(&format!("bron/voorbeeld/{pad}")), "{fout}");
    }

    #[test]
    fn a_dot_prefixed_sidecar_beside_a_regelwerk_is_no_version_of_it() {
        let mut bron = voorbeeld();
        let pad = "regulation/nl/uitvoeringsbeleid/voorbeeld_bron_subsidie/.enrichment-result.yaml";
        bron.bestanden.insert(pad.into(), "status: klaar\n".into());
        let (alle, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        assert_eq!(standen[0].fout, None);
        assert!(
            alle.iter()
                .any(|c| c.casus.bron.as_deref() == Some("voorbeeld"))
        );
    }

    #[test]
    fn a_case_that_does_not_load_is_named_and_the_source_plays_on() {
        let mut bron = voorbeeld();
        bron.bestanden.insert(
            "casussen/kapot.yaml".into(),
            "cel: voorbeeld_autoriteit\n".into(),
        );
        let (alle, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        // A case file that does not parse fails the source; it names the file.
        assert!(alle.iter().all(|c| c.casus.bron.is_none()));
        let fout = standen[0].fout.clone().unwrap();
        assert!(
            fout.contains("bron/voorbeeld/casussen/kapot.yaml"),
            "{fout}"
        );

        let mut bron = voorbeeld();
        let casus = bron.bestanden["casussen/voorbeeld_subsidie.yaml"].replace(
            "artikel: voorbeeld_bron_subsidie#1",
            "artikel: voorbeeld_bron_subsidie#9",
        );
        bron.bestanden.insert("casussen/ander.yaml".into(), casus);
        let (_, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        assert_eq!(standen[0].casussen, vec!["voorbeeld_subsidie".to_string()]);
        assert_eq!(standen[0].fouten.len(), 1, "{:?}", standen[0]);
        assert!(
            standen[0].fouten[0].contains("case 'ander'"),
            "{:?}",
            standen[0]
        );
    }

    /// The test regulation with the application in article 1 and the
    /// decision it asks for in article 2 (`requests`, RFC-045 §1).
    const AANVRAAG_EN_BESLUIT_APART: &str = r#"---
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.8.8/schema/v0.8.8/schema.json
$id: voorbeeld_bron_subsidie
regulatory_layer: UITVOERINGSBELEID
publication_date: '2026-01-01'
valid_from: '2026-01-01'
url: https://example.invalid/voorbeeld_bron_subsidie
name: Voorbeeldsubsidie (fictieve testbron)
competent_authority:
  name: Voorbeeldautoriteit
articles:
  - number: '1'
    text: FICTIEF. Een vereniging kan subsidie aanvragen voor een subsidiejaar.
    url: https://example.invalid/voorbeeld_bron_subsidie#1
    machine_readable:
      execution:
        produces:
          - type: AANVRAAG
            requests: voorbeeld_bron_subsidie#2
            parameters:
              - naam_partij
              - subsidiejaar
            outputs:
              - aanvraag_ontvangen
        parameters:
          - name: naam_partij
            type: string
            description: De naam van de vereniging die subsidie aanvraagt.
          - name: subsidiejaar
            type: number
            description: Het jaar waarvoor subsidie wordt gevraagd.
        output:
          - name: aanvraag_ontvangen
            type: boolean
            description: Dat de aanvraag is ontvangen.
        actions:
          - output: aanvraag_ontvangen
            value: true
  - number: '2'
    text: >-
      FICTIEF. De Voorbeeldautoriteit besluit op de aanvraag, en verleent de
      subsidie indien de vereniging geregistreerd is.
    url: https://example.invalid/voorbeeld_bron_subsidie#2
    machine_readable:
      open_terms:
        - id: partij_geregistreerd
          type: boolean
          required: true
          decided_per_case_by: de Voorbeeldautoriteit (artikel 2)
          description: Of de aanvragende vereniging geregistreerd is.
      execution:
        produces:
          - type: BESCHIKKING
            decision_type: TOEKENNING
            outputs:
              - subsidie_verleend
        parameters:
          - name: naam_partij
            type: string
            description: De naam van de vereniging die subsidie aanvraagt.
          - name: subsidiejaar
            type: number
            description: Het jaar waarvoor subsidie wordt gevraagd.
        output:
          - name: subsidie_verleend
            type: boolean
            description: Of de autoriteit de subsidie verleent.
        actions:
          - output: subsidie_verleend
            value: $partij_geregistreerd
"#;

    /// The test regulation of the source `voorbeeld`.
    const VOORBEELD_WET: &str =
        "regulation/nl/uitvoeringsbeleid/voorbeeld_bron_subsidie/2026-01-01.yaml";

    /// The source `voorbeeld` with its test regulation replaced by `wet`.
    /// Where `wet` decides on the application in article 2, the case's
    /// example findings move there: the case keys them by the article that
    /// takes the decision (`voorbeeld.besluiten`).
    fn voorbeeld_met(wet: &str) -> Bron {
        let mut bron = voorbeeld();
        bron.bestanden.insert(VOORBEELD_WET.into(), wet.into());
        if wet.contains("requests: voorbeeld_bron_subsidie#2") {
            let casus = "casussen/voorbeeld_subsidie.yaml";
            let tekst = bron.bestanden[casus].replace(
                "  besluiten:\n    voorbeeld_bron_subsidie#1:",
                "  besluiten:\n    voorbeeld_bron_subsidie#2:",
            );
            assert_ne!(tekst, bron.bestanden[casus]);
            bron.bestanden.insert(casus.into(), tekst);
            // The policy on the manner of sending hooks on the announcement
            // of the article that decides (`basis`).
            let beleid = BEKENDMAKING_BELEID;
            let tekst = bron.bestanden[beleid].replace(
                "basis: voorbeeld_bron_subsidie#1",
                "basis: voorbeeld_bron_subsidie#2",
            );
            assert_ne!(tekst, bron.bestanden[beleid]);
            bron.bestanden.insert(beleid.into(), tekst);
        }
        bron
    }

    /// Where the test source holds its policy on the day of announcement.
    const BEKENDMAKING_BELEID: &str =
        "regulation/nl/uitvoeringsbeleid/voorbeeld_bekendmaking_subsidie/2026-01-01.yaml";

    /// The day of announcement is the day the cell records the announcement
    /// (RFC-062: the kind BEKENDMAKING marks it with `act_date: true`), and the
    /// period to object runs from the day after it (Awb 6:8). The
    /// announcement is a record of its own that refers to the decision
    /// (Awb 3:40); the poc announces on the day it decides.
    #[test]
    fn the_period_runs_from_the_day_the_announcement_is_recorded() {
        let (alle, standen) = met_bronnen(gebundeld(), vec![voorbeeld()]).unwrap();
        let mut spel = crate::spel::Spel::met_bronnen(alle, standen);
        let genomen = speel_besluit_met_bekendmaking(&mut spel, "voorbeeld_subsidie");
        let (besluit, bekendmaking) = (&genomen["besluit"], &genomen["bekendmaking"]);
        assert_eq!(bekendmaking["kind"], "BEKENDMAKING");
        assert_eq!(bekendmaking["refers_to"], besluit["id"]);
        assert!(besluit["fields"].get("bekendmaking_datum").is_none());
        // The case decides on 21 October 2026.
        assert_eq!(
            bekendmaking["fields"]["bekendmaking_datum"],
            serde_json::json!("2026-10-21")
        );
        assert_eq!(
            bekendmaking["outputs"]["termijn_einddatum"],
            serde_json::json!("2026-12-02")
        );
    }

    /// The policy that chooses the way a decision is sent, which Awb 3:41
    /// leaves to the authority, may read what the submission holds through
    /// its hook on the decision: here a field in which the
    /// applicant expressly makes known that they can be reached
    /// electronically, which Awb 2:8 asks before an authority sends that way.
    /// With it the decision goes through the portal, without it on paper;
    /// the day of announcement is the day the decision is taken either way,
    /// the day it becomes accessible in the portal (Awb 2:19, under b). No
    /// code knows the field: the regulation and the policy of the test source
    /// say it all.
    #[test]
    fn the_policy_that_chooses_the_manner_of_sending_reads_the_submission() {
        let veld = "elektronisch_bereikbaar_kenbaar_gemaakt";
        let wet = voorbeeld().bestanden[VOORBEELD_WET].replace(
            "              - subsidiejaar\n",
            &format!("              - subsidiejaar\n              - {veld}\n"),
        ).replace(
            "          - name: subsidiejaar\n",
            &format!(
                "          - name: {veld}\n            type: boolean\n            required: false\n            \
                 nullable: true\n            description: Of de aanvrager uitdrukkelijk kenbaar maakt elektronisch bereikbaar te zijn.\n          \
                 - name: subsidiejaar\n"
            ),
        );
        let beleid = |bron: &Bron| {
            bron.bestanden[BEKENDMAKING_BELEID]
                .replace(
                    "      execution:\n        output:\n          - name: wijze_van_toezending",
                    &format!(
                        "      execution:\n        parameters:\n          - name: {veld}\n            type: boolean\n            \
                         required: false\n            nullable: true\n        \
                         input:\n          - name: elektronisch_toegestaan\n            type: boolean\n            \
                         source:\n              regulation: algemene_wet_bestuursrecht\n              \
                         output: elektronisch_verzenden_toegestaan\n              parameters:\n                \
                         {veld}: ${veld}\n        output:\n          - name: wijze_van_toezending"
                    ),
                )
                .replace(
                    "          - output: wijze_van_toezending\n            value: papier",
                    "          - output: wijze_van_toezending\n            value:\n              operation: IF\n              \
                     cases:\n                - when: $elektronisch_toegestaan\n                  then: portaal\n              \
                     default: papier",
                )
        };
        for (kenbaar, weg) in [(true, "portaal"), (false, "papier")] {
            let mut bron = voorbeeld();
            assert_ne!(wet, bron.bestanden[VOORBEELD_WET]);
            bron.bestanden.insert(VOORBEELD_WET.into(), wet.clone());
            let tekst = beleid(&bron);
            assert_eq!(tekst.matches(veld).count(), 3, "{tekst}");
            bron.bestanden.insert(BEKENDMAKING_BELEID.into(), tekst);
            let casus = "casussen/voorbeeld_subsidie.yaml";
            let tekst = bron.bestanden[casus].replace(
                "      subsidiejaar: 2027\n",
                &format!("      subsidiejaar: 2027\n      {veld}: {kenbaar}\n"),
            );
            assert_ne!(tekst, bron.bestanden[casus]);
            bron.bestanden.insert(casus.into(), tekst);
            let (alle, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
            assert!(standen[0].fouten.is_empty(), "{:?}", standen[0]);
            let mut spel = crate::spel::Spel::met_bronnen(alle, standen);
            let genomen = speel_besluit_met_bekendmaking(&mut spel, "voorbeeld_subsidie");
            // The hook at the stage of the decision gives the manner of
            // sending; the announcement holds its day.
            let (besluit, bekendmaking) = (&genomen["besluit"], &genomen["bekendmaking"]);
            assert_eq!(
                besluit["outputs"]["wijze_van_toezending"],
                serde_json::json!(weg),
                "{kenbaar}"
            );
            assert_eq!(
                bekendmaking["fields"]["bekendmaking_datum"],
                serde_json::json!("2026-10-21"),
                "{kenbaar}"
            );
        }
    }

    #[test]
    fn a_case_decides_on_the_article_its_application_asks_for() {
        let bron = voorbeeld_met(AANVRAAG_EN_BESLUIT_APART);
        let (alle, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        assert!(standen[0].fouten.is_empty(), "{:?}", standen[0]);
        let c = alle
            .iter()
            .find(|c| c.casus.id == "voorbeeld_subsidie")
            .unwrap();
        assert_eq!(
            (c.afleiding.article.as_str(), c.afleiding.decision.as_str()),
            ("1", "2")
        );
        let mut spel = crate::spel::Spel::met_bronnen(alle, standen);
        let outputs = speel(&mut spel, "voorbeeld_subsidie");
        assert_eq!(outputs["subsidie_verleend"], serde_json::json!(true));
    }

    #[test]
    fn the_authority_gives_what_the_decision_asks_beside_its_findings() {
        let tekst = AANVRAAG_EN_BESLUIT_APART.replace(
            "        output:\n          - name: subsidie_verleend",
            "          - name: motivering\n            type: string\n            \
             description: Waarom de autoriteit zo besluit.\n        output:\n          \
             - name: subsidie_verleend",
        );
        assert_ne!(tekst, AANVRAAG_EN_BESLUIT_APART);
        let bron = voorbeeld_met(&tekst);
        let (alle, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        assert!(standen[0].fouten.is_empty(), "{:?}", standen[0]);
        let mut spel = crate::spel::Spel::met_bronnen(alle, standen);
        let casus = spel.kiezen("voorbeeld_subsidie").unwrap();
        let dag = casus["speeldatum"].as_str().unwrap().parse().unwrap();
        let vormen = spel.vormen(dag).unwrap();
        let gevraagd: Vec<&str> =
            vormen["besluiten"][casus["besluit"].as_str().unwrap()]["bevindingen"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v["naam"].as_str().unwrap())
                .collect();
        assert_eq!(gevraagd, ["partij_geregistreerd", "motivering"]);
        let aanvraag = casus["voorbeeld"]["indieningen"][casus["artikel"].as_str().unwrap()]
            .as_object()
            .cloned()
            .unwrap();
        let artikel = casus["artikel"].as_str().unwrap();
        let gram = spel.record(Recording::of(artikel, &aanvraag), dag).unwrap();
        let gegeven =
            serde_json::json!({"partij_geregistreerd": true, "motivering": "geregistreerd"});
        let besluit = spel
            .record(
                Recording::requested(
                    Some(gram["id"].as_str().unwrap()),
                    gegeven.as_object().unwrap(),
                ),
                dag,
            )
            .unwrap();
        assert_eq!(besluit["besluit"]["fields"]["motivering"], "geregistreerd");
        assert_eq!(besluit["besluit"]["outputs"]["subsidie_verleend"], true);
    }

    #[test]
    fn an_application_that_asks_for_a_missing_article_is_named() {
        let wet = AANVRAAG_EN_BESLUIT_APART.replace(
            "requests: voorbeeld_bron_subsidie#2",
            "requests: voorbeeld_bron_subsidie#9",
        );
        let fout = fouten_met(&wet, "artikel: voorbeeld_bron_subsidie#1");
        assert!(
            fout.contains("requests the decision of 'voorbeeld_bron_subsidie#9'")
                && fout.contains("has no article 9"),
            "{fout}"
        );
    }

    /// The errors of the source `voorbeeld` with its test regulation
    /// replaced by `wet` and the case's `artikel:` line by `artikel`.
    fn fouten_met(wet: &str, artikel: &str) -> String {
        let mut bron = voorbeeld_met(wet);
        let casus = "casussen/voorbeeld_subsidie.yaml";
        let tekst = bron.bestanden[casus].replace("artikel: voorbeeld_bron_subsidie#1", artikel);
        bron.bestanden.insert(casus.into(), tekst);
        let (_, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        standen[0].fouten.join("\n")
    }

    #[test]
    fn an_application_that_asks_for_an_article_without_a_decision_is_named() {
        let wet = AANVRAAG_EN_BESLUIT_APART.replace(
            "requests: voorbeeld_bron_subsidie#2",
            "requests: voorbeeld_bron_subsidie#1",
        );
        let fout = fouten_met(&wet, "artikel: voorbeeld_bron_subsidie#1");
        assert!(
            // The regulation is below schema v0.10.0, so the engine refuses
            // it at load as main does: `requests` names an article that
            // takes no decision (RFC-045 §1).
            fout.contains(
                "article 1 requests the decision of 'voorbeeld_bron_subsidie#1', which takes \
                 no decision"
            ),
            "{fout}"
        );
    }

    #[test]
    fn a_case_on_a_missing_law_or_article_says_which() {
        let fout = fouten_met(
            AANVRAAG_EN_BESLUIT_APART,
            "artikel: voorbeeld_bron_subsidie#9",
        );
        assert!(
            fout.contains("'voorbeeld_bron_subsidie' has no article 9"),
            "{fout}"
        );
        let fout = fouten_met(AANVRAAG_EN_BESLUIT_APART, "artikel: niet_in_het_corpus#1");
        assert!(
            fout.contains("needs regelwerk 'niet_in_het_corpus', which is not in the corpus"),
            "{fout}"
        );
    }

    /// The errors of the source `voorbeeld` with `van` in its case file
    /// replaced by `naar`.
    fn fouten_met_casus(van: &str, naar: &str) -> String {
        let mut bron = voorbeeld();
        let casus = "casussen/voorbeeld_subsidie.yaml";
        let tekst = bron.bestanden[casus].replace(van, naar);
        assert_ne!(tekst, bron.bestanden[casus]);
        bron.bestanden.insert(casus.into(), tekst);
        let (_, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        standen[0].fouten.join("\n")
    }

    #[test]
    fn an_example_under_an_article_that_takes_no_part_in_the_case_is_refused() {
        let fout = fouten_met_casus(
            "  besluiten:\n    voorbeeld_bron_subsidie#1:",
            "  besluiten:\n    voorbeeld_bron_subsidie#9:",
        );
        assert!(
            fout.contains(
                "voorbeeld.besluiten names 'voorbeeld_bron_subsidie#9', which takes no decision"
            ),
            "{fout}"
        );
        let fout = fouten_met_casus(
            "  indieningen:\n    voorbeeld_bron_subsidie#1:",
            "  indieningen:\n    algemene_wet_bestuursrecht#6:5:",
        );
        assert!(
            fout.contains(
                "voorbeeld.indieningen names 'algemene_wet_bestuursrecht#6:5', which establishes \
                 no submission"
            ),
            "{fout}"
        );
    }

    #[test]
    fn who_decides_follows_from_the_article_that_takes_the_decision() {
        let wet = AANVRAAG_EN_BESLUIT_APART.replace(
            "    machine_readable:\n      open_terms:",
            "    machine_readable:\n      competent_authority:\n        name: Tweede autoriteit\n      open_terms:",
        );
        let bron = voorbeeld_met(&wet);
        let (alle, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        assert!(standen[0].fouten.is_empty(), "{:?}", standen[0]);
        let c = alle
            .iter()
            .find(|c| c.casus.id == "voorbeeld_subsidie")
            .unwrap();
        assert_eq!(c.afleiding.rol, "Tweede autoriteit");
    }

    #[test]
    fn a_source_without_the_awb_does_not_get_the_one_of_this_crate() {
        let mut bron = voorbeeld();
        bron.bestanden.retain(|pad, _| !awb().contains_key(pad));
        let (alle, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        assert!(alle.iter().all(|c| c.casus.bron.is_none()));
        assert!(standen[0].casussen.is_empty(), "{:?}", standen[0]);
    }

    #[test]
    fn a_source_runs_its_own_copy_of_an_id_of_this_crate() {
        let mut bron = voorbeeld();
        // Every version of the Awb moves to the copy's own directory.
        let versies: Vec<String> = bron
            .bestanden
            .keys()
            .filter(|p| p.starts_with("regulation/nl/wet/algemene_wet_bestuursrecht/"))
            .cloned()
            .collect();
        for pad in versies {
            let tekst = bron.bestanden.remove(&pad).unwrap();
            let kopie = pad.replace("/algemene_wet_bestuursrecht/", "/awb_kopie/");
            bron.bestanden.insert(kopie, tekst);
        }
        let casus = "casussen/voorbeeld_subsidie.yaml";
        let tekst = bron.bestanden[casus].replace(
            "regulation/nl/wet/algemene_wet_bestuursrecht",
            "regulation/nl/wet/awb_kopie",
        );
        bron.bestanden.insert(casus.into(), tekst);
        let (alle, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        assert!(alle.iter().any(|c| c.casus.id == "voorbeeld_subsidie"));
        assert!(standen[0].meldingen.is_empty(), "{:?}", standen[0]);
    }

    /// The case `voorbeeld_subsidie` of the test source with `wijzig`
    /// applied to its file: why it did not load.
    fn fout_van_voorbeeld(wijzig: impl Fn(&str) -> String) -> String {
        let mut bron = voorbeeld();
        let casus = "casussen/voorbeeld_subsidie.yaml";
        let tekst = wijzig(&bron.bestanden[casus]);
        bron.bestanden.insert(casus.into(), tekst);
        let (_, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        assert!(standen[0].casussen.is_empty(), "{:?}", standen[0]);
        standen[0].fouten.join("\n")
    }

    #[test]
    fn a_regelwerk_outside_the_corpus_of_a_case_does_not_count() {
        // The Awb is in the source, but not in the corpus of the case: the
        // case loads, and its law establishes no objection, so it has none.
        // No rule of the harness asks for one.
        let mut bron = voorbeeld();
        let casus = "casussen/voorbeeld_subsidie.yaml";
        let tekst =
            bron.bestanden[casus].replace("  - regulation/nl/wet/algemene_wet_bestuursrecht\n", "");
        assert_ne!(tekst, bron.bestanden[casus]);
        bron.bestanden.insert(casus.into(), tekst);
        let (alle, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        assert!(standen[0].fouten.is_empty(), "{:?}", standen[0]);
        let c = alle
            .iter()
            .find(|c| c.casus.id == "voorbeeld_subsidie")
            .expect("the case of the source");
        assert!(
            !c.afleiding
                .regelwerken
                .contains(&"algemene_wet_bestuursrecht".to_string())
        );
        let soorten: Vec<&str> = c
            .afleiding
            .indieningen
            .iter()
            .map(|i| i.soort.as_str())
            .collect();
        assert_eq!(soorten, ["AANVRAAG"]);
    }

    #[test]
    fn an_entry_of_the_corpus_without_a_regelwerk_is_named() {
        let fout = fout_van_voorbeeld(|t| {
            t.replace("corpus:\n", "corpus:\n  - regulation/nl/wet/bestaat_niet\n")
        });
        assert!(
            fout.contains("names 'regulation/nl/wet/bestaat_niet', which holds no regelwerk"),
            "{fout}"
        );
    }

    #[test]
    fn a_cell_of_the_source_with_a_name_of_this_crate_is_its_own() {
        let mut bron = voorbeeld();
        bron.bestanden.insert(
            "cells/obs_de_klimop/cel.yaml".into(),
            "name: Een andere school\n".into(),
        );
        let (_, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        assert!(standen[0].meldingen.is_empty(), "{:?}", standen[0]);
    }

    #[test]
    fn the_same_id_twice_in_one_source_is_an_error() {
        let mut bron = voorbeeld();
        let pad = "regulation/nl/uitvoeringsbeleid/voorbeeld_bron_subsidie/2026-01-01.yaml";
        let tekst = bron.bestanden[pad].clone();
        bron.bestanden.insert(
            "regulation/nl/uitvoeringsbeleid/tweede_kopie/2026-01-01.yaml".into(),
            tekst,
        );
        let (_, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        let fout = standen[0].fout.clone().unwrap();
        assert!(
            fout.contains("'voorbeeld_bron_subsidie' is in both"),
            "{fout}"
        );
    }

    #[test]
    fn a_case_from_a_source_with_the_id_of_a_case_before_it_is_set_aside() {
        let mut bron = voorbeeld();
        let casus = bron.bestanden["casussen/voorbeeld_subsidie.yaml"].clone();
        bron.bestanden
            .insert("casussen/vakantieverlof.yaml".into(), casus);
        let (alle, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        let verlof: Vec<_> = alle
            .iter()
            .filter(|c| c.casus.id == "vakantieverlof")
            .collect();
        assert_eq!(verlof.len(), 1);
        assert_eq!(verlof[0].casus.bron, None);
        assert!(
            standen[0].meldingen[0].contains("'vakantieverlof'"),
            "{:?}",
            standen[0]
        );
    }

    /// The bundle's error when `files` replaces the file at `van` with the
    /// file at `naar` (both under [`CORPUS`]), its text changed by `wijzig`.
    fn verplaatst(van: &str, naar: &str, wijzig: impl Fn(&str) -> String) -> String {
        let mut files = gebundeld();
        let tekst = files.remove(&format!("{CORPUS}/{van}")).unwrap();
        files.insert(format!("{CORPUS}/{naar}"), wijzig(&tekst));
        casussen(files).unwrap_err().to_string()
    }

    /// A reduction of the school, by its path under [`CORPUS`].
    const VERLOF: &str =
        "cells/obs_de_klimop/reductions/reductie_verlof_al_verleend_in_schooljaar/2026-08-01.yaml";

    #[test]
    fn a_reduction_under_regulation_is_refused() {
        let e = verplaatst(
            VERLOF,
            "regulation/nl/reducties/reductie_verlof_al_verleend_in_schooljaar/2026-08-01.yaml",
            str::to_string,
        );
        assert!(e.contains("a REDUCTIE is no regulation"), "{e}");
    }

    #[test]
    fn a_reduction_in_a_directory_not_named_by_its_id_is_refused() {
        let e = verplaatst(
            VERLOF,
            "cells/obs_de_klimop/reductions/al_verleend/2026-08-01.yaml",
            str::to_string,
        );
        assert!(e.contains("a directory named by its $id"), "{e}");
    }

    #[test]
    fn a_directory_of_reductions_holds_only_reductions() {
        let mut files = gebundeld();
        let beleid = files
            .keys()
            .find(|p| p.contains("fictief_beleid_vestiging_obs_de_klimop/"))
            .unwrap()
            .clone();
        let tekst = files[&beleid].clone();
        files.insert(
            format!(
                "{CORPUS}/cells/reductions/fictief_beleid_vestiging_obs_de_klimop/2026-08-01.yaml"
            ),
            tekst,
        );
        files.remove(&beleid);
        let e = casussen(files).unwrap_err().to_string();
        assert!(e.contains("holds only REDUCTIE"), "{e}");
    }

    #[test]
    fn a_loose_file_beside_the_reductions_of_no_cell_is_refused() {
        let mut files = gebundeld();
        files.insert(format!("{CORPUS}/cells/reductions/los.yaml"), String::new());
        let e = casussen(files).unwrap_err().to_string();
        assert!(e.contains("a file per version"), "{e}");
    }

    #[test]
    fn a_reduction_that_reads_one_of_another_cell_is_refused() {
        // A step of the school's reduction asks the Chamber's: that one would
        // read the school's chronicle, not the Chamber's.
        let e = verplaatst(VERLOF, VERLOF, |tekst| {
            tekst.replacen(
                "regulation: fictief_beleid_verleend_verlof_obs_de_klimop",
                "regulation: reductie_vestiging_in_handelsregister",
                1,
            )
        });
        assert!(
            e.contains("of the cell 'kamer_van_koophandel'")
                && e.contains("only those of its own cell"),
            "{e}"
        );
    }
    /// The test source with a second article that the deciding article
    /// reads: it hooks on every application and leaves a term with a default
    /// to the authority, whether it saw the applicant's proof of identity,
    /// which counts only for an application on paper. The application says
    /// by which channel it came in. With `ui_spec` as its UI spec.
    fn papier_bron(ui_spec: &str) -> Bron {
        let mut bron = voorbeeld();
        let pad = "regulation/nl/uitvoeringsbeleid/voorbeeld_bron_subsidie/2026-01-01.yaml";
        let wet = bron.bestanden[pad]
            .replace(
                "              - subsidiejaar\n",
                "              - subsidiejaar\n              - kanaal\n",
            )
            .replace(
                "        output:\n",
                "          - name: kanaal\n            type: string\n            required: false\n        \
                 input:\n          - name: identiteit_vastgesteld\n            type: boolean\n            \
                 source:\n              regulation: voorbeeld_bron_subsidie\n              \
                 output: identiteit_vastgesteld\n              parameters:\n                \
                 kanaal: $kanaal\n        output:\n",
            )
            .replace(
                "            value: $partij_geregistreerd\n",
                "            value:\n              operation: AND\n              conditions:\n                \
                 - $partij_geregistreerd\n                - $identiteit_vastgesteld\n",
            )
            + r"  - number: '2'
    text: >-
      FICTIEF. Bij een aanvraag op papier ziet de autoriteit het
      identiteitsbewijs van de aanvrager in.
    url: https://example.invalid/voorbeeld_bron_subsidie#2
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to:
            submission: AANVRAAG
      open_terms:
        - id: identiteit_gezien
          type: boolean
          required: false
          decided_per_case_by: de Voorbeeldautoriteit (artikel 2)
          description: Of de autoriteit het identiteitsbewijs heeft ingezien.
          default:
            actions:
              - {output: identiteit_gezien, value: false}
      execution:
        parameters:
          - name: kanaal
            type: string
            required: false
        output:
          - name: identiteit_vastgesteld
            type: boolean
            description: Of de identiteit van de aanvrager vaststaat.
        actions:
          - output: identiteit_vastgesteld
            value:
              operation: OR
              conditions:
                - operation: NOT
                  value: {operation: EQUALS, subject: $kanaal, value: papier}
                - operation: EQUALS
                  subject: $identiteit_gezien
                  value: true
";
        assert!(wet.contains("- kanaal") && wet.contains("- $identiteit_vastgesteld"));
        bron.bestanden.insert(pad.into(), wet);
        bron.bestanden.insert("ui_spec.yaml".into(), ui_spec.into());
        bron
    }

    /// A UI spec that asks `veld` on the decision while `kanaal` is `papier`.
    fn vraag_op_papier(veld: &str, kanaal: &str) -> String {
        format!(
            "elements:\n  - id: UI1\n    fields:\n      - {{name: {veld}, ask_when: {{field: {kanaal}, equals: papier}}}}\n"
        )
    }

    #[test]
    fn a_decision_asks_a_finding_on_a_condition_and_takes_it() {
        let bron = papier_bron(&vraag_op_papier("identiteit_gezien", "kanaal"));
        let (alle, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        assert!(standen[0].fout.is_none(), "{:?}", standen[0]);
        let c = alle
            .iter()
            .find(|c| c.casus.id == "voorbeeld_subsidie")
            .unwrap();
        let grond =
            crate::kern::vragen_zonder_grond(c, &c.cell().unwrap(), c.casus.speeldatum).unwrap();
        assert!(grond.is_empty(), "{grond:?}");

        let mut spel = crate::spel::Spel::met_bronnen(alle, standen);
        let casus = spel.kiezen("voorbeeld_subsidie").unwrap();
        let dag: chrono::NaiveDate = casus["speeldatum"].as_str().unwrap().parse().unwrap();
        let map = |v: serde_json::Value| v.as_object().cloned().unwrap();
        // The form of the decision asks the deciding article's own finding
        // as before, and names the other with its condition.
        let vormen = spel.vormen(dag).unwrap();
        assert_eq!(
            vormen["vraag_als"],
            serde_json::json!({ "identiteit_gezien": { "field": "kanaal", "equals": "papier" } })
        );
        let vorm = &vormen["besluiten"]["voorbeeld_bron_subsidie#1"];
        assert_eq!(vorm["bevindingen"].as_array().unwrap().len(), 1, "{vorm}");
        assert_eq!(
            vorm["op_voorwaarde"],
            serde_json::json!([{
                "naam": "identiteit_gezien",
                "type": "boolean",
                "mag_leeg": false,
                "basis": "voorbeeld_bron_subsidie#2",
                "als": { "field": "kanaal", "equals": "papier" },
            }])
        );
        // The decision on the objection does not reach the term: its form
        // does not ask it.
        for (artikel, ander) in vormen["besluiten"].as_object().unwrap() {
            if artikel != "voorbeeld_bron_subsidie#1" {
                assert_eq!(ander["op_voorwaarde"], serde_json::json!([]), "{artikel}");
            }
        }

        let aanvraag = map(serde_json::json!({
            "naam_partij": "Voorbeeldvereniging",
            "subsidiejaar": 2027,
            "kanaal": "papier",
        }));
        let gram = spel
            .record(Recording::of("voorbeeld_bron_subsidie#1", &aanvraag), dag)
            .unwrap();
        let id = gram["id"].as_str().unwrap();
        // Without the finding the term keeps its default: the engine misses
        // nothing, so the preview asks nothing more (`stil`).
        let zonder = map(serde_json::json!({ "partij_geregistreerd": true }));
        let voor = spel.voorvertoning(id, None, &zonder, dag).unwrap();
        assert_eq!(voor["stil"], serde_json::json!([]));
        assert_eq!(
            voor["voorlopig"]["besluit"]["outputs"]["subsidie_verleend"],
            serde_json::json!(false)
        );
        // The preview and the decision take the finding as given.
        let met = map(serde_json::json!({
            "partij_geregistreerd": true,
            "identiteit_gezien": true,
        }));
        let voor = spel.voorvertoning(id, None, &met, dag).unwrap();
        assert_eq!(
            voor["voorlopig"]["besluit"]["outputs"]["subsidie_verleend"],
            serde_json::json!(true),
            "{voor}"
        );
        let decision = spel
            .record(Recording::requested(Some(id), &met), dag)
            .unwrap();
        assert_eq!(
            decision["besluit"]["outputs"]["subsidie_verleend"],
            serde_json::json!(true)
        );
        assert_eq!(
            decision["besluit"]["fields"]["identiteit_gezien"],
            serde_json::json!(true)
        );
    }

    #[test]
    fn a_finding_asked_on_a_condition_the_law_gives_no_ground_for_is_named() {
        let zonder_grond = |veld: &str, kanaal: &str| {
            let spec = vraag_op_papier(veld, kanaal);
            let alle = geladen_met(papier_bron(&spec), &spec);
            let c = alle
                .iter()
                .find(|c| c.casus.id == "voorbeeld_subsidie")
                .unwrap();
            crate::kern::vragen_zonder_grond(c, &c.cell().unwrap(), c.casus.speeldatum).unwrap()
        };
        // A field no submission holds.
        let fout = zonder_grond("identiteit_gezien", "kanal");
        assert_eq!(fout.len(), 1, "{fout:?}");
        assert!(
            fout[0].contains("'identiteit_gezien'") && fout[0].contains("holds a field 'kanal'"),
            "{fout:?}"
        );
        // No finding of a decision on such a submission.
        let fout = zonder_grond("identiteit_bekeken", "kanaal");
        assert!(
            fout.len() == 1 && fout[0].contains("takes it as a finding"),
            "{fout:?}"
        );
        // A finding the form asks whatever the submission holds.
        let fout = zonder_grond("partij_geregistreerd", "kanaal");
        assert!(
            fout.len() == 1 && fout[0].contains("asks it already"),
            "{fout:?}"
        );
    }
    /// As [`papier_bron`], but the deciding article does not read the second
    /// article itself: it leaves a term open that a third article fills,
    /// which has no open term of its own and reads the second.
    fn papier_bron_via_invulling(ui_spec: &str) -> Bron {
        let mut bron = papier_bron(ui_spec);
        let pad = "regulation/nl/uitvoeringsbeleid/voorbeeld_bron_subsidie/2026-01-01.yaml";
        let wet = bron.bestanden[pad]
            .replace(
                "        input:\n          - name: identiteit_vastgesteld\n            type: boolean\n            \
                 source:\n              regulation: voorbeeld_bron_subsidie\n              \
                 output: identiteit_vastgesteld\n              parameters:\n                \
                 kanaal: $kanaal\n",
                "",
            )
            .replace(
                "      execution:\n        produces:\n",
                "        - id: identiteit_in_orde\n          type: boolean\n          required: true\n          \
                 description: Of de identiteit van de aanvrager in orde is.\n      \
                 execution:\n        produces:\n",
            )
            .replace("- $identiteit_vastgesteld\n", "- $identiteit_in_orde\n")
            + r"  - number: '3'
    text: FICTIEF. De identiteit is in orde als zij vaststaat.
    url: https://example.invalid/voorbeeld_bron_subsidie#3
    machine_readable:
      implements:
        - law: voorbeeld_bron_subsidie
          article: '1'
          open_term: identiteit_in_orde
      execution:
        parameters:
          - name: kanaal
            type: string
            required: false
        input:
          - name: identiteit_vastgesteld
            type: boolean
            source:
              output: identiteit_vastgesteld
              parameters:
                kanaal: $kanaal
        output:
          - name: identiteit_in_orde
            type: boolean
        actions:
          - output: identiteit_in_orde
            value: $identiteit_vastgesteld
";
        assert!(wet.contains("- id: identiteit_in_orde") && !wet.contains("regulation: voorbeeld"));
        bron.bestanden.insert(pad.into(), wet);
        bron
    }

    #[test]
    fn a_finding_is_asked_on_an_article_read_by_one_that_fills_a_term_of_the_decision() {
        let bron = papier_bron_via_invulling(&vraag_op_papier("identiteit_gezien", "kanaal"));
        let (alle, standen) = met_bronnen(gebundeld(), vec![bron]).unwrap();
        assert!(standen[0].fout.is_none(), "{:?}", standen[0]);
        let c = alle
            .iter()
            .find(|c| c.casus.id == "voorbeeld_subsidie")
            .unwrap();
        let grond =
            crate::kern::vragen_zonder_grond(c, &c.cell().unwrap(), c.casus.speeldatum).unwrap();
        assert!(grond.is_empty(), "{grond:?}");

        let mut spel = crate::spel::Spel::met_bronnen(alle, standen);
        let casus = spel.kiezen("voorbeeld_subsidie").unwrap();
        let dag: chrono::NaiveDate = casus["speeldatum"].as_str().unwrap().parse().unwrap();
        let map = |v: serde_json::Value| v.as_object().cloned().unwrap();
        let vormen = spel.vormen(dag).unwrap();
        let vorm = &vormen["besluiten"]["voorbeeld_bron_subsidie#1"];
        assert_eq!(
            vorm["op_voorwaarde"][0]["naam"], "identiteit_gezien",
            "{vorm}"
        );
        assert_eq!(
            vorm["op_voorwaarde"][0]["basis"],
            "voorbeeld_bron_subsidie#2"
        );

        // The decision takes it, and comes out otherwise with it.
        let aanvraag = map(serde_json::json!({
            "naam_partij": "Voorbeeldvereniging",
            "subsidiejaar": 2027,
            "kanaal": "papier",
        }));
        let gram = spel
            .record(Recording::of("voorbeeld_bron_subsidie#1", &aanvraag), dag)
            .unwrap();
        let id = gram["id"].as_str().unwrap();
        let verleend = |spel: &mut crate::spel::Spel, gezien: Option<bool>| {
            let mut b = map(serde_json::json!({ "partij_geregistreerd": true }));
            if let Some(gezien) = gezien {
                b.insert("identiteit_gezien".into(), gezien.into());
            }
            let voor = spel.voorvertoning(id, None, &b, dag).unwrap();
            voor["voorlopig"]["besluit"]["outputs"]["subsidie_verleend"].clone()
        };
        assert_eq!(verleend(&mut spel, None), serde_json::json!(false));
        assert_eq!(verleend(&mut spel, Some(true)), serde_json::json!(true));
        let met = map(serde_json::json!({
            "partij_geregistreerd": true,
            "identiteit_gezien": true,
        }));
        let decision = spel
            .record(Recording::requested(Some(id), &met), dag)
            .unwrap();
        assert_eq!(
            decision["besluit"]["outputs"]["subsidie_verleend"],
            serde_json::json!(true)
        );
    }
}
