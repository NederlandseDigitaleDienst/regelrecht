//! Integration tests for execution tracing.
//!
//! Verifies that the trace output matches the expected box-drawing format
//! for a decision whose evaluation crosses laws.
//!
//! The laws are a small fictional chain under `tests/fixtures/trace/`: an
//! allowance act whose decision reads a register, calls an income act and
//! fills an open term from a regulation, and a general act whose hooks fire
//! on the decision. That is what a trace across laws shows, and nothing
//! more, so a change to a law in the corpus does not touch these tests. A
//! law added to the chain can fire a hook and change the expected trace.

// Allowed crate-wide: test helpers outside a `#[test]` fn may unwrap, expect and
// panic too, because that is how a failing fixture reports itself.
// `allow-*-in-tests` in clippy.toml only reaches `#[test]` fns.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use regelrecht_engine::{LawExecutionService, PathNodeType, Value};
use std::collections::BTreeMap;
use walkdir::WalkDir;

/// Load every regelwerk of the fictional trace chain into the service.
fn load_all_regulations(service: &mut LawExecutionService) -> Result<usize, String> {
    let regulation_dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/trace");

    if !regulation_dir.exists() {
        return Err(format!(
            "Regulation directory not found: {}",
            regulation_dir.display()
        ));
    }

    let mut count = 0;
    for entry in WalkDir::new(&regulation_dir)
        .follow_links(true)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let path = entry.path();
        if path.is_file() && path.extension().is_some_and(|ext| ext == "yaml") {
            let content = std::fs::read_to_string(path)
                .map_err(|e| format!("Failed to read {}: {}", path.display(), e))?;
            // Every file in the chain is there on purpose, so one that no
            // longer loads is a failure rather than a law to skip.
            service
                .load_law(&content)
                .map_err(|e| format!("Failed to load {}: {}", path.display(), e))?;
            count += 1;
        }
    }

    Ok(count)
}

/// Helper to create a record HashMap from key-value pairs.
fn record(entries: Vec<(&str, Value)>) -> BTreeMap<String, Value> {
    entries
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect()
}

/// The subject of every evaluation here, a fictional citizen service number.
const BSN: &str = "999993653";

/// Set up a service with the chain loaded and the registers it reads.
fn setup_allowance_service() -> LawExecutionService {
    let mut service = LawExecutionService::new();
    load_all_regulations(&mut service).expect("Failed to load regulations");

    let insurance = record(vec![
        ("bsn", Value::String(BSN.to_string())),
        ("polis_status", Value::String("ACTIEF".to_string())),
    ]);
    let income = record(vec![
        ("bsn", Value::String(BSN.to_string())),
        ("inkomen", Value::Int(79547)),
    ]);
    let box3 = record(vec![
        ("bsn", Value::String(BSN.to_string())),
        ("spaargeld", Value::Int(0)),
        ("schulden", Value::Int(0)),
    ]);

    service
        .register_dict_source("insurance", "bsn", vec![insurance])
        .expect("Failed to register insurance");
    service
        .register_dict_source("income", "bsn", vec![income])
        .expect("Failed to register income");
    service
        .register_dict_source("box3", "bsn", vec![box3])
        .expect("Failed to register box3");
    service
}

#[test]
fn a_cross_law_trace_renders_as_its_snapshot() {
    let service = setup_allowance_service();

    let mut params = BTreeMap::new();
    params.insert("bsn".to_string(), Value::String(BSN.to_string()));

    let result = service
        .evaluate_law_output_with_trace(
            "test_allowance_act",
            "hoogte_toeslag",
            params,
            "2025-01-01",
        )
        .expect("Law evaluation should succeed");

    // Verify the computation result
    let hoogte = result.outputs.get("hoogte_toeslag");
    assert!(
        hoogte.is_some(),
        "Expected hoogte_toeslag output, got: {:?}",
        result.outputs.keys().collect::<Vec<_>>()
    );

    // The trace should be populated
    let trace = result.trace.expect("Trace should be populated");

    // Render the box-drawing trace
    let rendered = trace.render_box_drawing();

    // Snapshot comparison against expected trace output.
    // BTreeMap ensures deterministic iteration order, so trace output is
    // identical across platforms without any normalization.
    let expected = include_str!("expected_allowance_trace.txt");
    assert_eq!(
        rendered.trim(),
        expected.trim(),
        "Trace output does not match expected snapshot.\n\n--- ACTUAL ---\n{}\n--- EXPECTED ---\n{}",
        rendered,
        expected
    );
}

