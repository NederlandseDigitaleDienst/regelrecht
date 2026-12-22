//! The names of acts a set of regelwerken refers to, held against what the
//! set declares (schema v0.10.0, RFC-062).
//!
//! The schema sees one file and cannot know which kinds of act another
//! regelwerk declares, so this check runs over a set: `just validate` runs
//! it over the tree each given file belongs to. It refuses:
//!
//! - a kind no regelwerk of the set declares, in a hook, a transition or an
//!   item under `acts`, and a full name `<law>#<KIND>` whose law does not
//!   declare it;
//! - a short name the regelwerk does not declare itself. A kind or variant
//!   of another regelwerk is always written in full, `<law>#<NAME>`, also
//!   when one regelwerk of the set declares it: a regelwerk added later
//!   that declares the same name, or a change in the other, would
//!   otherwise change what the name means without this regelwerk
//!   changing. The loader refuses such a name as well
//!   ([`short_names_not_declared`]);
//! - a variant no regelwerk declares under `act_variants` for that kind, in
//!   a hook, a transition or an item, and a full name `<law>#<VARIANT>`
//!   whose law does not declare it;
//! - a narrowing on a legal character that no item of the set gives;
//! - `$act.<field>` where the act holds no such field: not a field of its
//!   kind, not a parameter of an article that performs an act of that kind
//!   or of the article itself, and not a key `$act` reads of its own;
//! - `$act.refers_to.<name>`, also down a chain
//!   (`$act.refers_to.refers_to.<name>`), where no record of the set can
//!   hold `<name>`: not a field of a kind, not a parameter of an article,
//!   and not an output of one. Which record the chain reaches depends on
//!   what the cell records, so only a name nothing holds is refused here;
//!   at run time the trace says where a chain breaks.
//!
//! A misspelt name otherwise loads and makes a hook fire on nothing: a hook
//! on `BEKENDMAKNG` gives no period for deciding, and says nothing.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use regelrecht_law_model::{Article, ArticleBasedLaw, MachineReadable, Produced, short_kind};

use crate::load_check::ACT_NAMES;

/// A name of an act a regelwerk refers to that the set does not declare,
/// or declares twice.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ActNameError {
    pub law_id: String,
    pub article: String,
    pub message: String,
}

impl fmt::Display for ActNameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "law '{}' article {}: {}",
            self.law_id, self.article, self.message
        )
    }
}

/// What the set declares and gives, collected once.
struct Declared<'l> {
    /// Per short kind name, the regelwerken that declare it.
    kinds: BTreeMap<&'l str, Vec<&'l str>>,
    /// Per (regelwerk, short kind), the fields of the kind.
    fields: BTreeMap<(&'l str, &'l str), Vec<&'l str>>,
    /// The variants declared under `act_variants`: per regelwerk, the
    /// short kind and the variant.
    variants: BTreeSet<(&'l str, &'l str, &'l str)>,
    /// The legal characters items of the set give.
    characters: BTreeSet<&'l str>,
    /// Per short kind, the parameters of the articles that list an item of
    /// it: what `$act` holds beyond the fields of the kind.
    performed_with: BTreeMap<&'l str, BTreeSet<&'l str>>,
    /// Every name a record of the set can hold: the fields of every kind,
    /// and the parameters and outputs of every article.
    holdable: BTreeSet<&'l str>,
}

fn sections(law: &ArticleBasedLaw) -> impl Iterator<Item = (&Article, &MachineReadable)> {
    law.articles
        .iter()
        .filter_map(|a| a.machine_readable.as_ref().map(|mr| (a, mr)))
}

fn items(article: &Article) -> impl Iterator<Item = &regelrecht_law_model::ProducedItem> {
    article.get_produced().into_iter().filter_map(|p| match p {
        Produced::Item(item) => Some(item),
        Produced::Object(_) => None,
    })
}

