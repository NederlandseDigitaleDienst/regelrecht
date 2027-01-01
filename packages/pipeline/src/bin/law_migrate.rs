//! Move regelwerken to schema v0.10.0 (`just migrate-schema`).
//!
//! No database, no git, no model, no shell: it reads YAML, converts what has
//! one meaning on the new schema, and reports the rest. See
//! `regelrecht_pipeline::law_migrate` for the rules.
//!
//! ```text
//! law-migrate [--write] [--with-blockers] [--set <dir>]... <file or directory>...
//! ```
//!
//! Without `--write` nothing is touched and the report is the whole output.
//! `--write` writes the files that came out clean; with `--with-blockers`
//! also those a human still has to finish, but not one that needs another run,
//! such as one that misses a name from the set: written down, it is on v0.10.0
//! and a next run converts nothing in it. `--set` names a directory of
//! regelwerken that declare the kinds of act the files use, such as the Awb;
//! they are read and never written.
//!
//! The exit code is 1 when a file has a blocker, does not validate or cannot
//! be read, so the run can gate a step, and 2 on a usage error.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::DirEntry;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use regelrecht_pipeline::law_migrate::{self, Declared, Migration, Needs};

const USAGE: &str = "usage: law-migrate [--write] [--with-blockers] [--set <dir>]... \
                     <file or directory>...";

#[derive(Default)]
struct Options {
    write: bool,
    with_blockers: bool,
    sets: Vec<PathBuf>,
    paths: Vec<PathBuf>,
}

impl Options {
    /// The options in `args`; `None` when help is asked for.
    fn parse(mut args: impl Iterator<Item = String>) -> Result<Option<Self>, String> {
        let mut options = Self::default();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--write" => options.write = true,
                "--with-blockers" => options.with_blockers = true,
                "--set" => {
                    let dir = args.next().ok_or("--set needs a directory")?;
                    options.sets.push(PathBuf::from(dir));
                }
                "--help" | "-h" => return Ok(None),
                other if other.starts_with('-') => return Err(format!("unknown option: {other}")),
                other => options.paths.push(PathBuf::from(other)),
            }
        }
        if options.paths.is_empty() {
            return Err("no file or directory given".to_string());
        }
        if options.with_blockers && !options.write {
            return Err("--with-blockers says what --write writes; give both".to_string());
        }
        Ok(Some(options))
    }
}

/// A regelwerk that was read, and where.
struct Input {
    path: PathBuf,
    yaml: String,
}