#[test]
fn tracing_does_not_change_the_outputs() {
    let service = setup_allowance_service();

    let mut params = BTreeMap::new();
    params.insert("bsn".to_string(), Value::String(BSN.to_string()));

    // Execute with trace
    let traced_result = service
        .evaluate_law_output_with_trace(
            "test_allowance_act",
            "hoogte_toeslag",
            params.clone(),
            "2025-01-01",
        )
        .expect("Traced evaluation should succeed");

    // Execute without trace
    let normal_result = service
        .evaluate_law_output("test_allowance_act", "hoogte_toeslag", params, "2025-01-01")
        .expect("Normal evaluation should succeed");

    // Results should be identical
    assert_eq!(
        traced_result.outputs, normal_result.outputs,
        "Traced and non-traced results should be identical"
    );
}

#[test]
fn test_trace_disabled_by_default() {
    let service = setup_allowance_service();

    let mut params = BTreeMap::new();
    params.insert("bsn".to_string(), Value::String(BSN.to_string()));

    // Normal evaluation should not have a trace
    let result = service
        .evaluate_law_output("test_allowance_act", "hoogte_toeslag", params, "2025-01-01")
        .expect("Evaluation should succeed");

    assert!(
        result.trace.is_none(),
        "Normal evaluation should not produce a trace"
    );
}

#[test]
fn a_single_law_trace_renders_as_its_snapshot() {
    // Test tracing with a simple single-law scenario (the premium regulation)
    let mut service = LawExecutionService::new();
    load_all_regulations(&mut service).expect("Failed to load regulations");

    let result = service
        .evaluate_law_output_with_trace(
            "test_premium_regulation",
            "standaardpremie",
            BTreeMap::new(),
            "2025-01-01",
        )
        .expect("Standard premium evaluation should succeed");

    let trace = result.trace.expect("Trace should be populated");
    let rendered = trace.render_box_drawing();

    // Snapshot comparison against expected trace output
    let expected = include_str!("expected_premium_trace.txt");
    assert_eq!(
        rendered.trim(),
        expected.trim(),
        "Trace output does not match expected snapshot.\n\n--- ACTUAL ---\n{}\n--- EXPECTED ---\n{}",
        rendered,
        expected
    );
}

/// Every step of a cross-law evaluation names the provision it came from,
/// and a step inside another law names *that* law (RFC-039).
///
/// This is the claim the RFC rests on, so it is asserted against the allowance
/// chain rather than a synthetic tree: the anchor has to survive a cross-law
/// hop and come back, which is where a naive implementation loses it.
#[test]
fn every_step_is_anchored_to_the_provision_it_came_from() {
    let service = setup_allowance_service();

    let mut params = BTreeMap::new();
    params.insert("bsn".to_string(), Value::String(BSN.to_string()));

    let result = service
        .evaluate_law_output_with_trace(
            "test_allowance_act",
            // The entitlement reads every article of the chain; the amount
            // alone does not read the insurance or the capital test (RFC-043).
            "heeft_recht_op_toeslag",
            params,
            "2025-01-01",
        )
        .expect("Law evaluation should succeed");
    let root = result.trace.expect("traced evaluation produces a trace");

    fn walk<'a>(
        node: &'a regelrecht_engine::trace::PathNode,
        out: &mut Vec<&'a regelrecht_engine::trace::PathNode>,
    ) {
        out.push(node);
        for child in &node.children {
            walk(child, out);
        }
    }
    let mut nodes = Vec::new();
    walk(&root, &mut nodes);

    // The root is pushed before any article is selected, so it is the one step
    // that legitimately has no provision yet. Everything under it has one.
    let unanchored: Vec<&str> = nodes
        .iter()
        .skip(1)
        .filter(|n| n.anchor.is_none())
        .map(|n| n.name.as_str())
        .collect();
    assert!(
        unanchored.is_empty(),
        "steps without an anchor: {unanchored:?}"
    );

    // An anchor names a law and an article, and the article is the one the
    // engine was in, not the one the caller started from.
    let laws: std::collections::BTreeSet<&str> = nodes
        .iter()
        .filter_map(|n| n.anchor.as_ref()?.law_id.as_deref())
        .collect();
    assert!(
        laws.contains("test_allowance_act"),
        "the calling law should appear: {laws:?}"
    );
    assert!(
        laws.len() > 1,
        "a cross-law chain should anchor steps in more than one law, got {laws:?}"
    );

    // The anchor carries what makes a step clickable through to the statute.
    let with_article = nodes
        .iter()
        .filter(|n| n.anchor.as_ref().is_some_and(|a| a.article.is_some()))
        .count();
    assert!(
        with_article > 0,
        "at least one step should name its article number"
    );

    // And it is the right article, which is the part that used to be wrong
    // while every assertion above still passed. Four of the five paths into
    // article evaluation left the anchor on the *calling* article, so a step
    // taken inside article 3 or 4 reported article 2. Both cases below are
    // steps of that kind: `standaardpremie` is an open term declared in
    // article 4, and `rendementsgrondslag` is an input of article 3. A reader
    // following either anchor to wetten.overheid.nl has to land where the
    // engine actually was.
    // The first step under that name of the kind that resolves it: with
    // resolution at the point of use (RFC-043), the article reading the value
    // shows a step of the same name around it.
    let article_of = |name: &str| -> Option<String> {
        nodes
            .iter()
            .find(|n| {
                n.name == name
                    && matches!(
                        n.node_type,
                        PathNodeType::OpenTermResolution | PathNodeType::CrossLawReference
                    )
            })
            .and_then(|n| n.anchor.as_ref())
            .and_then(|a| a.article.clone())
    };
    assert_eq!(
        article_of("standaardpremie").as_deref(),
        Some("4"),
        "an open term declared in article 4 is resolved there, not in the article that uses it"
    );
    assert_eq!(
        article_of("test_income_act#rendementsgrondslag").as_deref(),
        Some("3"),
        "the capital test is article 3; the cross-law call it makes is anchored there"
    );
}

