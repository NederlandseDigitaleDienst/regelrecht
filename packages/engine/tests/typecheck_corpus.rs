//! The corpus stays typed: the static type check (RFC-036 nullability,
//! RFC-037 and RFC-055 typing) finds nothing in `corpus/regulation`, in the
//! demo corpus `corpus/demo/regulation`, or in the corpus of the
//! chronolexografie PoC with its reductions.
//!
//! A finding that refuses a law fails the test. So does one that only warns
//! (RFC-055, rules U2 and P2), unless it is one of the warnings listed as
//! known ([`KNOWN_IN_REGULATION`], [`KNOWN_IN_DEMO`]), so a corpus gains no
//! new one while the known ones wait for their author.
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
use regelrecht_engine::typecheck::{Finding, check_law};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every law file of a corpus in `dirs`, parsed. Dot-prefixed sidecars are
/// not laws, and neither is the identity of a cell (`cel.yaml`).
fn load_corpus(dirs: &[PathBuf]) -> Vec<(PathBuf, ArticleBasedLaw)> {
    let mut laws = Vec::new();
    for entry in dirs
        .iter()
        .flat_map(|dir| WalkDir::new(dir).into_iter().filter_map(Result::ok))
    {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !path.is_file()
            || !name.ends_with(".yaml")
            || name.starts_with('.')
            || name == "cel.yaml"
        {
            continue;
        }
        let law = ArticleBasedLaw::from_yaml_file(path)
            .unwrap_or_else(|e| panic!("{} does not parse: {e}", path.display()));
        laws.push((path.to_path_buf(), law));
    }
    assert!(!laws.is_empty(), "no laws under {dirs:?}");
    laws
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

/// The findings over a corpus, each prefixed with the file it came from.
/// A warning is left out when it is one of `known`; a finding that refuses
/// the law never is.
fn findings_over(dirs: &[PathBuf], known: &[&str]) -> Vec<String> {
    let laws = load_corpus(dirs);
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
