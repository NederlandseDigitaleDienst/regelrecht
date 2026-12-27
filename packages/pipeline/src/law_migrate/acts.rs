//! The rules for `produces`, which becomes `acts` (RFC-062), and for the two
//! other places that said what happens around a decision: `requires` and the
//! `procedure` block.

use serde_yaml_ng::Value;

use super::Needs;
use super::hooks::undeclared;
use super::ledger::Path;
use super::plan::{Plan, Section, quoted};
use super::source::{Entry, Node};

/// What an old kind or legal character becomes.
enum Fate {
    /// An act of this kind, under the name the regelwerk writes.
    Act {
        kind: String,
        /// Whether the act is a decision, which computed every output no
        /// other item listed.
        decision: bool,
        /// Whether the old name stays as the `legal_character`.
        character: bool,
    },
    /// A label for what an article computes; no act.
    Label,
}

type Unsettled = (Needs, String, String);

/// A variant a decision keeps, or why it cannot be told.
enum VariantFate {
    /// The name to write.
    Named(String),
    /// A grant, which the granting regelwerk declares itself.
    Grant,
    Unsettled(Unsettled),
}

pub(super) fn produces(plan: &mut Plan<'_>, section: &Section<'_>) {
    let Some(execution) = section.node.get("execution") else {
        return;
    };
    let Some(entry) = execution.entry("produces") else {
        return;
    };
    let at = section.at.key("execution").key("produces");
    let items = entry.value.items();
    if execution.is_flow() || (entry.value.is_flow() && !items.is_empty()) {
        plan.block_flow(section, &at);
        return;
    }
    if let Some(index) = items.iter().position(Node::is_flow) {
        plan.block_flow(section, &at.index(index));
        return;
    }
    let earlier = plan.blockers.len();
    let settled = if entry.value.entries().is_empty() {
        list_form(plan, section, execution, entry, &at)
    } else {
        object_form(plan, section, execution, entry, &at)
    };
    if !settled {
        // The acts beside the open one are still to be converted.
        plan.needs_rerun(earlier);
    }
}

/// Convert the one object under `produces`; false when it stays as it is.
fn object_form(
    plan: &mut Plan<'_>,
    section: &Section<'_>,
    execution: &Node,
    entry: &Entry,
    at: &Path,
) -> bool {
    let old = &entry.value;
    let mut whole = true;
    for (key, reason, decide) in OBJECT_NEEDS {
        if old.get(key).is_some() {
            plan.block(section, &at.key(key), Needs::Modelling, reason, decide);
            whole = false;
        }
    }
    let known = ["legal_character", "decision_type"];
    for entry in old.entries() {
        let key = entry.name();
        if !known.contains(&key) && !OBJECT_NEEDS.iter().any(|(k, _, _)| *k == key) {
            unknown_key(plan, section, &at.key(key));
            whole = false;
        }
    }
    let character = old.get_text("legal_character");
    let variant = old.get_text("decision_type");
    let (kind, decision, keeps_character) = match fate(plan, character, variant) {
        Ok(Fate::Label) if whole => {
            let execution_at = section.at.key("execution");
            plan.drop_entry(section, execution, &execution_at, "produces", LABEL);
            return true;
        }
        Ok(Fate::Label) => return false,
        Ok(Fate::Act {
            kind,
            decision,
            character,
        }) => (kind, decision, character),
        Err((needs, reason, decide)) => {
            plan.block(section, at, needs, reason, decide);
            return false;
        }
    };
    if !whole {
        return false;
    }

    let to = section.at.key("execution").key("acts").index(0);
    plan.edits.replace(entry.key.span.clone(), "acts");
    plan.ledger.moved(at.clone(), to.clone());
    let mut lines = vec![format!("- kind: {kind}")];
    let from = at.key("legal_character");
    if keeps_character {
        lines.push(format!(
            "  legal_character: {}",
            character.unwrap_or_default()
        ));
        plan.add(to.key("kind"), kind.as_str());
    } else {
        plan.ledger.moved(from.clone(), to.key("kind"));
        plan.ledger.rewritten(from, kind.as_str());
    }
    if let Some(variant) = variant {
        let from = at.key("decision_type");
        match variant_name(plan, section, &kind, variant, &from) {
            Some(name) => {
                lines.push(format!("  variant: {name}"));
                plan.ledger.moved(from.clone(), to.key("variant"));
                plan.ledger.rewritten(from, name);
            }
            None => lines.push(format!("  decision_type: {variant}")),
        }
    }
    if decision {
        let outputs = output_names(execution);
        if !outputs.is_empty() {
            lines.push("  outputs:".to_string());
            lines.extend(outputs.iter().map(|name| format!("    - {}", quoted(name))));
            plan.add(to.key("outputs"), outputs);
        }
    }
    let column = plan.source.column(entry.key.span.start) + 2;
    plan.replace_value(&entry.key, old, column, &lines);
    true
}