/// What the corpus cites travels with the step that carries it out (RFC-039),
/// and stays distinct from the anchor: the anchor is where the engine was, the
/// legal basis is the provision the modeller holds the action to. Here they
/// refer to the same article and the citation is the finer of the two, naming
/// the lid the engine cannot infer on its own.
#[test]
fn an_action_carries_the_provision_the_corpus_cites() {
    let service = setup_allowance_service();

    let mut params = BTreeMap::new();
    params.insert("bsn".to_string(), Value::String(BSN.to_string()));

    let result = service
        .evaluate_law_output_with_trace(
            "test_allowance_act",
            // The entitlement reads every article of the chain; the amount
            // alone does not read the insurance or the capital test (RFC-043).
            "heeft_recht_op_toeslag",
            params,
            "2025-01-01",
        )
        .expect("Law evaluation should succeed");
    let root = result.trace.expect("traced evaluation produces a trace");

    fn walk<'a>(
        node: &'a regelrecht_engine::trace::PathNode,
        out: &mut Vec<&'a regelrecht_engine::trace::PathNode>,
    ) {
        out.push(node);
        for child in &node.children {
            walk(child, out);
        }
    }
    let mut nodes = Vec::new();
    walk(&root, &mut nodes);

    let step = nodes
        .iter()
        .find(|n| n.name == "hoogte_toeslag" && n.legal_basis.is_some())
        .expect("the toeslag action states the provision it carries out");
    let basis = step.legal_basis.as_ref().unwrap();

    assert_eq!(basis.article.as_deref(), Some("2"));
    assert_eq!(basis.paragraph.as_deref(), Some("1"));
    assert_eq!(basis.bwb_id.as_deref(), Some("BWBR9999931"));
    // The juriconnect carries `z`/`g`, so it resolves to the text as it stood
    // on this law version's date rather than to the text of today. It is the
    // only part of a citation that carries time at all.
    assert_eq!(
        basis.juriconnect.as_deref(),
        Some("jci1.3:c:BWBR9999931&artikel=2&lid=1&z=2025-01-01&g=2025-01-01")
    );
    assert!(
        basis
            .explanation
            .as_deref()
            .is_some_and(|e| e.contains("standaardpremie")),
        "the citation carries the modeller's wording: {:?}",
        basis.explanation
    );

    // A citation names a provision, not the file it was loaded from.
    assert_eq!(basis.law_id, None, "a citation carries no corpus id");
    assert_eq!(basis.valid_from, None, "a citation carries no load date");

    // The anchor is the engine's own account, and it is coarser: it knows the
    // article it was evaluating, never the lid.
    let anchor = step.anchor.as_ref().expect("the step is anchored too");
    assert_eq!(anchor.law_id.as_deref(), Some("test_allowance_act"));
    assert_eq!(anchor.article.as_deref(), Some("2"));
    assert_eq!(
        anchor.paragraph, None,
        "the engine does not guess a lid it was never told"
    );

    // Every action that states a basis gets one, not just the first: stamping
    // only the first action would otherwise pass unnoticed.
    let cited: std::collections::BTreeSet<&str> = nodes
        .iter()
        .filter(|n| n.legal_basis.is_some())
        .map(|n| n.name.as_str())
        .collect();
    assert_eq!(
        cited,
        [
            "vermogen_onder_grens",
            "toetsingsinkomen_in_aanmerking",
            "hoogte_toeslag",
            "heeft_recht_op_toeslag",
        ]
        .into_iter()
        .collect(),
        "every action of articles 2 and 3 cites its basis"
    );

    // The entitlement test draws on several provisions, so it cites the article
    // and no lid. A citation is allowed to be coarse; it is not allowed to
    // claim a precision the rule does not have.
    let recht = nodes
        .iter()
        .find(|n| n.name == "heeft_recht_op_toeslag")
        .and_then(|n| n.legal_basis.as_ref())
        .expect("the entitlement action cites its basis");
    assert_eq!(recht.article.as_deref(), Some("2"));
    assert_eq!(
        recht.paragraph, None,
        "a rule spanning several provisions cites no single lid"
    );
}