fn main() -> ExitCode {
    let options = match Options::parse(std::env::args().skip(1)) {
        Ok(Some(options)) => options,
        Ok(None) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(why) => {
            eprintln!("{why}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let summary = run(&options);
    print!("{summary}");
    if summary.is_clean() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn run(options: &Options) -> Summary {
    let mut summary = Summary::default();
    let mut found = Found::default();
    for path in &options.paths {
        found.read(path);
    }
    let mut around = Found::default();
    for dir in &options.sets {
        around.read(dir);
    }
    summary.skipped = found.skipped;
    let mut inputs = found.inputs;
    inputs.sort_by(|a, b| a.path.cmp(&b.path));
    inputs.dedup_by(|a, b| a.path == b.path);

    let mut declared = Declared::default();
    for input in &inputs {
        // What cannot be read here is reported when it is migrated.
        declared.add(&input.yaml).unwrap_or_default();
    }
    for input in &around.inputs {
        if let Err(why) = declared.add(&input.yaml) {
            around
                .failures
                .push(format!("{}\n  cannot read: {why}", input.path.display()));
        }
    }
    for why in found.failures.iter().chain(&around.failures) {
        println!("\n=== {why}");
        summary.unreadable += 1;
    }
    for input in &inputs {
        migrate_one(options, input, &declared, &mut summary);
    }
    summary
}

fn migrate_one(options: &Options, input: &Input, declared: &Declared, summary: &mut Summary) {
    let outcome = law_migrate::migrate(&input.yaml, declared).and_then(|result| {
        let changed = result.yaml != input.yaml;
        let needs_a_rerun = result.blockers.iter().any(|b| b.rerun);
        let finished = result.is_clean() || (options.with_blockers && !needs_a_rerun);
        let written = options.write && changed && finished;
        if written {
            replace_file(&input.path, &result.yaml).map_err(|e| format!("cannot write: {e}"))?;
        }
        Ok((result, changed, written))
    });
    match outcome {
        Ok((result, changed, written)) => {
            report(&input.path, &result, changed, written);
            summary.count(&result, changed, written);
        }
        Err(why) => {
            println!("\n=== {}\n  cannot migrate: {why}", input.path.display());
            summary.unreadable += 1;
        }
    }
}

/// Put `text` in the place of the file at `path` in one step, so an
/// interrupted run leaves no half regelwerk. A link keeps pointing at it.
fn replace_file(path: &Path, text: &str) -> std::io::Result<()> {
    let path = path.canonicalize()?;
    let directory = path.parent().unwrap_or(Path::new("."));
    let mut new = tempfile::NamedTempFile::new_in(directory)?;
    new.write_all(text.as_bytes())?;
    new.as_file()
        .set_permissions(std::fs::metadata(&path)?.permissions())?;
    new.persist(&path)?;
    Ok(())
}

/// What the paths on the command line hold.
#[derive(Default)]
struct Found {
    inputs: Vec<Input>,
    /// How many YAML files in a directory were no regelwerk.
    skipped: usize,
    /// What could not be read, each with why.
    failures: Vec<String>,
}

impl Found {
    /// Read the file `path`, or every regelwerk in the directory `path`.
    fn read(&mut self, path: &Path) {
        if !path.is_dir() {
            self.read_file(path, true);
            return;
        }
        match std::fs::read_dir(path) {
            Ok(entries) => entries.for_each(|entry| match entry {
                Ok(entry) => self.read_entry(&entry),
                Err(e) => self.fail(path, &e),
            }),
            Err(e) => self.fail(path, &e),
        }
    }

    fn read_entry(&mut self, entry: &DirEntry) {
        let path = entry.path();
        // Files with a leading dot are metadata beside a regelwerk.
        if entry.file_name().to_string_lossy().starts_with('.') {
            return;
        }
        // A linked directory may lead back up, so links are not followed.
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => self.read(&path),
            Ok(_) => {
                let extension = path.extension().and_then(OsStr::to_str);
                if matches!(extension, Some("yaml" | "yml")) {
                    self.read_file(&path, false);
                }
            }
            Err(e) => self.fail(&path, &e),
        }
    }

    /// Read one file; `named` is one the user gave by name, which counts as a
    /// regelwerk whatever is in it.
    fn read_file(&mut self, path: &Path, named: bool) {
        match std::fs::read_to_string(path) {
            Ok(yaml) if named || is_regelwerk(&yaml) => self.inputs.push(Input {
                path: path.to_path_buf(),
                yaml,
            }),
            Ok(_) => self.skipped += 1,
            Err(e) => self.fail(path, &e),
        }
    }

    fn fail(&mut self, path: &Path, why: &std::io::Error) {
        self.failures
            .push(format!("{}\n  cannot read: {why}", path.display()));
    }
}

/// Whether `yaml` looks like a regelwerk: its `$id` and its articles stand at
/// the top level. A directory may hold data and notes as well.
fn is_regelwerk(yaml: &str) -> bool {
    let has = |key: &str| {
        yaml.lines()
            .any(|line| line.trim_start_matches(['"', '\'']).starts_with(key))
    };
    has("$id") && has("articles")
}

fn report(path: &Path, result: &Migration, changed: bool, written: bool) {
    // Hundreds of files in a corpus have nothing to say.
    if !changed && result.is_clean() {
        return;
    }
    println!("\n=== {}", path.display());
    println!(
        "  from:      {} -> {}",
        result.from_version, result.to_version
    );
    println!(
        "  change:    {}",
        match (changed, result.structural_changes) {
            (false, _) => "none (already at this version)",
            (true, false) => "schema line only",
            (true, true) => "schema line + model",
        }
    );
    let account = result.account;
    println!(
        "  keys:      {} kept, {} converted, {} dropped",
        account.kept, account.converted, account.dropped
    );
    for dropped in &result.dropped {
        println!(
            "  dropped:   art. {} {}: `{}`: {}",
            dropped.article,
            dropped.field,
            shortened(&dropped.value),
            dropped.reason
        );
    }
    for review in &result.reviews {
        println!(
            "  review:    art. {} {}: {}",
            review.article, review.field, review.note
        );
    }
    for blocker in &result.blockers {
        println!(
            "  blocker:   {} art. {} {} [{}]\n             why:    {}\n             decide: {}",
            blocker.regulation,
            blocker.article,
            blocker.field,
            blocker.needs,
            blocker.reason,
            blocker.decide
        );
        if blocker.rerun {
            println!("             then:   run the migration again; it did not convert this yet");
        }
    }
    for error in &result.schema_errors {
        println!("  schema:    {}", shortened(error));
    }
    println!(
        "  written:   {}",
        match (written, result.is_clean()) {
            (true, true) => "yes",
            (true, false) => "yes, with the blockers open",
            (false, _) => "no",
        }
    );
}

/// `text` cut off where a report line would run on for a screen.
fn shortened(text: &str) -> String {
    const LONGEST: usize = 300;
    if text.chars().count() <= LONGEST {
        return text.to_string();
    }
    let kept: String = text.chars().take(LONGEST).collect();
    format!("{kept}…")
}

#[derive(Default)]
struct Summary {
    unchanged: usize,
    clean: usize,
    blocked: usize,
    unreadable: usize,
    skipped: usize,
    written: usize,
    /// Per kind of decision, the blockers and the files they are in.
    needs: BTreeMap<Needs, (usize, usize)>,
}

impl Summary {
    fn count(&mut self, result: &Migration, changed: bool, written: bool) {
        self.written += usize::from(written);
        match (result.is_clean(), changed) {
            (false, _) => self.blocked += 1,
            (true, true) => self.clean += 1,
            (true, false) => self.unchanged += 1,
        }
        let mut per_file: BTreeMap<Needs, usize> = BTreeMap::new();
        for blocker in &result.blockers {
            *per_file.entry(blocker.needs).or_default() += 1;
        }
        for (needs, count) in per_file {
            let (blockers, files) = self.needs.entry(needs).or_default();
            *blockers += count;
            *files += 1;
        }
    }

    fn is_clean(&self) -> bool {
        self.blocked == 0 && self.unreadable == 0
    }
}

impl std::fmt::Display for Summary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "\nalready there: {}", self.unchanged)?;
        writeln!(f, "converted:     {}", self.clean)?;
        writeln!(f, "with blockers: {}", self.blocked)?;
        for (needs, (blockers, files)) in &self.needs {
            writeln!(f, "  {needs}: {blockers} in {files} file(s)")?;
        }
        writeln!(f, "unreadable:    {}", self.unreadable)?;
        if self.skipped > 0 {
            writeln!(f, "skipped:       {} (no regelwerk)", self.skipped)?;
        }
        writeln!(f, "written:       {}", self.written)
    }
}