fn unknown_key(plan: &mut Plan<'_>, section: &Section<'_>, at: &Path) {
    plan.block(
        section,
        at,
        Needs::Modelling,
        "this key does not belong to a label, and an act on schema v0.10.0 has no place for it here",
        "what it says, and where that belongs: on an act, or in a comment",
    );
}

const LABEL: &str = "it names what the article computes, not an act anyone performs; on schema \
                     v0.10.0 such an article lists no act (RFC-062)";

/// The keys of the object form with no counterpart, why, and what to decide.
const OBJECT_NEEDS: [(&str, &str, &str); 3] = [
    (
        "submission",
        "an article that also establishes a submission lists two acts",
        "which of the article's parameters the submission holds (`parameters` of its act), and \
         which act the outputs belong to",
    ),
    PROCEDURE_ID,
    MOMENT,
];

const PROCEDURE_ID: (&str, &str, &str) = (
    "procedure_id",
    "an act no longer names its procedure; the articles that place one act after another compose it",
    "which `procedure_transitions` give the course this article departs from, and the article that \
     says so",
);

const MOMENT: (&str, &str, &str) = (
    "moment",
    "the moment that counts in law is the date of an act, a field of its kind marked `act_date`",
    "which act the date belongs to, and whether its kind declares that field",
);

/// Convert the list under `produces`; false when it stays as it is.
fn list_form(
    plan: &mut Plan<'_>,
    section: &Section<'_>,
    execution: &Node,
    entry: &Entry,
    at: &Path,
) -> bool {
    let mut acts = Vec::new();
    let mut has_label = false;
    let mut unsettled = false;
    for (index, item) in entry.value.items().iter().enumerate() {
        match fate(plan, item.get_text("type"), item.get_text("decision_type")) {
            Ok(Fate::Label) => {
                has_label = true;
                // A label says nothing more; whatever does is about an act.
                let more = item
                    .entries()
                    .iter()
                    .filter(|e| !["type", "decision_type", "outputs"].contains(&e.name()));
                for key in more {
                    unknown_key(plan, section, &at.index(index).key(key.name()));
                    unsettled = true;
                }
            }
            Ok(act) => acts.push((index, item, act)),
            Err((needs, reason, decide)) => {
                plan.block(section, &at.index(index), needs, reason, decide);
                unsettled = true;
            }
        }
    }
    if unsettled {
        return false;
    }
    if has_label && acts.is_empty() {
        let execution_at = section.at.key("execution");
        plan.drop_entry(section, execution, &execution_at, "produces", LABEL);
        return true;
    }
    if has_label {
        plan.block(
            section,
            at,
            Needs::Modelling,
            format!("an item next to an act is no act itself: {LABEL}"),
            "take that item out, and say which act its outputs belong to, if any",
        );
        return false;
    }
    plan.edits.replace(entry.key.span.clone(), "acts");
    let to = section.at.key("execution").key("acts");
    plan.ledger.moved(at.clone(), to.clone());
    let decision_beside = acts.iter().find_map(|(_, _, act)| match act {
        Fate::Act {
            kind,
            decision: true,
            ..
        } => Some(kind.clone()),
        _ => None,
    });
    for (index, item, act) in acts {
        let place = Place {
            from: at.index(index),
            to: to.index(index),
            decision_beside: decision_beside.clone(),
        };
        if let Fate::Act {
            kind,
            decision,
            character,
        } = act
        {
            let submission = !decision;
            order(plan, section, &place, &kind, submission);
            let rest = decision
                .then(|| rest_outputs(execution, entry.value.items(), index))
                .flatten();
            list_item(plan, section, item, &place, &kind, character, rest);
        }
    }
    true
}