/// A value read from a register says so in a field (RFC-039), which is what
/// replaced parsing it back out of the human-readable message. A consumer that
/// asks where a value came from must get an answer without reading prose.
#[test]
fn a_value_from_a_register_names_its_source() {
    let service = setup_allowance_service();

    let mut params = BTreeMap::new();
    params.insert("bsn".to_string(), Value::String(BSN.to_string()));

    let result = service
        .evaluate_law_output_with_trace(
            "test_allowance_act",
            // The entitlement reads every article of the chain; the amount
            // alone does not read the insurance or the capital test (RFC-043).
            "heeft_recht_op_toeslag",
            params,
            "2025-01-01",
        )
        .expect("Law evaluation should succeed");
    let root = result.trace.expect("traced evaluation produces a trace");

    fn walk<'a>(
        node: &'a regelrecht_engine::trace::PathNode,
        out: &mut Vec<&'a regelrecht_engine::trace::PathNode>,
    ) {
        out.push(node);
        for child in &node.children {
            walk(child, out);
        }
    }
    let mut nodes = Vec::new();
    walk(&root, &mut nodes);

    let sourced: Vec<(&str, &str)> = nodes
        .iter()
        .filter_map(|n| {
            let s = n.source.as_ref()?;
            Some((n.name.as_str(), s.provider.as_deref()?))
        })
        .collect();

    assert!(
        !sourced.is_empty(),
        "no step named the register it read from; this evaluation reads several"
    );
    assert!(
        sourced.iter().any(|(name, _)| *name == "polis_status"),
        "the insurance status is read from a register, got {sourced:?}"
    );
    assert!(
        sourced.iter().any(|(_, provider)| *provider == "insurance"),
        "expected the insurance register to be named, got {sourced:?}"
    );
}

/// A trace travels as a document with its version inside it, not as a bare
/// step (RFC-039). Consumers read `root`.
#[test]
fn a_trace_is_published_as_a_versioned_document() {
    let service = setup_allowance_service();

    let mut params = BTreeMap::new();
    params.insert("bsn".to_string(), Value::String(BSN.to_string()));

    let result = service
        .evaluate_law_output_with_trace(
            "test_allowance_act",
            "hoogte_toeslag",
            params,
            "2025-01-01",
        )
        .expect("Law evaluation should succeed");

    let doc = regelrecht_engine::trace::TraceDocument::new(
        result.trace.expect("traced evaluation produces a trace"),
    );
    let json = serde_json::to_value(&doc).expect("serializes");

    // The two top-level keys the schema requires, and nothing else.
    let obj = json.as_object().expect("an object");
    let mut keys: Vec<&str> = obj.keys().map(String::as_str).collect();
    keys.sort();
    assert_eq!(keys, vec!["root", "trace_version"]);
    assert_eq!(obj["trace_version"], serde_json::json!(1));

    // The root is a step, and it is anchored all the way down.
    assert!(obj["root"].get("node_type").is_some(), "root is a step");
    assert!(obj["root"].get("node_id").is_some(), "root is addressable");

    // It reads back as a document.
    let parsed: regelrecht_engine::trace::TraceDocument =
        serde_json::from_value(json).expect("deserializes");
    assert_eq!(parsed.trace_version, doc.trace_version);
    assert_eq!(parsed.root.node_id, doc.root.node_id);
}

