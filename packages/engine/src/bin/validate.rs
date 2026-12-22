use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process;

use regelrecht_engine::article::{ArticleBasedLaw, LawLoad};
use regelrecht_engine::schema::{detect_version, load_schemas, validation_errors};

/// A file that parsed, kept for the whole run so the type check can consult
/// the other laws of the set (rule N5).
struct Parsed {
    path: PathBuf,
    law: ArticleBasedLaw,
}

/// The version of each law the type check consults for cross-law rules: the
/// one with the latest `valid_from`, as the engine would select for a date
/// after every version. A law given twice with the same `valid_from` keeps
/// the first.
fn latest_by_id(parsed: &[Parsed]) -> HashMap<&str, &ArticleBasedLaw> {
    let laws: Vec<&ArticleBasedLaw> = parsed.iter().map(|p| &p.law).collect();
    latest_by_id_of(&laws)
}

/// [`latest_by_id`] over laws.
fn latest_by_id_of<'l>(laws: &[&'l ArticleBasedLaw]) -> HashMap<&'l str, &'l ArticleBasedLaw> {
    let mut latest: HashMap<&str, &ArticleBasedLaw> = HashMap::new();
    for law in laws.iter().copied() {
        match latest.get(law.id.as_str()) {
            Some(existing) if existing.valid_from >= law.valid_from => {}
            _ => {
                latest.insert(law.id.as_str(), law);
            }
        }
    }
    latest
}

/// The repository root, two levels above this crate.
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The directories whose regelwerken run together with the one at `path`,
/// relative to `root`: the set a service loads with it, and so the set its
/// names of acts are held against. A scenario set (`constructs/<set>`) loads
/// only its own `regulation/`; the PoC loads its own regulation, its cases
/// and the corpus; every other tree is a set of its own. `None` for a path
/// in none of these trees.
fn set_of(path: &Path, root: &Path) -> Option<Vec<PathBuf>> {
    let canonical = path.canonicalize().ok()?;
    let relative = canonical.strip_prefix(root.canonicalize().ok()?).ok()?;
    let parts: Vec<&str> = relative.iter().filter_map(|p| p.to_str()).collect();
    if let Some(at) = parts.iter().position(|p| *p == "constructs") {
        let set: PathBuf = parts.get(..at + 2)?.iter().collect();
        return Some(vec![root.join(set).join("regulation")]);
    }
    if parts.starts_with(&["packages", "poc-chronolexografie", "corpus"]) {
        let corpus = root.join("packages/poc-chronolexografie/corpus");
        let mut dirs = vec![corpus.join("regulation"), root.join("corpus/regulation")];
        let cases = std::fs::read_dir(corpus.join("casussen")).ok()?;
        dirs.extend(cases.filter_map(|e| Some(e.ok()?.path().join("regulation"))));
        return Some(dirs);
    }
    let trees = [
        "corpus/demo/regulation",
        "corpus/regulation",
        "packages/cel/bdd/fixtures/regulation",
        "bdd/conformance/fixtures/regulation",
        "bdd/external-corpus-example/regulation",
    ];
    trees
        .iter()
        .find(|tree| relative.starts_with(tree))
        .map(|tree| vec![root.join(tree)])
}

/// Every regelwerk under `dir`: the `.yaml` files, without dot-prefixed
/// sidecars and without the reductions and identities of cells.
fn yaml_files(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            yaml_files(&path, found);
        } else if name.ends_with(".yaml") {
            found.push(path);
        }
    }
}