/// Where an item stood and where it stands now.
struct Place {
    from: Path,
    to: Path,
    /// The kind of the decision among the items of the article.
    decision_beside: Option<String>,
}

/// A submission and the decision beside it are one procedure only where a
/// transition orders them, which on schema v0.10.0 the law that defines them
/// says and `requests` no longer does.
fn order(plan: &mut Plan<'_>, section: &Section<'_>, place: &Place, kind: &str, submission: bool) {
    let Some(decision) = place.decision_beside.as_deref().filter(|_| submission) else {
        return;
    };
    if plan.declared.orders(kind, decision) {
        return;
    }
    plan.block(
        section,
        &place.from,
        Needs::Set,
        format!("no regelwerk of the set says that {decision} follows {kind}, so the article would have two procedures"),
        "give the regelwerk whose `procedure_transitions` order the two along with `--set`, on \
         schema v0.10.0",
    );
}

fn list_item(
    plan: &mut Plan<'_>,
    section: &Section<'_>,
    item: &Node,
    place: &Place,
    kind: &str,
    character: bool,
    rest: Option<Vec<String>>,
) {
    let Place { from, to, .. } = place;
    let Some(old_kind) = item.entry("type") else {
        return;
    };
    plan.edits.replace(old_kind.key.span.clone(), "kind");
    plan.ledger.moved(from.key("type"), to.key("kind"));
    plan.rewrite(&old_kind.value, &from.key("type"), kind);
    // New keys follow the kind, each on a line of its own.
    let mut lines = Vec::new();
    if character {
        lines.push("legal_character: BESCHIKKING".to_string());
        plan.add(to.key("legal_character"), "BESCHIKKING");
    }
    if let Some(outputs) = rest {
        lines.push("outputs:".to_string());
        lines.extend(outputs.iter().map(|name| format!("  - {}", quoted(name))));
        plan.add(to.key("outputs"), outputs);
    }
    if !lines.is_empty() {
        let at = plan.source.line_end(old_kind.end());
        let column = plan.source.column(old_kind.key.span.start);
        let text: String = lines.iter().map(|l| plan.line(column, l)).collect();
        plan.edits.insert(at, text);
    }
    if let Some(variant) = item.entry("decision_type") {
        let at = from.key("decision_type");
        let old = variant.value.text().unwrap_or_default();
        if let Some(name) = variant_name(plan, section, kind, old, &at) {
            plan.edits.replace(variant.key.span.clone(), "variant");
            plan.ledger.moved(at.clone(), to.key("variant"));
            plan.rewrite(&variant.value, &at, &name);
        }
    }
    for (key, reason, decide) in [PROCEDURE_ID, MOMENT] {
        if item.get(key).is_some() {
            plan.block(section, &from.key(key), Needs::Modelling, reason, decide);
        }
    }
    requests(plan, section, item, from, place.decision_beside.is_some());
    effects(plan, section, item, from);
}

fn requests(
    plan: &mut Plan<'_>,
    section: &Section<'_>,
    item: &Node,
    at: &Path,
    decision_beside: bool,
) {
    let Some(asked) = item.get_text("requests") else {
        return;
    };
    let own = asked == format!("{}#{}", plan.law, section.article);
    if own && !decision_beside {
        plan.block(
            section,
            &at.key("requests"),
            Needs::Modelling,
            "the submission asks for the decision of this article, and this article lists none",
            "which act of the article is that decision, or which article gives it",
        );
        return;
    }
    if own {
        plan.drop_entry(
            section,
            item,
            at,
            "requests",
            "the acts of one article belong to one procedure, so the application asks for the \
             decision beside it (RFC-062)",
        );
        return;
    }
    plan.block(
        section,
        &at.key("requests"),
        Needs::Modelling,
        format!("the submission asks for the decision of another article, {asked}"),
        format!(
            "a transition under `procedure_transitions` from the submission of this article to the \
             BESLUIT of {asked}, in the article whose text says so"
        ),
    );
}