impl<'l> Declared<'l> {
    fn new(laws: &[&'l ArticleBasedLaw]) -> Self {
        let mut declared = Declared {
            kinds: BTreeMap::new(),
            fields: BTreeMap::new(),
            variants: BTreeSet::new(),
            characters: BTreeSet::new(),
            performed_with: BTreeMap::new(),
            holdable: BTreeSet::new(),
        };
        for law in laws {
            for (article, mr) in sections(law) {
                let parameters = article.get_parameters().iter().map(|p| p.name.as_str());
                declared.holdable.extend(parameters);
                declared.holdable.extend(article.get_output_names());
                for kind in mr.act_kinds.iter().flatten() {
                    let fields = kind.fields.iter().flatten().map(|f| f.name.as_str());
                    declared.holdable.extend(fields);
                    let owners = declared.kinds.entry(kind.kind.as_str()).or_default();
                    if !owners.contains(&law.id.as_str()) {
                        owners.push(law.id.as_str());
                    }
                    let names = kind.fields.iter().flatten().map(|f| f.name.as_str());
                    declared
                        .fields
                        .entry((law.id.as_str(), kind.kind.as_str()))
                        .or_default()
                        .extend(names);
                }
                for variant in mr.act_variants.iter().flatten() {
                    declared.variants.insert((
                        law.id.as_str(),
                        short_kind(&variant.kind),
                        variant.variant.as_str(),
                    ));
                }
                for item in items(article) {
                    if let Some(character) = &item.legal_character {
                        declared.characters.insert(character);
                    }
                    let parameters = article.get_parameters().iter().map(|p| p.name.as_str());
                    declared
                        .performed_with
                        .entry(short_kind(&item.item_type))
                        .or_default()
                        .extend(parameters);
                }
            }
        }
        declared
    }

    /// The regelwerk that owns the kind `kind` as `from` names it: the law
    /// of a full name, which must declare it; for a short name, `from`
    /// itself, which must declare it.
    fn owner(&self, from: &'l str, kind: &str) -> Result<&'l str, String> {
        let short = short_kind(kind);
        let owners = self.kinds.get(short).map_or(&[][..], Vec::as_slice);
        let named = kind.rsplit_once('#').map_or(from, |(law, _)| law);
        owners
            .iter()
            .copied()
            .find(|o| *o == named)
            .ok_or_else(|| undeclared("kind of act", kind, named, from, owners))
    }

    /// Refuse a variant that `from` names as `variant` of the kind `kind`,
    /// or of whatever kind the record has where `kind` is `None` (a hook or
    /// a transition), unless the regelwerk the name points to declares it.
    fn variant_owner(&self, from: &str, kind: Option<&str>, variant: &str) -> Result<(), String> {
        let short = short_name(variant);
        let named = variant.rsplit_once('#').map_or(from, |(law, _)| law);
        let of_kind = |k: &str| kind.is_none_or(|kind| short_kind(kind) == k);
        let owners: Vec<&str> = self
            .variants
            .iter()
            .filter(|(_, k, v)| of_kind(k) && *v == short)
            .map(|(law, _, _)| *law)
            .collect();
        if owners.contains(&named) {
            return Ok(());
        }
        let what = kind.map_or("variant".to_string(), |kind| format!("variant of {kind}"));
        Err(undeclared(&what, variant, named, from, &owners))
    }
}

/// The short part of a name of a kind or a variant: `TOEKENNING` for
/// `besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw#TOEKENNING`
/// and for `TOEKENNING` itself.
pub(crate) fn short_name(name: &str) -> &str {
    short_kind(name)
}

/// Why `from` may not write `name`: the regelwerk `named` it points to,
/// `from` itself for a short name, does not declare it. Names the full
/// names that would do, one per regelwerk in `owners` that declares it.
pub(crate) fn undeclared(
    what: &str,
    name: &str,
    named: &str,
    from: &str,
    owners: &[&str],
) -> String {
    let short = short_name(name);
    let full: Vec<String> = owners.iter().map(|o| format!("`{o}#{short}`")).collect();
    let declared_by = match owners {
        [] => "no regelwerk declares it".to_string(),
        [one] => format!("{one} declares it"),
        several => format!("{} declare it", several.join(" and ")),
    };
    if name.contains('#') {
        let instead = if full.is_empty() {
            String::new()
        } else {
            format!("; write {}", full.join(" or "))
        };
        return format!(
            "names the {what} {name}, which {named} does not declare: {declared_by}{instead}"
        );
    }
    if full.is_empty() {
        return format!(
            "names the {what} {name}, which {from} does not declare, and no regelwerk declares it"
        );
    }
    format!(
        "names the {what} {name}, which {from} does not declare itself: {declared_by}. A name \
         of another regelwerk is written in full, as {}",
        full.join(" or ")
    )
}

/// The checks of one article, with the errors it finds.
struct ArticleCheck<'d, 'l> {
    declared: &'d Declared<'l>,
    law_id: &'l str,
    article: &'l Article,
    errors: Vec<ActNameError>,
}

impl<'l> ArticleCheck<'_, 'l> {
    fn refuse(&mut self, message: String) {
        self.errors.push(ActNameError {
            law_id: self.law_id.to_string(),
            article: self.article.number.clone(),
            message,
        });
    }

    /// Refuse `kind` unless the regelwerk its name points to declares it.
    fn kind(&mut self, kind: &str) {
        if let Err(message) = self.declared.owner(self.law_id, kind) {
            self.refuse(message);
        }
    }

    fn variant(&mut self, kind: Option<&str>, variant: &str) {
        if let Err(message) = self.declared.variant_owner(self.law_id, kind, variant) {
            self.refuse(message);
        }
    }

    /// The legal character `character` a hook or a transition narrows on,
    /// refused when no item of the set gives it.
    fn character(&mut self, character: Option<&str>) {
        if let Some(character) = character
            && !self.declared.characters.contains(character)
        {
            self.refuse(format!(
                "narrows on the legal character {character}, which no act of the set gives"
            ));
        }
    }

    /// Every name of an act the article refers to; returns the kinds `$act`
    /// can be, as (owner, short kind).
    fn names(&mut self, mr: &'l MachineReadable) -> Vec<(&'l str, &'l str)> {
        for written in names_written(self.article, mr) {
            self.kind(written.kind);
            if let Some(variant) = written.variant {
                let kind = (!written.of_record).then_some(written.kind);
                self.variant(kind, &variant);
            }
        }
        for hook in mr.hooks.iter().flatten() {
            self.character(hook.applies_to.legal_character.as_deref());
        }
        for transition in mr.procedure_transitions.iter().flatten() {
            for pattern in transition.from.iter().chain(transition.to.iter()) {
                self.character(pattern.legal_character());
            }
        }
        // `$act` is the act a hook fires on, or failing a hook the act of
        // an item of the article.
        let hooked: Vec<&'l str> = mr
            .hooks
            .iter()
            .flatten()
            .filter_map(|hook| hook.applies_to.kind.as_deref())
            .collect();
        let kinds: Vec<&'l str> = if hooked.is_empty() {
            items(self.article)
                .map(|item| item.item_type.as_str())
                .collect()
        } else {
            hooked
        };
        kinds
            .into_iter()
            .filter_map(|kind| {
                let owner = self.declared.owner(self.law_id, kind).ok()?;
                Some((owner, short_kind(kind)))
            })
            .collect()
    }