/// The names of acts the files in `parsed` refer to that the set each runs
/// in does not declare (RFC-062). The set is read from disk whole, so a run
/// on a few files holds them against every regelwerk they run with; only
/// errors in the regelwerken of the given files are reported, for the
/// version of each that runs last.
fn act_name_errors(parsed: &[Parsed]) -> Vec<String> {
    let root = repo_root();
    let mut sets: Vec<Vec<PathBuf>> = Vec::new();
    for entry in parsed {
        if let Some(set) = set_of(&entry.path, &root)
            && !sets.contains(&set)
        {
            sets.push(set);
        }
    }
    let given: std::collections::HashSet<&str> = parsed.iter().map(|p| p.law.id.as_str()).collect();
    let mut errors = Vec::new();
    for set in sets {
        let mut files = Vec::new();
        for dir in &set {
            yaml_files(dir, &mut files);
        }
        let laws: Vec<ArticleBasedLaw> = files
            .iter()
            .filter_map(|f| ArticleBasedLaw::from_yaml_file(f).ok())
            .filter(|law| !law.id.is_empty())
            .collect();
        let refs: Vec<&ArticleBasedLaw> = laws.iter().collect();
        let in_force: Vec<&ArticleBasedLaw> = latest_by_id_of(&refs).into_values().collect();
        for error in regelrecht_engine::act_name_errors(&in_force) {
            if given.contains(error.law_id.as_str()) {
                errors.push(error.to_string());
            }
        }
    }
    errors.sort();
    errors.dedup();
    errors
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.is_empty() {
        eprintln!("Usage: validate <file1.yaml> [file2.yaml ...]");
        process::exit(1);
    }

    let schemas = match load_schemas() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("FATAL: {e}");
            process::exit(2);
        }
    };
    let mut failed = false;

    // Step 1: serde deserialization check (catches type/structure errors).
    // Every file is parsed before any is checked, so the type check can hold
    // a law against the laws it references when those are in the same set.
    let mut parsed: Vec<Parsed> = Vec::new();
    for arg in &args {
        let path = Path::new(arg);
        match ArticleBasedLaw::from_yaml_file(path) {
            Ok(law) => parsed.push(Parsed {
                path: path.to_path_buf(),
                law,
            }),
            Err(e) => {
                eprintln!("FAIL: {}: serde: {e}", path.display());
                failed = true;
            }
        }
    }
    let latest = latest_by_id(&parsed);
    let lookup = |id: &str| latest.get(id).copied();

    for entry in &parsed {
        let path = entry.path.as_path();
        let law = &entry.law;

        // Step 2: JSON Schema validation
        let content = match std::fs::read_to_string(path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("FAIL: {}: read: {e}", path.display());
                failed = true;
                continue;
            }
        };

        let value: serde_json::Value = match serde_yaml_ng::from_str(&content) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("FAIL: {}: yaml parse: {e}", path.display());
                failed = true;
                continue;
            }
        };

        let version = detect_version(&value);
        let schema_ok = match version {
            Some(ver) => {
                let schema = &schemas[ver];
                match validation_errors(schema, &value) {
                    Ok(errors) if errors.is_empty() => {
                        eprintln!("OK: {} (schema {ver})", path.display());
                        true
                    }
                    Ok(errors) => {
                        eprintln!("FAIL: {}: schema ({ver})", path.display());
                        for error in &errors {
                            eprintln!("  - {error}");
                        }
                        failed = true;
                        false
                    }
                    Err(e) => {
                        eprintln!(
                            "FAIL: {}: could not compile schema {ver}: {e}",
                            path.display()
                        );
                        failed = true;
                        false
                    }
                }
            }
            None => {
                // Check if $schema field exists but version is unrecognized
                if value.get("$schema").is_some() {
                    eprintln!("FAIL: {}: unrecognized $schema version", path.display());
                } else {
                    eprintln!("FAIL: {}: missing $schema field", path.display());
                }
                failed = true;
                false
            }
        };

        // Step 3: static type check (RFC-036 nullability, RFC-037 and
        // RFC-055 typing, units included), only when the schema validated, so
        // its findings aren't interleaved with (and possibly artefacts of) a
        // schema error. A finding that refuses the law is a FAIL: a rule
        // that fires on a correct law is a bug in the rule, and the corpus is
        // kept typed by this gate. A finding that only warns (rules U2 and
        // P2 of RFC-055) is a WARN.
        if !schema_ok {
            continue;
        }
        for finding in regelrecht_engine::typecheck::check_law(law, &lookup) {
            let kind = if finding.refuses() { "FAIL" } else { "WARN" };
            eprintln!(
                "{kind}: {}: typecheck: article {} {}: [{}] {}",
                path.display(),
                finding.article,
                finding.location,
                finding.rule,
                finding.message
            );
            if finding.refuses() {
                failed = true;
            }
        }
    }

    // Step 5: names of acts the set does not declare, or declares twice
    // (RFC-062). A FAIL: a hook on a misspelt kind fires on nothing.
    for error in act_name_errors(&parsed) {
        eprintln!("FAIL: act names: {error}");
        failed = true;
    }

    // Step 4: couplings between hooks and their hosts in the set that
    // cannot work as written, hosts (RFC-058) the hook never reaches, and
    // fillings that ask for a parameter their host does not hand on. A
    // WARN: the regulation still runs, and a host may be outside the set.
    let laws: Vec<&ArticleBasedLaw> = latest.values().copied().collect();
    let mut warnings = regelrecht_engine::hook_coupling_warnings(&laws);
    warnings.sort();
    for warning in warnings {
        eprintln!("WARN: hook coupling: {warning}");
    }

    if failed {
        process::exit(1);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn parsed(id: &str, valid_from: &str, marker: &str) -> Parsed {
        let yaml = format!(
            "$id: {id}\nregulatory_layer: WET\npublication_date: '2025-01-01'\nvalid_from: '{valid_from}'\nname: {marker}\narticles: []\n"
        );
        Parsed {
            path: PathBuf::from(format!("{id}-{marker}.yaml")),
            law: ArticleBasedLaw::from_yaml_str(&yaml).unwrap(),
        }
    }

    #[test]
    fn latest_by_id_selects_the_latest_valid_from_and_keeps_the_first_on_a_tie() {
        let set = vec![
            parsed("wet", "2024-01-01", "oud"),
            parsed("wet", "2025-01-01", "eerste"),
            parsed("wet", "2025-01-01", "tweede"),
            parsed("andere", "2023-01-01", "enige"),
        ];
        let latest = latest_by_id(&set);
        assert_eq!(latest["wet"].name.as_deref(), Some("eerste"));
        assert_eq!(latest["andere"].name.as_deref(), Some("enige"));
    }
}
