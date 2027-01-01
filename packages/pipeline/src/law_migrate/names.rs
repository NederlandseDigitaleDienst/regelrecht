//! What the regelwerken around a migrated one declare: kinds of act and their
//! variants, the acts of an article, and the open terms (RFC-062).
//!
//! Schema v0.10.0 names a kind of another regelwerk in full, so one file does
//! not say what `BESCHIKKING` becomes: the set it runs in does.

use std::collections::{BTreeMap, BTreeSet};

use regelrecht_engine::article::{ArticleBasedLaw, LawLoad};
use regelrecht_law_model::{ActPatterns, ArticleFact, legacy_kind, short_kind};

/// Why a set does not settle whose kind of act a name means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Unowned {
    /// None or several regelwerken declare it.
    InSet(String),
    /// Another version of the regelwerk itself declares it, this one cannot.
    OtherVersion(String),
}

/// What an article is to a hook.
#[derive(Debug, Clone, Default)]
struct HookPlace {
    fires: bool,
    /// The articles it overrides or whose open terms it fills.
    builds_on: BTreeSet<String>,
}

/// The kinds, variants, acts and open terms of a set of regelwerken.
#[derive(Debug, Clone, Default)]
pub struct Declared {
    /// Per short name of a kind, the regelwerken that declare it.
    kinds: BTreeMap<String, BTreeSet<String>>,
    /// The variants, each with the full name of its kind and its regelwerk.
    variants: BTreeSet<(String, String, String)>,
    /// Per `<law>#<article>`, the short kinds of the records it gives.
    records: BTreeMap<String, BTreeSet<String>>,
    /// Per article with a model, `<law>#<article>`.
    hooks: BTreeMap<String, HookPlace>,
    /// The transitions between acts of any article, as full names of kinds.
    transitions: BTreeSet<(String, String)>,
    /// Per regelwerk on schema v0.10.0, its open terms as (article, id).
    open_terms: BTreeMap<String, BTreeSet<(String, String)>>,
}

impl Declared {
    /// Add what the regelwerk in `yaml` declares.
    ///
    /// # Errors
    ///
    /// When the engine cannot read a text with a model; it then adds nothing.
    pub fn add(&mut self, yaml: &str) -> Result<(), String> {
        // Most of a large corpus is text without a model.
        if !yaml.contains("machine_readable") {
            return Ok(());
        }
        let law = ArticleBasedLaw::from_yaml_str(yaml).map_err(|e| e.to_string())?;
        if law.derives_roles() {
            self.open_terms.entry(law.id.clone()).or_default();
        }
        for article in &law.articles {
            let Some(section) = &article.machine_readable else {
                continue;
            };
            let place = self
                .hooks
                .entry(format!("{}#{}", law.id, article.number))
                .or_default();
            place.fires |= section.hooks.iter().flatten().next().is_some();
            let overridden = section.overrides.iter().flatten();
            let filled = section.implements.iter().flatten();
            place.builds_on.extend(
                overridden
                    .map(|o| format!("{}#{}", o.law, o.article))
                    .chain(filled.map(|i| format!("{}#{}", i.law, i.article))),
            );
            for kind in section.declared_kinds() {
                self.kinds
                    .entry(kind.name().to_string())
                    .or_default()
                    .insert(law.id.clone());
            }
            for (kind, variant) in section.declared_variants() {
                self.variants
                    .insert((full(&law.id, kind), variant.to_string(), law.id.clone()));
            }
            for transition in section.procedure_transitions.iter().flatten() {
                let kinds = |acts: &ActPatterns| -> Vec<String> {
                    // An act of one article orders nothing for the others.
                    acts.iter()
                        .filter(|act| act.article.is_none())
                        .map(|act| full(&law.id, &act.kind))
                        .collect()
                };
                for from in kinds(&transition.from) {
                    let to = kinds(&transition.to).into_iter();
                    self.transitions.extend(to.map(|to| (from.clone(), to)));
                }
            }
            let records = self
                .records
                .entry(format!("{}#{}", law.id, article.number))
                .or_default();
            let kinds = article
                .get_produced()
                .into_iter()
                .filter_map(|act| act.kind());
            records.extend(kinds.map(|kind| legacy_kind(short_kind(kind)).to_string()));
            records.extend(section.fact_entries().iter().filter_map(fact_name));
            if let Some(terms) = self.open_terms.get_mut(&law.id) {
                let own = section.open_terms.iter().flatten();
                terms.extend(own.map(|term| (article.number.clone(), term.id.clone())));
            }
        }
        Ok(())
    }

