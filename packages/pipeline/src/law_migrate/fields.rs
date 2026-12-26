//! The rules for what is no act: units of money, and the lists in which an
//! article says what the format could not express.

use super::Needs;
use super::ledger::Path;
use super::plan::{Plan, Section};
use super::source::{Content, Node};

/// Why a list that no version reads any more is left out.
const GONE: [(&str, &str); 3] = [
    (
        "enables",
        "schema v0.7.0 removed it; what builds on an article follows from the `source` and \
         `implements` of the articles that do",
    ),
    (
        "legal_basis_for",
        "schema v0.4.0 removed it; `implements` of the lower regulation says it",
    ),
    ("structural_choices", "no released schema has it"),
];

pub(super) fn gone(plan: &mut Plan<'_>, section: &Section<'_>) {
    for (key, reason) in GONE {
        plan.drop_entry(section, section.node, &section.at, key, reason);
    }
}

/// Take out the units of money (schema v0.9.0, RFC-055), in every field and
/// constant under `node`.
pub(super) fn money(plan: &mut Plan<'_>, section: &Section<'_>, node: &Node, at: &Path) {
    match &node.content {
        Content::Scalar(_) => {}
        Content::Sequence { items, .. } => {
            for (index, item) in items.iter().enumerate() {
                money(plan, section, item, &at.index(index));
            }
        }
        Content::Mapping { entries, .. } => {
            if let Some(spec) = node.get("type_spec") {
                money_unit(plan, section, node, at, spec);
            }
            for entry in entries {
                money(plan, section, &entry.value, &at.key(entry.name()));
            }
        }
    }
}

/// Take the unit of money off `field`, whose `type_spec` is `spec`. An
/// `eurocent` on an `amount` says nothing more, and on a `number` it makes the
/// field an `amount` (RFC-055, Older schema versions).
fn money_unit(plan: &mut Plan<'_>, section: &Section<'_>, field: &Node, at: &Path, spec: &Node) {
    let spec_at = at.key("type_spec");
    match (spec.get_text("unit"), field.get("type")) {
        (Some("eurocent"), Some(declared))
            if matches!(declared.text(), Some("amount" | "number")) =>
        {
            if declared.text() == Some("number") {
                plan.rewrite(declared, &at.key("type"), "amount");
            }
            let reason =
                "money is the type `amount`, counted in eurocents (schema v0.9.0, RFC-055)";
            if spec.entries().len() == 1 {
                plan.drop_entry(section, field, at, "type_spec", reason);
            } else {
                plan.drop_entry(section, spec, &spec_at, "unit", reason);
            }
        }
        (Some("eurocent"), _) => {
            plan.block(
                section,
                &spec_at.key("unit"),
                Needs::Modelling,
                "`eurocent` on a value that is declared neither `amount` nor `number`; schema \
                 v0.9.0 has no units of money",
                "whether the value is money, and then its `type: amount`",
            );
            plan.blocked.push(at.clone());
        }
        (Some("euro"), _) => {
            plan.block(
                section,
                &spec_at.key("unit"),
                Needs::Modelling,
                "schema v0.9.0 has no unit `euro`: an `amount` is counted in eurocents",
                "the value in eurocents, and every calculation that reads it",
            );
            // The schema holds the unit against the type of the field.
            plan.blocked.push(at.clone());
        }
        _ => {}
    }
}

/// `untranslatables` become `markings` (schema v0.7.0, RFC-031). A marking
/// needs more than an untranslatable had, and nothing in the old item says it.
pub(super) fn markings(plan: &mut Plan<'_>, section: &Section<'_>) {
    let Some(entry) = section.node.entry("untranslatables") else {
        return;
    };
    let from = section.at.key("untranslatables");
    let to = section.at.key("markings");
    plan.edits.replace(entry.key.span.clone(), "markings");
    plan.ledger.moved(from.clone(), to.clone());
    for (index, item) in entry.value.items().iter().enumerate() {
        marking(plan, section, item, &from.index(index), &to.index(index));
    }
}

fn marking(plan: &mut Plan<'_>, section: &Section<'_>, item: &Node, from: &Path, to: &Path) {
    let renamed = [
        ("construct", "about"),
        ("suggestion", "resolved_by"),
        ("blocks", "target"),
        ("kind", "resolution"),
    ];
    for (old, new) in renamed {
        let Some(entry) = item.entry(old) else {
            continue;
        };
        if old == "kind" {
            let resolution = match entry.value.text() {
                Some("engine_operation") => "operation",
                Some("model_form") => "model",
                // Left as it is, for the blocker below.
                _ => continue,
            };
            plan.rewrite(&entry.value, &from.key(old), resolution);
        }
        plan.edits.replace(entry.key.span.clone(), new);
        plan.ledger.moved(from.key(old), to.key(new));
    }
    for (old, new, reason, decide) in MARKING_NEEDS {
        let present = match old {
            "kind" => matches!(item.get_text(old), Some("engine_operation" | "model_form")),
            _ => item.get(old).is_some(),
        };
        if !present {
            plan.block(section, &from.key(new), Needs::Modelling, reason, decide);
        }
    }
}

/// Per field a marking requires: its old name, its new one, why it cannot be
/// derived when the old item lacks it, and what a human then says.
const MARKING_NEEDS: [(&str, &str, &str, &str); 6] = [
    (
        "construct",
        "about",
        "the item has no `construct`",
        "which construct of the article the format cannot express",
    ),
    (
        "kind",
        "resolution",
        "the item does not say what has to change before the construct fits",
        "`operation` when an operation is missing, `model` when the format has no shape for it; \
         a norm that another regulation fills is an `open_terms` entry instead",
    ),
    (
        "reason",
        "reason",
        "the item has no `reason`, and `suggestion` says what would help, not why it does not fit",
        "why the construct does not fit the format",
    ),
    (
        "suggestion",
        "resolved_by",
        "the item has no `suggestion`, and `reason` says why it does not fit, not what would help",
        "the change that would resolve it",
    ),
    (
        "blocks",
        "target",
        "the item does not say which values the article cannot give because of it",
        "the names of those outputs, inputs or parameters, or an empty list when the article is \
         otherwise worked out",
    ),
    (
        "legal_text_excerpt",
        "legal_text_excerpt",
        "the item does not quote the article",
        "the words of the article it is about",
    ),
];

/// A `norm_gaps` item (a draft of schema v0.7.0) is an open term without a
/// name and a type.
pub(super) fn norm_gaps(plan: &mut Plan<'_>, section: &Section<'_>) {
    let Some(gaps) = section.node.get("norm_gaps") else {
        return;
    };
    for index in 0..gaps.items().len() {
        plan.block(
            section,
            &section.at.key("norm_gaps").index(index),
            Needs::Modelling,
            "schema v0.7.0 has `open_terms` in its place, and a norm gap has no `id` and no `type`",
            "an entry under `open_terms`: the `id` that `implements` binds to, the `type` of the \
             value, and `norm` as its `description`",
        );
    }
}
