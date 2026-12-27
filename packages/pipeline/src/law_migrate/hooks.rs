//! The rules for what names an act performed elsewhere: a hook, a filling of
//! an open term, and a record in a reduction (RFC-062).

use regelrecht_law_model::legacy_kind;
use serde_yaml_ng::{Mapping, Value};

use super::Needs;
use super::acts::is_no_variant;
use super::ledger::Path;
use super::names::Unowned;
use super::plan::{Plan, Section, quoted};
use super::source::{Entry, Node};

/// The kinds of record an address could name before schema v0.10.0.
const RECORD_KINDS: [&str; 6] = [
    "AANVRAAG",
    "BEZWAAR",
    "BEROEP",
    "BESCHIKKING",
    "BESLUIT",
    "UITSPRAAK",
];

/// A key of an address with its value, and the keys of the old filter it
/// comes from.
struct Part {
    /// The relation it stands under, `refers_to` or `leads_to`.
    under: Option<&'static str>,
    key: &'static str,
    value: String,
    from: Vec<&'static str>,
}

impl Part {
    fn new(key: &'static str, value: impl Into<String>, from: &[&'static str]) -> Self {
        Self {
            under: None,
            key,
            value: value.into(),
            from: from.to_vec(),
        }
    }

    fn under(self, relation: Option<&'static str>) -> Self {
        Self {
            under: relation,
            ..self
        }
    }
}

pub(super) fn hooks(plan: &mut Plan<'_>, section: &Section<'_>) {
    let hooks = section.node.get("hooks");
    let hooks_at = section.at.key("hooks");
    for (index, hook) in hooks.iter().flat_map(|h| h.items()).enumerate() {
        let at = hooks_at.index(index).key("applies_to");
        match hook.entry("applies_to") {
            Some(_) if hook.is_flow() => plan.block_flow(section, &at),
            Some(filter) => applies_to(plan, section, filter, &at),
            None => {}
        }
    }
    match reads_an_act(plan, section) {
        Some(true) => parameters_of_a_hook(plan, section),
        Some(false) => {}
        None => {
            if section
                .node
                .get("execution")
                .is_some_and(|e| e.get("parameters").is_some())
            {
                plan.block(
                    section,
                    &section.at.key("execution").key("parameters"),
                    Needs::Set,
                    "this article overrides or fills an article outside the set, and if that one \
                     fires as a hook, these parameters are no longer given a value under their own \
                     name",
                    "give the regelwerk with that article along with `--set`",
                );
            }
        }
    }
}

/// Whether the article reads the act a hook fires on: it is a hook, or it
/// builds on one. `None` when it builds on an
/// article the set does not hold.
fn reads_an_act(plan: &Plan<'_>, section: &Section<'_>) -> Option<bool> {
    if section
        .node
        .get("hooks")
        .is_some_and(|h| !h.items().is_empty())
    {
        return Some(true);
    }
    let mut known = true;
    for target in ["overrides", "implements"]
        .into_iter()
        .filter_map(|key| section.node.get(key))
        .flat_map(|list| list.items())
    {
        let part = |key| target.get_text(key).unwrap_or_default();
        let article = format!("{}#{}", part("law"), part("article"));
        match plan.declared.reads_an_act(&article) {
            Some(true) => return Some(true),
            Some(false) => {}
            None => known = false,
        }
    }
    known.then_some(false)
}

fn parameters_of_a_hook(plan: &mut Plan<'_>, section: &Section<'_>) {
    let parameters_at = section.at.key("execution").key("parameters");
    let parameters = section
        .node
        .get("execution")
        .and_then(|e| e.get("parameters"));
    for (index, parameter) in parameters.iter().flat_map(|p| p.items()).enumerate() {
        let name = parameter.get_text("name").unwrap_or("?");
        plan.block_marked(
            section,
            parameter,
            &parameters_at.index(index),
            format!(
                "a hook, and what overrides or fills it, reads its act as `$act` and is no longer \
                 given a value under its own name, so what fills `{name}` may have changed"
            ),
            &format!(
                "whether `{name}` is a value of the act (`$act.{name}`), of the record it is \
                 about (`$act.refers_to`), or something the act still has to bring along, which \
                 stays a parameter"
            ),
        );
    }
}