    /// The name by which regelwerk `own`, on an older schema, writes the kind
    /// `short` of another regelwerk: in full. It declares none itself, since
    /// only schema v0.10.0 lets it.
    ///
    /// # Errors
    ///
    /// Why the set does not settle it.
    pub(super) fn kind(&self, own: &str, short: &str) -> Result<String, Unowned> {
        let owners: Vec<&str> = self
            .kinds
            .get(short)
            .into_iter()
            .flatten()
            .map(String::as_str)
            .collect();
        if owners.contains(&own) {
            return Err(Unowned::OtherVersion(format!(
                "another version of {own} declares the kind of act {short}, and this one does not"
            )));
        }
        match owners.as_slice() {
            [owner] => Ok(format!("{owner}#{short}")),
            [] => Err(Unowned::InSet(format!(
                "no regelwerk of the set declares the kind of act {short} under `act_kinds`"
            ))),
            several => Err(Unowned::InSet(format!(
                "{} each declare a kind of act {short}",
                several.join(" and ")
            ))),
        }
    }

    /// The name of `variant` of the kind with the full name `kind`, when one
    /// regelwerk of the set other than `own` declares it.
    pub(super) fn variant(&self, own: &str, kind: &str, variant: &str) -> Option<String> {
        let mut owners = self
            .variants
            .iter()
            .filter(|(k, v, _)| k == kind && v == variant)
            .map(|(_, _, law)| law.as_str());
        match (owners.next(), owners.next()) {
            (Some(owner), None) if owner != own => Some(format!("{owner}#{variant}")),
            _ => None,
        }
    }

    /// Whether `law` declares `variant` of the kind with the full name `kind`.
    pub(super) fn declares_variant(&self, law: &str, kind: &str, variant: &str) -> bool {
        self.variants
            .contains(&(kind.to_string(), variant.to_string(), law.to_string()))
    }

    /// Whether an act of kind `to` follows one of kind `from` under any
    /// article; both are full names.
    pub(super) fn orders(&self, from: &str, to: &str) -> bool {
        self.transitions
            .contains(&(from.to_string(), to.to_string()))
    }

    /// Whether a regelwerk of the set declares the kind `short`.
    pub(super) fn knows_kind(&self, short: &str) -> bool {
        self.kinds.contains_key(short)
    }

    /// Whether `article` (`<law>#<article>`) gives records of the kind `short`.
    pub(super) fn gives(&self, article: &str, short: &str) -> bool {
        self.records.get(article).is_some_and(|k| k.contains(short))
    }

    /// The one kind of record `article` (`<law>#<article>`) gives, when it
    /// gives one.
    pub(super) fn only_record_of(&self, article: &str) -> Option<&str> {
        let mut kinds = self.records.get(article)?.iter();
        let only = kinds.next()?;
        kinds.next().is_none().then_some(only)
    }

    /// Whether `article` (`<law>#<article>`) reads the act a hook fires on: it
    /// is one, or it overrides or fills one, directly or by way of another.
    /// `None` when that runs through an article the set does not hold.
    pub(super) fn reads_an_act(&self, article: &str) -> Option<bool> {
        let mut seen = BTreeSet::new();
        let mut open = vec![article];
        let mut known = true;
        while let Some(article) = open.pop() {
            if !seen.insert(article) {
                continue;
            }
            match self.hooks.get(article) {
                Some(place) if place.fires => return Some(true),
                Some(place) => open.extend(place.builds_on.iter().map(String::as_str)),
                None => known = false,
            }
        }
        known.then_some(false)
    }

    /// Whether the set holds `law` on schema v0.10.0 and `article` of it has
    /// no open term `term`.
    pub(super) fn lacks_open_term(&self, law: &str, article: &str, term: &str) -> bool {
        self.open_terms
            .get(law)
            .is_some_and(|terms| !terms.contains(&(article.to_string(), term.to_string())))
    }
}

/// The full name of the kind that regelwerk `law` writes as `kind`.
fn full(law: &str, kind: &str) -> String {
    if kind.contains('#') {
        kind.to_string()
    } else {
        format!("{law}#{kind}")
    }
}