    /// Refuse `$act.refers_to.<name>`, also down a chain, where no record of
    /// the set can hold the name. This needs no kind of `$act`, so it holds
    /// for every article that reads it: a hook, and also an article that
    /// fills one of a hook's open terms or overrides its output, which read
    /// the same `$act`.
    fn referred_names(&mut self, mr: &MachineReadable) {
        let mut referred = BTreeSet::new();
        if let Ok(value) = serde_json::to_value(mr) {
            referred_reads(&value, &mut referred);
        }
        for path in referred {
            let name = path.rsplit('.').next().unwrap_or(&path);
            if !self.declared.holdable.contains(name) {
                self.refuse(format!(
                    "reads `${path}`, but no record of the set holds `{name}`: no kind \
                     declares it as a field, and no article as a parameter or an output"
                ));
            }
        }
    }

    /// Refuse `$act.<field>` where none of `acts` holds the field.
    fn act_fields(&mut self, mr: &MachineReadable, acts: &[(&str, &str)]) {
        let mut read = BTreeSet::new();
        if let Ok(value) = serde_json::to_value(mr) {
            act_reads(&value, &mut read);
        }
        let own = self
            .article
            .get_parameters()
            .iter()
            .map(|p| p.name.as_str());
        let mut held: BTreeSet<&str> = own.chain(ACT_NAMES).collect();
        for (owner, kind) in acts {
            let fields = self.declared.fields.get(&(*owner, *kind));
            held.extend(fields.into_iter().flatten().copied());
            let performed = self.declared.performed_with.get(kind);
            held.extend(performed.into_iter().flatten().copied());
        }
        for field in read {
            if !held.contains(field.as_str()) {
                let kinds: Vec<&str> = acts.iter().map(|(_, k)| *k).collect();
                self.refuse(format!(
                    "reads `$act.{field}`, which an act of {} does not hold",
                    kinds.join(" or ")
                ));
            }
        }
    }
}