fn applies_to(plan: &mut Plan<'_>, section: &Section<'_>, filter: &Entry, at: &Path) {
    let parts = match address(plan, &filter.value) {
        Ok(parts) => parts,
        Err((needs, reason, decide)) => {
            plan.block(section, at, needs, reason, decide);
            return;
        }
    };
    let column = plan.source.column(filter.key.span.start) + 2;
    let mut lines = Vec::new();
    let mut open = None;
    for part in &parts {
        if part.under != open {
            open = part.under;
            lines.extend(open.map(|relation| format!("{relation}:")));
        }
        let indent = if open.is_some() { "  " } else { "" };
        lines.push(format!("{indent}{}: {}", part.key, quoted(&part.value)));
        let to = part.under.map_or_else(|| at.clone(), |r| at.key(r));
        let to = to.key(part.key);
        if part.from.is_empty() {
            plan.add(to, part.value.as_str());
            continue;
        }
        for from in &part.from {
            plan.ledger.moved(at.key(from), to.clone());
            plan.ledger.rewritten(at.key(from), part.value.as_str());
        }
    }
    plan.replace_value(&filter.key, &filter.value, column, &lines);
    if parts.iter().any(|part| part.key == "legal_character") {
        plan.review(
            section,
            at,
            "the old filter had to name a legal character, and the new one keeps it; take it out \
             where the article does not limit itself to it",
        );
    }
}

type Unsettled = (Needs, String, String);

/// The address of the act `filter`, a filter from before schema v0.10.0,
/// fires on.
fn address(plan: &Plan<'_>, filter: &Node) -> Result<Vec<Part>, Unsettled> {
    let known: &[&str] = match filter.get("submission") {
        Some(_) => &["submission", "established_by"],
        None => &["legal_character", "decision_type", "stage", "basis"],
    };
    if let Some(other) = filter.entries().iter().find(|e| !known.contains(&e.name())) {
        return Err(unreadable(&format!(
            "`{}` does not go with the rest",
            other.name()
        )));
    }
    match (
        filter.get_text("submission"),
        filter.get_text("legal_character"),
    ) {
        (Some(kind), None) => {
            let mut parts = vec![Part::new("kind", owned(plan, kind)?, &["submission"])];
            parts.extend(narrowed_article(plan, filter, "established_by"));
            Ok(parts)
        }
        (None, Some(character)) => decision_address(plan, filter, character),
        _ => Err(unreadable("it names neither a decision nor a submission")),
    }
}

fn decision_address(
    plan: &Plan<'_>,
    filter: &Node,
    character: &str,
) -> Result<Vec<Part>, Unsettled> {
    if !matches!(character, "BESCHIKKING" | "UITSPRAAK") {
        return Err((
            Needs::Legal,
            format!(
                "`legal_character: {character}` names no kind of act, so the hook would fire on \
                 nothing"
            ),
            "on which act the article has effect, as the text says it".to_string(),
        ));
    }
    let decision = legacy_kind(character);
    let decision_name = owned(plan, decision)?;
    let stage = filter.get_text("stage").unwrap_or("BESLUIT");
    // Both names stood for the decision itself, whatever its character.
    let on_decision = matches!(stage, "BESLUIT" | "UITSPRAAK");
    // Whose legal character and article the filter gives: that of the act
    // itself, or of the record it is about or leads to.
    let relation = match stage {
        _ if on_decision => None,
        "AANVRAAG" => Some("leads_to"),
        _ => Some("refers_to"),
    };
    let stage_key: &[&str] = match filter.get("stage") {
        Some(_) => &["stage"],
        None => &[],
    };
    // A judgment is a kind of its own; only a decision has a character.
    let character_is_kind = character == decision;
    let mut parts = Vec::new();
    if let Some(relation) = relation {
        parts.push(Part::new("kind", owned(plan, stage)?, stage_key));
        let from: &[&str] = if character_is_kind {
            &["legal_character"]
        } else {
            &[]
        };
        parts.push(Part::new("kind", decision_name.as_str(), from).under(Some(relation)));
    } else {
        let mut from = stage_key.to_vec();
        if character_is_kind {
            from.push("legal_character");
        }
        parts.push(Part::new("kind", decision_name.as_str(), &from));
    }
    let article = narrowed_article(plan, filter, "basis");
    parts.extend(article.map(|part| part.under(relation)));
    if !character_is_kind {
        parts.push(Part::new("legal_character", character, &["legal_character"]).under(relation));
    }
    if let Some(variant) = filter.get_text("decision_type") {
        let name = variant_of_hook(plan, filter, &decision_name, variant)?;
        parts.push(Part::new("variant", name, &["decision_type"]).under(relation));
    }
    Ok(parts)
}

