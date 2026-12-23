//! The corpus stays typed: the static type check (RFC-036 nullability,
//! RFC-037 and RFC-055 typing) finds nothing in `corpus/regulation`, in the
//! demo corpus `corpus/demo/regulation`, in the corpus of the
//! chronolexografie PoC with its reductions, or in the corpora under
//! `corpus-poc/`, each also with every one of its variants active.
//!
//! A finding that refuses a law fails the test. So does one that only warns
//! (RFC-055, rules U2 and P2), unless it is one of the warnings listed as
//! known ([`KNOWN_IN_REGULATION`], [`KNOWN_IN_DEMO`]), so a corpus gains no
//! new one while the known ones wait for their author. A refusal by a load
//! rule ([`load_refusals`]) fails it as well.
//!
//! Every law of a corpus is loaded first, so the cross-law rule (N5) is held
//! against the version of each referenced law the engine would select, then
//! every law is checked. A finding here means either a law that has to be
//! annotated or guarded, or a rule that fires on a correct law; the message
//! names the law, the article, the place and the rule, so the reader can tell
//! which.

// Allowed crate-wide: test helpers outside a `#[test]` fn may unwrap, expect and
// panic too, because that is how a failing fixture reports itself.
// `allow-*-in-tests` in clippy.toml only reaches `#[test]` fns.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use regelrecht_engine::article::{ArticleBasedLaw, LawLoad};
use regelrecht_engine::load_refusals;
use regelrecht_engine::typecheck::{Finding, check_law};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every law file under `dirs`. Dot-prefixed sidecars are not laws, and
/// neither is the identity of a cell (`cel.yaml`).
fn law_files(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let files: Vec<PathBuf> = dirs
        .iter()
        .flat_map(|dir| WalkDir::new(dir).into_iter().filter_map(Result::ok))
        .map(|entry| entry.into_path())
        .filter(|path| {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            path.is_file()
                && name.ends_with(".yaml")
                && !name.starts_with('.')
                && name != "cel.yaml"
        })
        .collect();
    assert!(!files.is_empty(), "no laws under {dirs:?}");
    files
}

/// The law files, parsed.
fn load_laws(files: Vec<PathBuf>) -> Vec<(PathBuf, ArticleBasedLaw)> {
    files
        .into_iter()
        .map(|path| {
            let law = ArticleBasedLaw::from_yaml_file(&path)
                .unwrap_or_else(|e| panic!("{} does not parse: {e}", path.display()));
            (path, law)
        })
        .collect()
}

/// The warnings in `corpus/regulation` that wait for a decision of the
/// author of the rulework, each by the file, article, place and rule a
/// finding starts with. There are none.
const KNOWN_IN_REGULATION: &[&str] = &[];

/// The warnings in the demo corpus that wait for a decision, as
/// [`KNOWN_IN_REGULATION`] lists them for `corpus/regulation`.
///
/// Rule P2 warns and never refuses: these outputs end in a division with no
/// rounding after it. Whether the legal text prescribes one there is for the
/// author of the rulework, so they stay listed until someone decides.
///
/// - Omgevingswet, werkgebonden personenmobiliteit, article 18.14: the two
///   emissions per kilometre, grams over kilometres.
/// - Wet inkomstenbelasting 2001, article 2.1: `bedrijfsinkomen` and
///   `maandelijks_inkomen`, a yearly amount over twelve.
const KNOWN_IN_DEMO: &[&str] = &[
    "corpus/demo/regulation/nl/omgevingswet/werkgebonden_personenmobiliteit/gegevens/\
     RVO-2024-07-01.yaml: omgevingswet/werkgebonden_personenmobiliteit/gegevens article 18.14 \
     output 'emissie_per_reizigerskilometer_woon_werk': [P2]",
    "corpus/demo/regulation/nl/omgevingswet/werkgebonden_personenmobiliteit/gegevens/\
     RVO-2024-07-01.yaml: omgevingswet/werkgebonden_personenmobiliteit/gegevens article 18.14 \
     output 'emissie_per_reizigerskilometer_zakelijk': [P2]",
    "corpus/demo/regulation/nl/wet_inkomstenbelasting/BELASTINGDIENST-2001-01-01.yaml: \
     wet_inkomstenbelasting article 2.1 output 'bedrijfsinkomen': [P2]",
    "corpus/demo/regulation/nl/wet_inkomstenbelasting/BELASTINGDIENST-2001-01-01.yaml: \
     wet_inkomstenbelasting article 2.1 output 'maandelijks_inkomen': [P2]",
];

/// The findings over the corpus in `dirs`, as [`findings_in`] reports them.
fn findings_over(dirs: &[PathBuf], known: &[&str]) -> Vec<String> {
    findings_in(law_files(dirs), known)
}