/// The name a record of `fact` has in an address.
fn fact_name(fact: &ArticleFact) -> Option<String> {
    fact.kind.clone().or_else(|| fact.fact.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn law(id: &str, machine_readable: &str) -> String {
        format!(
            "$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json\n\
             $id: {id}\nregulatory_layer: WET\npublication_date: '2026-01-01'\narticles:\n  - number: '1'\n    text: Een zin.\n    url: https://example.org\n    machine_readable:\n{machine_readable}"
        )
    }

    fn set(laws: &[String]) -> Declared {
        let mut declared = Declared::default();
        for law in laws {
            declared.add(law).expect("a readable regelwerk");
        }
        declared
    }

    #[test]
    fn a_kind_of_another_regelwerk_is_named_in_full() {
        let declared = set(&[law(
            "algemene_wet",
            "      act_kinds:\n        - kind: BESLUIT\n",
        )]);
        assert_eq!(
            declared.kind("andere_wet", "BESLUIT"),
            Ok("algemene_wet#BESLUIT".into())
        );
        assert!(matches!(
            declared.kind("andere_wet", "BEROEP"),
            Err(Unowned::InSet(why)) if why.contains("no regelwerk of the set")
        ));
        // This version is on an older schema, so it is not the one that does.
        assert!(matches!(
            declared.kind("algemene_wet", "BESLUIT"),
            Err(Unowned::OtherVersion(_))
        ));
    }

    #[test]
    fn a_kind_two_regelwerken_declare_is_not_settled() {
        let kinds = "      act_kinds:\n        - kind: BESLUIT\n";
        let declared = set(&[law("wet_a", kinds), law("wet_b", kinds)]);
        assert_eq!(
            declared.kind("wet_c", "BESLUIT"),
            Err(Unowned::InSet(
                "wet_a and wet_b each declare a kind of act BESLUIT".into()
            ))
        );
    }

    #[test]
    fn a_variant_belongs_to_the_kind_it_is_declared_under() {
        let declared = set(&[law(
            "algemene_wet",
            "      act_kinds:\n        - kind: BESLUIT\n          variants: [AFWIJZING]\n",
        )]);
        let variant = |own, kind| declared.variant(own, kind, "AFWIJZING");
        assert_eq!(
            variant("andere_wet", "algemene_wet#BESLUIT"),
            Some("algemene_wet#AFWIJZING".to_string())
        );
        assert_eq!(variant("andere_wet", "andere_wet#BESLUIT"), None);
        assert_eq!(variant("algemene_wet", "algemene_wet#BESLUIT"), None);
        assert!(declared.declares_variant("algemene_wet", "algemene_wet#BESLUIT", "AFWIJZING"));
        assert!(!declared.declares_variant("andere_wet", "algemene_wet#BESLUIT", "AFWIJZING"));
    }

    #[test]
    fn an_article_reads_an_act_by_way_of_what_it_builds_on() {
        let builds_on = |law: &str| {
            format!("      overrides:\n        - {{law: {law}, article: '1', output: x}}\n")
        };
        let declared = set(&[
            law(
                "haak",
                "      hooks:\n        - hook_point: post_actions\n          applies_to: {kind: BESLUIT}\n",
            ),
            law("een", &builds_on("haak")),
            law("twee", &builds_on("een")),
            law("los", "      definitions: {x: 1}\n"),
            law("onbekend", &builds_on("elders")),
            law("rond", &builds_on("rond")),
        ]);
        for (id, reads) in [
            ("haak", Some(true)),
            ("twee", Some(true)),
            ("los", Some(false)),
            ("onbekend", None),
            ("rond", Some(false)),
        ] {
            assert_eq!(declared.reads_an_act(&format!("{id}#1")), reads, "{id}");
        }
    }

    #[test]
    fn an_article_with_one_act_gives_one_kind_of_record() {
        let declared = set(&[law(
            "vergunningwet",
            "      act_kinds:\n        - kind: BESLUIT\n      execution:\n        acts:\n          - kind: BESLUIT\n",
        )]);
        assert_eq!(declared.only_record_of("vergunningwet#1"), Some("BESLUIT"));
        assert_eq!(declared.only_record_of("vergunningwet#2"), None);
    }
}