/// The name of `variant` of `kind` for a hook on it.
///
/// Before schema v0.10.0 a filter compared the bare name, so it fired on a
/// grant under any law. Each regelwerk that grants now declares a TOEKENNING
/// of its own, and the hook can name only one of them.
fn variant_of_hook(
    plan: &Plan<'_>,
    filter: &Node,
    kind: &str,
    variant: &str,
) -> Result<String, Unsettled> {
    if is_no_variant(variant) {
        return Err((
            Needs::Legal,
            format!("`{variant}` is no variant of a decision, so the hook would fire on nothing"),
            "on which act the article has effect, as the text says it".to_string(),
        ));
    }
    if variant != "TOEKENNING" {
        return plan
            .declared
            .variant(plan.law, kind, variant)
            .ok_or_else(|| undeclared_variant(kind, variant));
    }
    let Some((law, _)) = filter.get_text("basis").and_then(|b| b.split_once('#')) else {
        return Err((
            Needs::Modelling,
            "the filter fires on a grant under any law, and on schema v0.10.0 a TOEKENNING is \
             that of one regelwerk"
                .to_string(),
            "whose grants the article is about; or, when it is about all of them, a hook on every \
             decision that reads `$act.variant`"
                .to_string(),
        ));
    };
    let own = (kind.to_string(), variant.to_string());
    if law == plan.law {
        plan.own_variants
            .contains(&own)
            .then(|| variant.to_string())
            .ok_or_else(|| {
                (
                    Needs::Modelling,
                    "no article of this regelwerk grants, so the hook would fire on nothing"
                        .to_string(),
                    "which act the hook is about".to_string(),
                )
            })
    } else if plan.declared.declares_variant(law, kind, variant) {
        Ok(format!("{law}#{variant}"))
    } else {
        Err(undeclared_variant(kind, variant))
    }
}

fn undeclared_variant(kind: &str, variant: &str) -> Unsettled {
    (
        Needs::Set,
        format!("no single other regelwerk of the set declares {variant} as a variant of {kind}"),
        "whose variant the hook means; that regelwerk goes to v0.10.0 first, and the hook names \
         the variant in full"
            .to_string(),
    )
}

/// The article under `key` as an address writes it: short for one of the
/// own regelwerk.
fn narrowed_article(plan: &Plan<'_>, filter: &Node, key: &'static str) -> Option<Part> {
    let full = filter.get_text(key)?;
    let own = full
        .strip_prefix(plan.law)
        .and_then(|rest| rest.strip_prefix('#'));
    Some(Part::new("article", own.unwrap_or(full), &[key]))
}

fn owned(plan: &Plan<'_>, kind: &str) -> Result<String, Unsettled> {
    plan.declared.kind(plan.law, kind).map_err(undeclared)
}

/// What a human does when the set does not settle whose kind is meant.
pub(super) fn undeclared(why: Unowned) -> Unsettled {
    match why {
        Unowned::InSet(why) => (
            Needs::Set,
            why,
            "give the regelwerk that defines the kind along with `--set`, on schema v0.10.0; when \
             none defines it, whether the text describes an act at all"
                .to_string(),
        ),
        Unowned::OtherVersion(why) => (
            Needs::Legal,
            why,
            "whether the text of this version defines the kind too; then the article that does \
             declares it under `act_kinds`, and the kind is written short"
                .to_string(),
        ),
    }
}

