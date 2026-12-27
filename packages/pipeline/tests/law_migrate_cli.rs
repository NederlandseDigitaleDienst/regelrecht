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
    std::fs::write(dir.path().join("notitie.yaml"), "$id: x\n").unwrap();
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
    assert!(out.contains("skipped:       2"), "{out}");
    assert!(out.contains("written:       0"), "{out}");
    let after = [&decides, &bare].map(|f| std::fs::read_to_string(f).unwrap());
    assert_eq!(before, after);
    assert!(out.contains(decides.to_str().unwrap()), "{out}");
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
    assert!(!out.contains("==="), "{out}");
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
fn a_place_the_schema_accepts_stays_open_until_its_comment_is_gone() {
    let (_dir, decides, _) = corpus();
    let set = set();
    let hook = "    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to:
            legal_character: BESCHIKKING
      execution:
        parameters:
          - name: datum
            type: date
        output:
          - name: dag
            type: date
        actions:
          - output: dag
            value: $datum
";
    std::fs::write(&decides, law(V0_8_0, "vergunningwet", hook)).unwrap();
    let set = set.path().to_str().unwrap();
    let args = ["--write", "--with-blockers", "--set", set];
    let (code, out) = run(&args, &[&decides]);
    assert_eq!(code, Some(1), "{out}");
    let written = std::fs::read_to_string(&decides).unwrap();
    assert!(
        written.contains("          # OPEN (migrate-schema): "),
        "{written}"
    );

    let (code, out) = run(&args, &[&decides]);
    assert_eq!(code, Some(1), "{out}");
    assert_eq!(std::fs::read_to_string(&decides).unwrap(), written);

    let settled: String = written
        .split_inclusive('\n')
        .filter(|line| !line.contains("# OPEN"))
        .collect();
    std::fs::write(&decides, settled).unwrap();
    let (code, out) = run(&args, &[&decides]);
    assert_eq!(code, Some(0), "{out}");
}

#[test]
fn a_long_value_that_goes_is_cut_off_in_the_report() {
    let (_dir, decides, _) = corpus();
    let model = format!(
        "    machine_readable:
      definitions: {{x: 1}}
      enables:
        - subject: {}
",
        "a".repeat(400)
    );
    std::fs::write(&decides, law(V0_8_0, "vergunningwet", &model)).unwrap();
    let (code, out) = run(&[], &[&decides]);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("enables: - subject: aaa"), "{out}");
    assert!(
        out.contains("a…`") && !out.contains(&"a".repeat(301)),
        "{out}"
    );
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

#[test]
fn an_article_with_one_open_item_is_not_written_half_converted() {
    let (_dir, decides, _) = corpus();
    let set = set();
    let model = "    machine_readable:
      execution:
        produces:
          - type: TOETS
          - type: BESCHIKKING
        output:
          - name: verleend
            type: boolean
        actions:
          - output: verleend
            value: true
";
    let before = law(V0_8_0, "vergunningwet", model);
    std::fs::write(&decides, &before).unwrap();
    let set = set.path().to_str().unwrap();
    let args = ["--write", "--with-blockers", "--set", set];
    let (code, out) = run(&args, &[&decides]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("run the migration again"), "{out}");
    assert_eq!(std::fs::read_to_string(&decides).unwrap(), before);
}

#[test]
fn a_regelwerk_of_the_set_that_cannot_be_read_turns_the_run_red() {
    let (_dir, _, bare) = corpus();
    let set = set();
    let file = set.path().join("kapot.yaml");
    std::fs::write(&file, "$id: kapot\narticles: 1\nmachine_readable: x\n").unwrap();
    let (code, out) = run(&["--set", set.path().to_str().unwrap()], &[&bare]);
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains("kapot.yaml") && out.contains("unreadable:    1"),
        "{out}"
    );
}
