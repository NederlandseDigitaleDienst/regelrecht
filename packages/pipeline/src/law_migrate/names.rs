//! What the regelwerken around a migrated one declare: kinds of act and their
//! variants, the acts of an article, and the open terms (RFC-062).
//!
//! Schema v0.10.0 names a kind of another regelwerk in full, so one file does
//! not say what `BESCHIKKING` becomes: the set it runs in does.

use std::collections::{BTreeMap, BTreeSet};

use regelrecht_engine::article::{ArticleBasedLaw, LawLoad};
use regelrecht_law_model::{ArticleFact, legacy_kind, short_kind};

/// The kinds, variants, acts and open terms of a set of regelwerken.
#[derive(Debug, Clone, Default)]
pub struct Declared {
    /// Per short name of a kind, the regelwerken that declare it.
    kinds: BTreeMap<String, BTreeSet<String>>,
    /// The variants, each with the full name of its kind and its regelwerk.
    variants: BTreeSet<(String, String, String)>,
    /// Per `<law>#<article>`, the short kinds of the records it gives.
    records: BTreeMap<String, BTreeSet<String>>,
    /// Per article with a model, `<law>#<article>`, whether it fires as a hook.
    hooks: BTreeMap<String, bool>,
    /// Per regelwerk on schema v0.10.0, its open terms as (article, id).
    open_terms: BTreeMap<String, BTreeSet<(String, String)>>,
}

impl Declared {
    /// Add what the regelwerk in `yaml` declares. A text that holds none of
    /// this, or that the engine cannot read, adds nothing.
    pub fn add(&mut self, yaml: &str) {
        // Most of a large corpus is text without a model.
        if !yaml.contains("machine_readable") {
            return;
        }
        let Ok(law) = ArticleBasedLaw::from_yaml_str(yaml) else {
            return;
        };
        if law.derives_roles() {
            self.open_terms.entry(law.id.clone()).or_default();
        }
        for article in &law.articles {
            let Some(section) = &article.machine_readable else {
                continue;
            };
            let fires = section.hooks.iter().flatten().next().is_some();
            *self
                .hooks
                .entry(format!("{}#{}", law.id, article.number))
                .or_default() |= fires;
            for kind in section.declared_kinds() {
                self.kinds
                    .entry(kind.name().to_string())
                    .or_default()
                    .insert(law.id.clone());
            }
            for (kind, variant) in section.declared_variants() {
                let full = match kind.contains('#') {
                    true => kind.to_string(),
                    false => format!("{}#{kind}", law.id),
                };
                self.variants
                    .insert((full, variant.to_string(), law.id.clone()));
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
    }

    /// The name by which regelwerk `own` writes the kind `short`: the short
    /// name for a kind of its own, the full name for that of another.
    ///
    /// # Errors
    ///
    /// Why the set does not settle it: no regelwerk declares the kind, or
    /// more than one does.
    pub(super) fn kind(&self, own: &str, short: &str) -> Result<String, String> {
        let owners = self.kinds.get(short);
        if owners.is_some_and(|o| o.contains(own)) {
            return Ok(short.to_string());
        }
        match owners.map(|o| o.iter().collect::<Vec<_>>()).as_deref() {
            Some([owner]) => Ok(format!("{owner}#{short}")),
            None | Some([]) => Err(format!(
                "no regelwerk of the set declares the kind of act {short} under `act_kinds`"
            )),
            Some(several) => Err(format!(
                "{} each declare a kind of act {short}",
                several
                    .iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(" and ")
            )),
        }
    }

    /// The full name of the kind `short`, also for a kind of `own`.
    pub(super) fn full_kind(&self, own: &str, short: &str) -> Result<String, String> {
        self.kind(own, short).map(|name| full(own, &name))
    }

    /// The name by which regelwerk `own` writes `variant` of the kind with
    /// the full name `kind`, when one regelwerk of the set declares it.
    pub(super) fn variant(&self, own: &str, kind: &str, variant: &str) -> Option<String> {
        let owners: Vec<&str> = self
            .variants
            .iter()
            .filter(|(k, v, _)| k == kind && v == variant)
            .map(|(_, _, law)| law.as_str())
            .collect();
        match owners.as_slice() {
            owners if owners.contains(&own) => Some(variant.to_string()),
            [owner] => Some(format!("{owner}#{variant}")),
            _ => None,
        }
    }

    /// The one kind of record `article` (`<law>#<article>`) gives, when it
    /// gives one.
    pub(super) fn only_record_of(&self, article: &str) -> Option<&str> {
        let mut kinds = self.records.get(article)?.iter();
        let only = kinds.next()?;
        kinds.next().is_none().then_some(only)
    }

    /// Whether `article` of `law` fires as a hook; `None` when the set does
    /// not hold it with a model.
    pub(super) fn fires_as_hook(&self, law: &str, article: &str) -> Option<bool> {
        self.hooks.get(&format!("{law}#{article}")).copied()
    }

    /// Whether the set holds `law` on schema v0.10.0 and `article` of it has
    /// no open term `term`.
    pub(super) fn lacks_open_term(&self, law: &str, article: &str, term: &str) -> bool {
        self.open_terms
            .get(law)
            .is_some_and(|terms| !terms.contains(&(article.to_string(), term.to_string())))
    }
}

/// `name` in full: `name` itself, or the short name of a kind of `own`.
fn full(own: &str, name: &str) -> String {
    if name.contains('#') {
        name.to_string()
    } else {
        format!("{own}#{name}")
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
        laws.iter().for_each(|law| declared.add(law));
        declared
    }

    #[test]
    fn a_kind_is_short_at_home_and_full_elsewhere() {
        let declared = set(&[law(
            "algemene_wet",
            "      act_kinds:\n        - kind: BESLUIT\n",
        )]);
        assert_eq!(
            declared.kind("algemene_wet", "BESLUIT"),
            Ok("BESLUIT".into())
        );
        assert_eq!(
            declared.kind("andere_wet", "BESLUIT"),
            Ok("algemene_wet#BESLUIT".into())
        );
        let error = declared
            .kind("andere_wet", "BEROEP")
            .expect_err("undeclared");
        assert!(error.contains("no regelwerk of the set"), "{error}");
    }

    #[test]
    fn a_kind_two_regelwerken_declare_is_not_settled() {
        let kinds = "      act_kinds:\n        - kind: BESLUIT\n";
        let declared = set(&[law("wet_a", kinds), law("wet_b", kinds)]);
        let error = declared.kind("wet_c", "BESLUIT").expect_err("two owners");
        assert_eq!(error, "wet_a and wet_b each declare a kind of act BESLUIT");
    }

    #[test]
    fn a_variant_belongs_to_the_kind_it_is_declared_under() {
        let declared = set(&[law(
            "algemene_wet",
            "      act_kinds:\n        - kind: BESLUIT\n          variants: [AFWIJZING]\n",
        )]);
        let variant = |kind| declared.variant("andere_wet", kind, "AFWIJZING");
        assert_eq!(
            variant("algemene_wet#BESLUIT"),
            Some("algemene_wet#AFWIJZING".to_string())
        );
        assert_eq!(variant("andere_wet#BESLUIT"), None);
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