fn unreadable(why: &str) -> Unsettled {
    (
        Needs::Modelling,
        format!("the filter cannot be read: {why}"),
        "the kind of act the hook fires on, and what narrows it".to_string(),
    )
}

/// An open term a regelwerk on schema v0.10.0 no longer has cannot be filled.
pub(super) fn implements(plan: &mut Plan<'_>, section: &Section<'_>) {
    let fillings = section.node.get("implements");
    for (index, filling) in fillings.iter().flat_map(|f| f.items()).enumerate() {
        let part = |key| filling.get_text(key).unwrap_or_default();
        let (law, article, term) = (part("law"), part("article"), part("open_term"));
        if plan.declared.lacks_open_term(law, article, term) {
            plan.block_marked(
                section,
                filling,
                &section.at.key("implements").index(index),
                format!("{law} on schema v0.10.0 has no open term `{term}` in article {article}"),
                "whether the filling goes, as that of `dag_van_bekendmaking` does (the day of \
                 announcement is the date of the act), or fills another term",
            );
        }
    }
}

/// The records a reduction plays are addressed by an object.
pub(super) fn records(plan: &mut Plan<'_>, section: &Section<'_>) {
    let Some(projection) = section.node.get("projection") else {
        return;
    };
    let at = section.at.key("projection");
    match projection.entry("per") {
        Some(_) if projection.is_flow() => plan.block_flow(section, &at.key("per")),
        Some(per) => record(plan, section, per, &at.key("per")),
        None => {}
    }
    let steps = projection.get("steps");
    for (index, step) in steps.iter().flat_map(|s| s.items()).enumerate() {
        let at = at.key("steps").index(index).key("record");
        match step.entry("record") {
            Some(_) if step.is_flow() => plan.block_flow(section, &at),
            Some(entry) => record(plan, section, entry, &at),
            None => {}
        }
    }
}

fn record(plan: &mut Plan<'_>, section: &Section<'_>, entry: &Entry, at: &Path) {
    let Some(address) = entry.value.text() else {
        return;
    };
    let mut segments = address.splitn(3, '#');
    let (law, number) = (segments.next(), segments.next());
    let article = [law, number]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("#");
    let named = segments
        .next()
        .or_else(|| plan.declared.only_record_of(&article));
    let gives = |kind: &str| {
        RECORD_KINDS.contains(&kind)
            || (plan.declared.knows_kind(kind) && plan.declared.gives(&article, kind))
    };
    let Some(kind) = named.filter(|kind| gives(kind)) else {
        let reason = match named {
            Some(kind) if plan.declared.knows_kind(kind) => format!(
                "{article} gives no {kind} of its own, and then an address names the record it \
                 refers to"
            ),
            Some(fact) => format!("`{fact}` is no kind of act; a fact has a kind on v0.10.0"),
            None => "the address names no kind of act, and the set does not say which one kind of \
                     record the article gives"
                .to_string(),
        };
        let decide = format!(
            "the act: `{{kind: <law>#<KIND>, article: {article}}}`, or with `refers_to` in place \
             of `article` for an act about a record of that article"
        );
        plan.block(section, at, Needs::Modelling, reason, decide);
        return;
    };
    let kind = match plan.declared.kind(plan.law, legacy_kind(kind)) {
        Ok(kind) => kind,
        Err(why) => {
            let (needs, reason, decide) = undeclared(why);
            plan.block(section, at, needs, reason, decide);
            return;
        }
    };
    let column = plan.source.column(entry.key.span.start) + 2;
    let lines = [
        format!("kind: {kind}"),
        format!("article: {}", quoted(&article)),
    ];
    plan.replace_value(&entry.key, &entry.value, column, &lines);
    let new: Mapping = [("kind", kind), ("article", article)]
        .into_iter()
        .map(|(key, value)| (Value::from(key), Value::from(value)))
        .collect();
    plan.ledger.rewritten(at.clone(), new);
}
