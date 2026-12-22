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
//! - a short name that two other regelwerken declare. A short name names
//!   the kind of its own regelwerk first, so a regelwerk that declares a kind
//!   of the same name as another breaks no one else's references;
//! - a variant no regelwerk declares under `act_variants` for that kind, in
//!   a hook, a transition or an item;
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

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use regelrecht_law_model::{
    ActPattern, Article, ArticleBasedLaw, MachineReadable, Produced, short_kind,
};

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
    /// The variants declared under `act_variants`, per short kind.
    variants: BTreeSet<(&'l str, &'l str)>,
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
                    declared
                        .variants
                        .insert((short_kind(&variant.kind), variant.variant.as_str()));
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
    /// itself when it declares it, else the one regelwerk that does.
    fn owner(&self, from: &'l str, kind: &str) -> Result<&'l str, String> {
        let owners = self
            .kinds
            .get(short_kind(kind))
            .map_or(&[][..], Vec::as_slice);
        if let Some((law, _)) = kind.rsplit_once('#') {
            return owners.iter().copied().find(|o| *o == law).ok_or_else(|| {
                format!("names the kind of act {kind}, which {law} does not declare")
            });
        }
        if owners.contains(&from) {
            return Ok(from);
        }
        match owners {
            [] => Err(format!(
                "names the kind of act {kind}, which no regelwerk declares under `act_kinds`"
            )),
            [owner] => Ok(owner),
            [first, second, ..] => Err(format!(
                "names the kind of act {kind}, which both {first} and {second} declare; name \
                 it in full, as {first}#{kind} or {second}#{kind}"
            )),
        }
    }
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

    /// The owner of `kind`, or `None` after refusing it.
    fn kind(&mut self, kind: &str) -> Option<&'l str> {
        match self.declared.owner(self.law_id, kind) {
            Ok(owner) => Some(owner),
            Err(message) => {
                self.refuse(message);
                None
            }
        }
    }

    fn variant(&mut self, kind: &str, variant: &str) {
        if !self
            .declared
            .variants
            .contains(&(short_kind(kind), variant))
        {
            self.refuse(format!(
                "names the variant {variant} of {kind}, which no regelwerk declares under \
                 `act_variants`"
            ));
        }
    }

    fn pattern(&mut self, pattern: &ActPattern) -> Option<&'l str> {
        let owner = self.kind(pattern.kind());
        if let Some(variant) = pattern.variant() {
            self.variant(pattern.kind(), variant);
        }
        if let Some(character) = pattern.legal_character()
            && !self.declared.characters.contains(character)
        {
            self.refuse(format!(
                "narrows on the legal character {character}, which no act of the set gives"
            ));
        }
        owner
    }

    /// Every name of an act the article refers to; returns the kinds `$act`
    /// can be, as (owner, short kind).
    fn names(&mut self, mr: &'l MachineReadable) -> Vec<(&'l str, &'l str)> {
        let mut acts = Vec::new();
        for hook in mr.hooks.iter().flatten() {
            let Some(kind) = hook.applies_to.kind.as_deref() else {
                continue;
            };
            let pattern = ActPattern::Narrowed(regelrecht_law_model::ActNarrowing {
                kind: kind.to_string(),
                basis: None,
                legal_character: hook.applies_to.legal_character.clone(),
                variant: hook.applies_to.variant.clone(),
            });
            if let Some(owner) = self.pattern(&pattern) {
                acts.push((owner, short_kind(kind)));
            }
        }
        for transition in mr.procedure_transitions.iter().flatten() {
            for pattern in transition.from.iter().chain(transition.to.iter()) {
                self.pattern(pattern);
            }
        }
        let has_hooks = !acts.is_empty();
        for item in items(self.article) {
            let owner = self.kind(&item.item_type);
            if let Some(variant) = item.variant.as_ref().and_then(|v| v.name()) {
                self.variant(&item.item_type, variant);
            }
            if let (Some(owner), false) = (owner, has_hooks) {
                acts.push((owner, short_kind(&item.item_type)));
            }
        }
        acts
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