/// What an effect names is written as every value an article reads.
fn effects(plan: &mut Plan<'_>, section: &Section<'_>, item: &Node, at: &Path) {
    let list = item.get("effects");
    for (index, effect) in list.iter().flat_map(|l| l.items()).enumerate() {
        for key in ["revokes", "when"] {
            let Some(node) = effect.get(key) else {
                continue;
            };
            let place = at.key("effects").index(index).key(key);
            match node.text() {
                Some("refers_to") => plan.block_marked(
                    section,
                    node,
                    &place,
                    "on schema v0.10.0 `refers_to` is a keyword: the record the act is about",
                    "whether that record is meant; if not, rename the parameter `refers_to` and write \
                     `$<new name>`",
                ),
                Some(name) if !name.starts_with('$') => {
                    plan.rewrite(node, &place, &format!("${name}"));
                }
                _ => {}
            }
        }
    }
}

/// What becomes of an item with this `type` or legal character and
/// `decision_type`.
fn fate(
    plan: &Plan<'_>,
    character: Option<&str>,
    variant: Option<&str>,
) -> Result<Fate, Unsettled> {
    let act = |short: &str, decision, character| {
        plan.declared
            .kind(plan.law, short)
            .map(|kind| Fate::Act {
                kind,
                decision,
                character,
            })
            .map_err(undeclared)
    };
    match (character, variant) {
        (Some("BESCHIKKING"), _) => act("BESLUIT", true, true),
        (Some("UITSPRAAK"), _) => act("UITSPRAAK", true, false),
        (Some(kind @ ("AANVRAAG" | "BEZWAAR" | "BEROEP")), None) => act(kind, false, false),
        (Some("TOETS" | "WAARDEBEPALING" | "INFORMATIEF"), None | Some("GEEN_BESLUIT"))
        | (Some("RECHTSPOSITIE"), Some("GEEN_BESLUIT")) => Ok(Fate::Label),
        (Some(label), variant) => Err((
            Needs::Legal,
            match variant {
                Some(variant) => format!(
                    "`{label}` with `decision_type: {variant}` says both that the article computes \
                     something and that someone decides"
                ),
                None => format!("`{label}` is no kind of act on schema v0.10.0"),
            },
            "whether the text describes an act: then its kind, with a `legal_character` where the \
             law gives one; if not, the item goes"
                .to_string(),
        )),
        (None, _) => Err((
            Needs::Modelling,
            "the item does not say what it is".to_string(),
            "the kind of act the article describes".to_string(),
        )),
    }
}

/// The name under which `variant` of `kind` is written, with the declaration
/// it needs; `None` when a human has to settle it.
fn variant_name(
    plan: &mut Plan<'_>,
    section: &Section<'_>,
    kind: &str,
    variant: &str,
    at: &Path,
) -> Option<String> {
    match variant_fate(plan, kind, variant) {
        VariantFate::Named(name) => Some(name),
        VariantFate::Grant => {
            declare_variant(plan, section, kind, variant);
            plan.review(
                section,
                at,
                "`TOEKENNING` is fixed, so a refusal under this article is recorded as a grant. \
                 When the article can refuse, let the variant follow from an output \
                 (`variant: $<output>`)",
            );
            Some(variant.to_string())
        }
        VariantFate::Unsettled((needs, reason, decide)) => {
            plan.block(section, at, needs, reason, decide);
            None
        }
    }
}

/// Whether an old `decision_type` is no variant of a beschikking: it excludes
/// one, or says it is none (Awb 1:3).
pub(super) fn is_no_variant(decision_type: &str) -> bool {
    matches!(
        decision_type,
        "GEEN_BESLUIT" | "ANDERE_HANDELING" | "ALGEMEEN_VERBINDEND_VOORSCHRIFT" | "BELEIDSREGEL"
    )
}

fn variant_fate(plan: &Plan<'_>, kind: &str, variant: &str) -> VariantFate {
    let full = if kind.contains('#') {
        kind.to_string()
    } else {
        format!("{}#{kind}", plan.law)
    };
    if variant == "TOEKENNING" {
        return VariantFate::Grant;
    }
    if is_no_variant(variant) {
        return VariantFate::Unsettled((
            Needs::Legal,
            format!("`{variant}` contradicts the decision it is on, or says nothing about it"),
            "whether the article describes a besluit at all; if it does, whether it needs a \
             variant"
                .to_string(),
        ));
    }
    match plan.declared.variant(plan.law, &full, variant) {
        Some(name) => VariantFate::Named(name),
        None => VariantFate::Unsettled((
            Needs::Legal,
            format!(
                "no single other regelwerk of the set declares {variant} as a variant of {full}"
            ),
            format!(
                "which law defines {variant}, and in which article: that article declares it under \
                 `act_kinds`, and this act names it in full"
            ),
        )),
    }
}