/// The findings over the laws in `files`, loaded together, each prefixed with
/// the file it came from. A warning is left out when it is one of `known`; a
/// finding that refuses the law never is.
fn findings_in(files: Vec<PathBuf>, known: &[&str]) -> Vec<String> {
    let laws = load_laws(files);
    // The version the engine selects for a date after every version: the
    // latest `valid_from`.
    let mut latest: HashMap<&str, &ArticleBasedLaw> = HashMap::new();
    for (_, law) in &laws {
        match latest.get(law.id.as_str()) {
            Some(existing) if existing.valid_from >= law.valid_from => {}
            _ => {
                latest.insert(law.id.as_str(), law);
            }
        }
    }
    let lookup = |id: &str| latest.get(id).copied();
    let mut report = Vec::new();
    for (path, law) in &laws {
        report.extend(
            load_refusals(law)
                .iter()
                .map(|refusal| format!("{}: {refusal}", path.display())),
        );
        for finding in check_law(law, &lookup) {
            let line = format_finding(path, &finding);
            let is_known = known.iter().any(|start| line.starts_with(start));
            if finding.refuses() || !is_known {
                report.push(line);
            }
        }
    }
    report
}

fn format_finding(path: &Path, finding: &Finding) -> String {
    let relative = path
        .strip_prefix(repo_root())
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| path.display().to_string());
    format!("{relative}: {finding}")
}

/// The corpus of the chronolexografie PoC: its shared regulation, the own
/// regulation of each case and the cells with their reductions. The case
/// files beside those are no laws.
fn chrono_dirs() -> Vec<PathBuf> {
    let corpus = repo_root().join("packages/poc-chronolexografie/corpus");
    let mut dirs = vec![corpus.join("regulation"), corpus.join("cells")];
    for casus in std::fs::read_dir(corpus.join("casussen")).unwrap() {
        let own = casus.unwrap().path().join("regulation");
        if own.is_dir() {
            dirs.push(own);
        }
    }
    dirs
}

/// The PoCs under `corpus-poc/` that keep a corpus, each by its directory.
/// Sorted, so the report reads the same on every run.
fn poc_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(repo_root().join("corpus-poc"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|poc| poc.join("corpus/regulation").is_dir())
        .collect();
    dirs.sort();
    dirs
}

/// The variants of a PoC that carry laws, each by its directory.
fn variant_dirs(poc: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(poc.join("varianten")) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .map(|entry| entry.unwrap().path())
        .filter(|variant| variant.join("corpus/regulation").is_dir())
        .collect();
    dirs.sort();
    dirs
}

/// The laws a PoC runs on with `variant` active: the base corpus, where a
/// file of the variant replaces the base file at the same path and a file
/// the base lacks comes on top. That is how the PoC frontends build the set
/// (`varianten/<id>/<path>` belongs to `<path>`), so a variant is checked
/// against the laws it is loaded with and not on its own.
fn variant_files(poc: &Path, variant: &Path) -> Vec<PathBuf> {
    let base = poc.join("corpus/regulation");
    let overlay = variant.join("corpus/regulation");
    let own = law_files(std::slice::from_ref(&overlay));
    let replaced: Vec<PathBuf> = own
        .iter()
        .map(|path| base.join(path.strip_prefix(&overlay).unwrap()))
        .collect();
    law_files(&[base])
        .into_iter()
        .filter(|path| !replaced.contains(path))
        .chain(own)
        .collect()
}

#[test]
fn corpus_poc_has_no_type_findings() {
    let pocs = poc_dirs();
    assert!(!pocs.is_empty(), "no PoC with a corpus under corpus-poc/");
    let mut findings = Vec::new();
    let mut variants = 0;
    // The napp PoC keeps its laws in `law/` and has no variants.
    findings.extend(findings_over(
        &[repo_root().join("corpus-poc/napp/law")],
        &[],
    ));
    for poc in &pocs {
        findings.extend(findings_over(&[poc.join("corpus/regulation")], &[]));
        for variant in variant_dirs(poc) {
            variants += 1;
            findings.extend(findings_in(variant_files(poc, &variant), &[]));
        }
    }
    assert!(variants > 0, "no variant with laws under corpus-poc/");
    findings.sort();
    findings.dedup();
    assert!(
        findings.is_empty(),
        "{} type finding(s) in the corpora of corpus-poc:\n{}",
        findings.len(),
        findings.join("\n")
    );
}

#[test]
fn corpus_chronolexografie_has_no_type_findings() {
    let findings = findings_over(&chrono_dirs(), &[]);
    assert!(
        findings.is_empty(),
        "{} type finding(s) in the corpus of chronolexografie:\n{}",
        findings.len(),
        findings.join("\n")
    );
}

#[test]
fn corpus_regulation_has_no_type_findings() {
    let findings = findings_over(
        &[repo_root().join("corpus/regulation")],
        KNOWN_IN_REGULATION,
    );
    assert!(
        findings.is_empty(),
        "{} type finding(s) in corpus/regulation:\n{}",
        findings.len(),
        findings.join("\n")
    );
}

#[test]
fn corpus_demo_has_no_type_findings() {
    let findings = findings_over(&[repo_root().join("corpus/demo/regulation")], KNOWN_IN_DEMO);
    assert!(
        findings.is_empty(),
        "{} type finding(s) in corpus/demo/regulation:\n{}",
        findings.len(),
        findings.join("\n")
    );
}