/// A step whose value the law declares with a unit reports that unit, so a
/// reader sees an amount rather than a bare count of cents (RFC-023, RFC-039).
#[test]
fn a_declared_value_reports_its_unit() {
    let service = setup_allowance_service();

    let mut params = BTreeMap::new();
    params.insert("bsn".to_string(), Value::String(BSN.to_string()));

    let result = service
        .evaluate_law_output_with_trace(
            "test_allowance_act",
            "hoogte_toeslag",
            params,
            "2025-01-01",
        )
        .expect("Law evaluation should succeed");
    let root = result.trace.expect("traced evaluation produces a trace");

    fn walk<'a>(
        n: &'a regelrecht_engine::trace::PathNode,
        out: &mut Vec<&'a regelrecht_engine::trace::PathNode>,
    ) {
        out.push(n);
        for c in &n.children {
            walk(c, out);
        }
    }
    let mut nodes = Vec::new();
    walk(&root, &mut nodes);

    let with_unit: Vec<(&str, &str)> = nodes
        .iter()
        .filter_map(|n| Some((n.name.as_str(), n.type_spec.as_ref()?.unit.as_deref()?)))
        .collect();
    assert!(
        !with_unit.is_empty(),
        "no step reported a declared unit; the allowance has amounts in eurocent"
    );
    assert!(
        with_unit.iter().any(|(_, u)| *u == "eurocent"),
        "expected an amount in eurocent, got {with_unit:?}"
    );

    // Two separate paths stamp the unit, and each is asserted on a step only it
    // can produce. A single "some step has a unit" check passes while either
    // one is silently gutted, which is exactly what a mutation found.
    //
    // An action reporting the unit the law declares for its output: this one
    // goes through the rule context.
    assert_eq!(
        nodes
            .iter()
            .find(|n| n.name == "hoogte_toeslag" && n.node_type == PathNodeType::Action)
            .and_then(|n| n.type_spec.as_ref()?.unit.as_deref()),
        Some("eurocent"),
        "the action computing the amount reports the unit its output declares"
    );

    // An input resolved from a register, carrying the unit its declaration
    // gives it: this one goes through the resolution context.
    let resolved_with_unit: Vec<&str> = nodes
        .iter()
        .filter(|n| n.node_type == PathNodeType::Resolve)
        .filter(|n| n.type_spec.as_ref().and_then(|t| t.unit.as_deref()) == Some("eurocent"))
        .map(|n| n.name.as_str())
        .collect();
    assert!(
        !resolved_with_unit.is_empty(),
        "a resolved amount reports the unit its input declares; none did"
    );

    // A trace reports what a value is, not what it was allowed to be. The
    // law's declaration also carries `min` and `max`; carrying those onto a
    // step would read as though the engine had checked them, and it never
    // did. Serialized, a reported spec is unit and precision and nothing else.
    let spec = nodes
        .iter()
        .find_map(|n| n.type_spec.as_ref())
        .expect("at least one step reports a spec");
    let json = serde_json::to_value(spec).expect("a spec serializes");
    let keys: Vec<&str> = json
        .as_object()
        .expect("a spec is an object")
        .keys()
        .map(String::as_str)
        .collect();
    for key in &keys {
        assert!(
            matches!(*key, "unit" | "precision"),
            "a reported spec carries only unit and precision, found {key:?} in {keys:?}"
        );
    }
}