/// Declare `variant` in this section, unless the regelwerk already does.
fn declare_variant(plan: &mut Plan<'_>, section: &Section<'_>, kind: &str, variant: &str) {
    let declaration = (kind.to_string(), variant.to_string());
    if plan.own_variants.contains(&declaration) {
        return;
    }
    let column = section
        .node
        .entries()
        .first()
        .map_or(0, |first| plan.source.column(first.key.span.start));
    let lines = [
        "act_kinds:".to_string(),
        format!("  - extends: {kind}"),
        "    variants:".to_string(),
        format!("      - {variant}"),
    ];
    let text: String = lines.iter().map(|l| plan.line(column, l)).collect();
    plan.edits
        .insert(plan.source.line_end(section.key.span.end), text);
    let entry = [
        (Value::from("extends"), Value::from(kind)),
        (Value::from("variants"), Value::from(vec![variant])),
    ]
    .into_iter()
    .collect::<serde_yaml_ng::Mapping>();
    plan.add(section.at.key("act_kinds"), vec![entry]);
    plan.own_variants.push(declaration);
}

fn names(list: Option<&Node>) -> impl Iterator<Item = &str> {
    list.into_iter()
        .flat_map(|l| l.items())
        .filter_map(Node::text)
}

fn output_names(execution: &Node) -> Vec<String> {
    execution
        .get("output")
        .into_iter()
        .flat_map(|o| o.items())
        .filter_map(|o| o.get_text("name"))
        .map(str::to_string)
        .collect()
}

/// The outputs the decision `items[index]` yielded without listing them:
/// all that no other item lists and it does not call derived. `None` when it
/// lists its own.
fn rest_outputs(execution: &Node, items: &[Node], index: usize) -> Option<Vec<String>> {
    let own = items.get(index)?;
    if own.get("outputs").is_some() {
        return None;
    }
    let taken: Vec<&str> = items
        .iter()
        .flat_map(|item| names(item.get("outputs")).chain(names(item.get("derived"))))
        .collect();
    let mut rest = output_names(execution);
    rest.retain(|name| !taken.contains(&name.as_str()));
    (!rest.is_empty()).then_some(rest)
}

/// An entry of `requires` is an act of a kind that has to be named, or a
/// provision an input reads.
pub(super) fn requires(plan: &mut Plan<'_>, section: &Section<'_>) {
    let list = section.node.get("requires");
    for (index, entry) in list.iter().flat_map(|l| l.items()).enumerate() {
        let at = section.at.key("requires").index(index);
        match entry.get_text("fact") {
            Some(fact) => plan.block(
                section,
                &at,
                Needs::Modelling,
                format!("a fact is an act of a declared kind, and `{fact}` is no kind"),
                "the kind and the article that defines it (`act_kinds`), with the `parameters` as \
                 its `fields`, `when` as `required_when` of an act, and `after` as a transition",
            ),
            None => plan.block(
                section,
                &at,
                Needs::Modelling,
                "schema v0.10.0 has no `requires`; an article uses another through the `source` of \
                 an input",
                "whether an input reads this provision already; then the entry goes, and otherwise \
                 the article needs that input",
            ),
        }
    }
}

/// The `procedure` block of a regelwerk; its order is said by articles.
pub(super) fn procedure(plan: &mut Plan<'_>, document: &Section<'_>) {
    let list = document.node.get("procedure");
    for index in 0..list.map_or(0, |l| l.items().len()) {
        plan.block(
            document,
            &document.at.key("procedure").index(index),
            Needs::Legal,
            "a procedure is no block any more; the articles that place one act after another \
             compose it",
            "per stage the act it stands for, and the article whose text places it after the \
             previous one (`procedure_transitions` there); the values under `requires` are fields \
             of those acts",
        );
    }
}
