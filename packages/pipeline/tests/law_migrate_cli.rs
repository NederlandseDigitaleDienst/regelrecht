//! What `law-migrate` does with files and directories: its exit code, its
//! report, and what it writes.

// Allowed crate-wide: test helpers outside a `#[test]` fn may unwrap, expect and
// panic too, because that is how a failing fixture reports itself.
// `allow-*-in-tests` in clippy.toml only reaches `#[test]` fns.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::process::Command;

const V0_10_0: &str = "https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json";
const V0_8_0: &str = "https://raw.githubusercontent.com/MinBZK/regelrecht/refs/tags/schema-v0.8.0/schema/v0.8.0/schema.json";

fn law(schema: &str, id: &str, machine_readable: &str) -> String {
    format!(
        "$schema: {schema}
$id: {id}
regulatory_layer: WET
publication_date: '2025-12-20'
valid_from: '2026-01-01'
bwb_id: BWBR0000001
url: https://example.com/BWBR0000001
name: Testwet
articles:
  - number: '1'
    text: Een artikel. # noot
    url: https://example.com/BWBR0000001#Artikel1
{machine_readable}"
    )
}

/// A directory outside any repository with a regelwerk that decides, one
/// without a model, and files that are no regelwerk.
fn corpus() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let decides = dir.path().join("vergunningwet/2026-01-01.yaml");
    let bare = dir.path().join("kale_wet/2026-01-01.yaml");
    for file in [&decides, &bare] {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    }
    let model = "    machine_readable:
      execution:
        produces:
          legal_character: BESCHIKKING
        output:
          - name: verleend
            type: boolean
        actions:
          - output: verleend
            value: true
";
    std::fs::write(&decides, law(V0_8_0, "vergunningwet", model)).unwrap();
    std::fs::write(&bare, law(V0_8_0, "kale_wet", "")).unwrap();
    std::fs::write(dir.path().join("gegevens.yaml"), "a: 1\n").unwrap();
    std::fs::write(dir.path().join(".enrichment.yaml"), "$id: x\narticles: 1\n").unwrap();
    (dir, decides, bare)
}

/// A directory with the regelwerk that declares the kind of act.
fn set() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let kinds = "    machine_readable:\n      act_kinds:\n        - kind: BESLUIT\n";
    std::fs::write(
        dir.path().join("algemene_wet.yaml"),
        law(V0_10_0, "algemene_wet", kinds),
    )
    .unwrap();
    dir
}

fn run(args: &[&str], paths: &[&Path]) -> (Option<i32>, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_law-migrate"))
        .args(args)
        .args(paths)
        .output()
        .expect("the binary is built by cargo test");
    let text = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
    (out.status.code(), text.into_owned())
}

#[test]
fn a_run_without_write_touches_nothing() {
    let (dir, decides, bare) = corpus();
    let set = set();
    let before = [&decides, &bare].map(|f| std::fs::read_to_string(f).unwrap());
    let (code, out) = run(&["--set", set.path().to_str().unwrap()], &[dir.path()]);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("converted:     2"), "{out}");
    assert!(out.contains("skipped:       1"), "{out}");
    assert!(out.contains("written:       0"), "{out}");
    let after = [&decides, &bare].map(|f| std::fs::read_to_string(f).unwrap());
    assert_eq!(before, after);
}

#[test]
fn a_written_directory_does_not_change_in_a_second_run() {
    let (dir, decides, bare) = corpus();
    let set = set();
    let args = ["--write", "--set", set.path().to_str().unwrap()];
    let (code, out) = run(&args, &[dir.path()]);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("written:       2"), "{out}");
    let written = [&decides, &bare].map(|f| std::fs::read_to_string(f).unwrap());
    assert!(written[0].contains("- kind: algemene_wet#BESLUIT"));
    assert_eq!(written[1], law(V0_10_0, "kale_wet", ""));

    let (code, out) = run(&args, &[dir.path()]);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("already there: 2"), "{out}");
    assert!(out.contains("written:       0"), "{out}");
    let again = [&decides, &bare].map(|f| std::fs::read_to_string(f).unwrap());
    assert_eq!(written, again);
}

#[test]
fn a_file_with_a_blocker_is_written_only_when_asked() {
    let (dir, decides, _) = corpus();
    let before = std::fs::read_to_string(&decides).unwrap();
    // Without the set nobody declares BESLUIT.
    let (code, out) = run(&["--write"], &[dir.path()]);
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains("vergunningwet art. 1 execution.produces"),
        "{out}"
    );
    assert!(
        out.contains("missing from the set: 1 in 1 file(s)"),
        "{out}"
    );
    assert!(out.contains("written:       1"), "{out}");
    assert_eq!(std::fs::read_to_string(&decides).unwrap(), before);

    // On v0.10.0 a next run would not convert it any more, also with the set.
    let (_, out) = run(&["--write", "--with-blockers"], &[&decides]);
    assert!(out.contains("written:       0"), "{out}");
    assert_eq!(std::fs::read_to_string(&decides).unwrap(), before);

    let open = "    machine_readable:\n      norm_gaps:\n        - norm: redelijk\n";
    std::fs::write(&decides, law(V0_8_0, "vergunningwet", open)).unwrap();
    let (code, out) = run(&["--write", "--with-blockers"], &[&decides]);
    assert_eq!(code, Some(1), "{out}");
    let after = std::fs::read_to_string(&decides).unwrap();
    assert!(after.contains("v0.10.0") && after.contains("norm_gaps:"));
}

#[test]
fn a_file_that_cannot_be_read_turns_the_run_red_and_does_not_stop_it() {
    let (dir, _, _) = corpus();
    std::fs::write(dir.path().join("a.yaml"), [0xff, 0xfe, 0x00]).unwrap();
    let (code, out) = run(&[], &[dir.path()]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("unreadable:    1"), "{out}");
    assert!(out.contains("converted:     1"), "{out}");

    let file = dir.path().join("kapot.yaml");
    std::fs::write(&file, "dit is: [geen geldige yaml").unwrap();
    let (code, out) = run(&[], &[&file]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("cannot migrate"), "{out}");
}

#[test]
fn a_run_without_a_path_or_with_an_unknown_option_is_a_usage_error() {
    for args in [
        &[][..],
        &["--schrijf", "x"],
        &["--with-blockers", "x"],
        &["x", "--set"],
    ] {
        let (code, out) = run(args, &[]);
        assert_eq!(code, Some(2), "{out}");
        assert!(out.contains("usage:"), "{out}");
    }
}