/// The fields `value` reads as `$act.<field>`, anywhere in it.
fn act_reads(value: &serde_json::Value, read: &mut BTreeSet<String>) {
    match value {
        serde_json::Value::String(s) => {
            if let Some(rest) = s.strip_prefix("$act.") {
                let field = rest.split('.').next().unwrap_or(rest);
                read.insert(field.to_string());
            }
        }
        serde_json::Value::Array(values) => values.iter().for_each(|v| act_reads(v, read)),
        serde_json::Value::Object(map) => map.values().for_each(|v| act_reads(v, read)),
        _ => {}
    }
}

/// The paths `value` reads down `$act.refers_to`, to the first name that is
/// no `refers_to`: `act.refers_to.refers_to.<name>`. A path to a key every
/// record value carries (`basis`, `outputs`) is left out, and so is one to a
/// key only the decision an announcement concerns carries (`kind`,
/// `variant`, `fields`, `findings`, `taken_on`), one step down.
fn referred_reads(value: &serde_json::Value, read: &mut BTreeSet<String>) {
    match value {
        serde_json::Value::String(s) => {
            let Some(mut rest) = s.strip_prefix("$act.refers_to.") else {
                return;
            };
            let mut path = "act.refers_to".to_string();
            while let Some(next) = rest.strip_prefix("refers_to.") {
                path.push_str(".refers_to");
                rest = next;
            }
            let name = rest.split('.').next().unwrap_or(rest);
            // Keys a record value carries, not names it holds. Only the
            // decision one step down, as an announcement concerns it,
            // carries its kind, variant, fields and findings.
            let carried = matches!(name, "basis" | "outputs" | "refers_to")
                || (path == "act.refers_to"
                    && matches!(
                        name,
                        "kind" | "variant" | "fields" | "findings" | "taken_on"
                    ));
            if !carried {
                read.insert(format!("{path}.{name}"));
            }
        }
        serde_json::Value::Array(values) => values.iter().for_each(|v| referred_reads(v, read)),
        serde_json::Value::Object(map) => map.values().for_each(|v| referred_reads(v, read)),
        _ => {}
    }
}

/// A short name of a kind of act or of a variant that a regelwerk writes
/// without declaring it itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShortName<'l> {
    /// The article that writes it.
    pub(crate) article: &'l str,
    /// The kind, as written; for a variant the kind it is a variant of.
    pub(crate) kind: &'l str,
    /// The variant, when the name is one.
    pub(crate) variant: Option<Cow<'l, str>>,
    /// Whether the variant is that of the record the act concerns, of
    /// whatever kind, rather than a variant of `kind`.
    pub(crate) of_record: bool,
}

/// A name of a kind of act as written, with the name of a variant where
/// one is written beside it.
struct Written<'l> {
    kind: &'l str,
    variant: Option<Cow<'l, str>>,
    /// Whether the variant is that of the record the act concerns, as in a
    /// hook or a transition: for an application or an announcement the
    /// decision's, of a kind the name does not say. Otherwise it is a
    /// variant of `kind`.
    of_record: bool,
}

/// The names of kinds and variants `article` writes (`mr` its section): in
/// a hook, a transition, an item under `acts` and the kind of an entry
/// under `act_variants`. For a variant that follows from an output
/// (`variant: $<output>`), the names its action can give
/// ([`output_variants`]).
fn names_written<'l>(article: &'l Article, mr: &'l MachineReadable) -> Vec<Written<'l>> {
    let mut names: Vec<Written<'l>> = Vec::new();
    let mut push = |kind: &'l str, variant: Option<Cow<'l, str>>, of_record: bool| {
        names.push(Written {
            kind,
            variant,
            of_record,
        });
    };
    for hook in mr.hooks.iter().flatten() {
        if let Some(kind) = hook.applies_to.kind.as_deref() {
            let variant = hook.applies_to.variant.as_deref().map(Cow::Borrowed);
            push(kind, variant, true);
        }
    }
    for transition in mr.procedure_transitions.iter().flatten() {
        for pattern in transition.from.iter().chain(transition.to.iter()) {
            push(pattern.kind(), pattern.variant().map(Cow::Borrowed), true);
        }
    }
    for variant in mr.act_variants.iter().flatten() {
        push(variant.kind.as_str(), None, false);
    }
    for item in items(article) {
        let kind = item.item_type.as_str();
        match item.variant.as_ref() {
            Some(variant) => match variant.output() {
                Some(output) => {
                    for name in output_variants(mr, output) {
                        push(kind, Some(Cow::Owned(name)), false);
                    }
                }
                None => push(kind, Some(Cow::Borrowed(&variant.0)), false),
            },
            None => push(kind, None, false),
        }
    }
    names
}