/// The closing line of a trace for several outputs names each requested output
/// with its value, not the whole result object as a dict, and leaves out what a
/// hook added: that has its own lines under the HOOK node. A date the engine
/// carries as an object (`$referencedate`) reads as the date it is.
#[test]
fn a_multi_output_trace_ends_with_one_value_per_requested_output() {
    let law = r#"
$id: trace_multi
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: Het bestuursorgaan stelt het bedrag vast op de peildatum.
    machine_readable:
      execution:
        produces:
          legal_character: BESCHIKKING
        output:
          - name: bedrag
            type: number
          - name: peildatum
            type: date
        actions:
          - output: bedrag
            value: 100
          - output: peildatum
            value: $referencedate
"#;
    let hook = r#"
$id: trace_multi_hook
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: Bij de beschikking hoort een bezwaartermijn.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to:
            legal_character: BESCHIKKING
            stage: BESLUIT
      execution:
        output:
          - name: bezwaartermijn_weken
            type: number
        actions:
          - output: bezwaartermijn_weken
            value: 6
"#;
    let mut service = LawExecutionService::new();
    service.load_law(law).unwrap();
    service.load_law(hook).unwrap();
    let result = service
        .evaluate_law_with_trace(
            "trace_multi",
            &["bedrag", "peildatum"],
            BTreeMap::new(),
            "2025-02-01",
        )
        .unwrap();
    let rendered = result.trace.as_ref().unwrap().render_box_drawing();
    let last = rendered.lines().next_back().unwrap();

    assert!(
        last.ends_with("Result: bedrag = 100, peildatum = '2025-02-01'"),
        "closing line:\n{last}\n\nin:\n{rendered}"
    );
    assert!(
        !rendered.contains("'iso':"),
        "a date object renders as its date:\n{rendered}"
    );
    assert!(
        rendered.contains("bezwaartermijn_weken = 6"),
        "the hook keeps its own line:\n{rendered}"
    );
}

/// A fictional levy on schema v0.9.0, where an amount declares no unit: a
/// percentage of what is left of the base after an exemption a register
/// holds.
const LEVY_ACT: &str = r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.9.0/schema/v0.9.0/schema.json
$id: test_levy_act
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: De heffing bedraagt 21 procent van de grondslag, verminderd met de vrijstelling. FICTIEF.
    machine_readable:
      execution:
        parameters:
          - name: bsn
            type: string
            required: true
          - name: grondslag
            type: amount
        input:
          - name: vrijstelling
            type: amount
            source: {}
        output:
          - name: heffing
            type: amount
        actions:
          - output: heffing
            value:
              operation: PERCENTAGE_OF
              percentage: 21
              of:
                operation: SUBTRACT
                values:
                  - $grondslag
                  - $vrijstelling
"#;

/// The step of `PERCENTAGE_OF` shows the percentage, what it is taken of and
/// the result, and a step for an amount keeps reporting `eurocent` where the
/// rulework declares no unit (RFC-055): trace format version 1 names money
/// that way.
#[test]
fn a_percentage_of_an_amount_shows_its_operands_and_reports_eurocent() {
    let mut service = LawExecutionService::new();
    service.load_law(LEVY_ACT).unwrap();
    service
        .register_dict_source_for_law(
            "test_levy_act",
            "register",
            "bsn",
            vec![record(vec![
                ("bsn", Value::String(BSN.to_string())),
                ("vrijstelling", Value::Int(10_000)),
            ])],
            10,
        )
        .unwrap();
    let params = record(vec![
        ("bsn", Value::String(BSN.to_string())),
        ("grondslag", Value::Int(12_345)),
    ]);
    let result = service
        .evaluate_law_output_with_trace("test_levy_act", "heffing", params, "2025-01-01")
        .unwrap();
    let root = result.trace.expect("traced evaluation produces a trace");

    fn walk<'a>(
        n: &'a regelrecht_engine::trace::PathNode,
        out: &mut Vec<&'a regelrecht_engine::trace::PathNode>,
    ) {
        out.push(n);
        for c in &n.children {
            walk(c, out);
        }
    }
    let mut nodes = Vec::new();
    walk(&root, &mut nodes);
    let unit_of = |name: &str, node_type: PathNodeType| {
        nodes
            .iter()
            .filter(|n| n.name == name && n.node_type == node_type)
            .find_map(|n| n.type_spec.as_ref()?.unit.as_deref())
    };

    let step = nodes
        .iter()
        .find(|n| n.name == "PERCENTAGE_OF" && n.node_type == PathNodeType::Operation)
        .expect("the operation has a step");
    assert_eq!(
        step.message.as_deref(),
        Some("PERCENTAGE_OF(21 percent of 2345) = 492.45")
    );
    assert_eq!(
        step.result.as_ref().map(ToString::to_string).as_deref(),
        Some("492.45")
    );
    // The nested subtraction is a step under it.
    assert!(step.children.iter().any(|child| child.name == "SUBTRACT"));

    assert_eq!(unit_of("heffing", PathNodeType::Action), Some("eurocent"));
    assert_eq!(
        unit_of("vrijstelling", PathNodeType::Resolve),
        Some("eurocent")
    );
}