/// The names of a variant the action that sets `output` can give: the
/// string literal it writes as its `value`, or as the `then` of a case or
/// the `default`, such as TOEKENNING and AFWIJZING of an `IF`. A variant an
/// output takes from elsewhere, such as an input, is not known before it
/// runs and is not among them.
fn output_variants(mr: &MachineReadable, output: &str) -> Vec<String> {
    let mut names = Vec::new();
    let actions = mr
        .execution
        .iter()
        .flat_map(|e| e.actions.iter().flatten())
        .filter(|a| a.output.as_deref() == Some(output));
    for action in actions {
        if let Some(value) = serde_json::to_value(action)
            .ok()
            .and_then(|a| a.get("value").cloned())
        {
            literals_under(&value, &mut names);
        }
    }
    names
}

/// The string literals `value` can give as its result: itself when it is
/// one that is no reference (`$...`), and those of the `then` of each case
/// and of the `default` of an `IF` or `SWITCH`, at any depth. A literal in a
/// condition is compared, not given, and is not among them.
fn literals_under(value: &serde_json::Value, names: &mut Vec<String>) {
    match value {
        serde_json::Value::String(text) if !text.starts_with('$') => {
            if !names.contains(text) {
                names.push(text.clone());
            }
        }
        serde_json::Value::Object(map) => {
            for case in map
                .get("cases")
                .and_then(|c| c.as_array())
                .into_iter()
                .flatten()
            {
                if let Some(then) = case.get("then") {
                    literals_under(then, names);
                }
            }
            if let Some(default) = map.get("default") {
                literals_under(default, names);
            }
        }
        _ => {}
    }
}

/// The regelwerken whose kind of act `short` the regelwerk `law` names in
/// full somewhere, as `<law>#<short>`: what an address or a caller on its
/// behalf means by the short name, where `law` does not declare it itself.
pub(crate) fn owners_named_in_full<'l>(law: &'l ArticleBasedLaw, short: &str) -> Vec<&'l str> {
    let mut owners: Vec<&str> = Vec::new();
    for (article, mr) in sections(law) {
        for Written { kind, .. } in names_written(article, mr) {
            if let Some((owner, name)) = kind.rsplit_once('#')
                && name == short
                && !owners.contains(&owner)
            {
                owners.push(owner);
            }
        }
    }
    owners
}

/// The short names of kinds and variants a regelwerk on schema v0.10.0
/// writes without declaring them itself (RFC-062). A name of another
/// regelwerk is written in full; the loader refuses a short one, since what
/// it means would otherwise depend on which other regelwerken are loaded.
/// This needs only the regelwerk itself, so it holds whatever else is
/// loaded.
pub(crate) fn short_names_not_declared(law: &ArticleBasedLaw) -> Vec<ShortName<'_>> {
    if !law.derives_roles() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for (article, mr) in sections(law) {
        for Written {
            kind,
            variant,
            of_record,
        } in names_written(article, mr)
        {
            if !kind.contains('#') && !law.declares_kind(kind) {
                found.push(ShortName {
                    article: &article.number,
                    kind,
                    variant: None,
                    of_record,
                });
            }
            if let Some(variant) = variant.filter(|v| !v.contains('#'))
                && !law.declares_variant((!of_record).then_some(kind), &variant)
            {
                found.push(ShortName {
                    article: &article.number,
                    kind,
                    variant: Some(variant),
                    of_record,
                });
            }
        }
    }
    found
}

/// The names of acts the regelwerken on schema v0.10.0 in `laws` refer to
/// that `laws` does not declare, or declares twice; see the module.
pub fn act_name_errors(laws: &[&ArticleBasedLaw]) -> Vec<ActNameError> {
    let declared = Declared::new(laws);
    let mut errors = Vec::new();
    for law in laws.iter().filter(|law| law.derives_roles()) {
        for (article, mr) in sections(law) {
            let mut check = ArticleCheck {
                declared: &declared,
                law_id: &law.id,
                article,
                errors: Vec::new(),
            };
            let acts = check.names(mr);
            // Only where every kind `$act` can be is known: an unknown kind
            // is refused already, and would make every field look unknown.
            if !acts.is_empty() && check.errors.is_empty() {
                check.act_fields(mr, &acts);
            }
            check.referred_names(mr);
            errors.append(&mut check.errors);
        }
    }
    errors.sort();
    errors.dedup();
    errors
}
