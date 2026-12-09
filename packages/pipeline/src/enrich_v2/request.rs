//! What an enrichment is asked to do: the part of a job payload that whoever
//! requests the enrichment decides.
//!
//! A job payload is written by one process and read by another, and the two
//! are not deployed at the same moment. A worker that reads a payload written
//! for a newer worker used to drop the fields it did not know and run what was
//! left, and what is left of "enrich article 3" is "enrich the whole law". So
//! the request carries a version, and a worker refuses one it does not know.
//!
//! This is the one definition of the request. The editor-api, the admin API
//! and `enrich-once` build an [`EnrichRequest`]; none of them writes its keys
//! by hand.

use serde::{Deserialize, Serialize};

/// The newest request this worker understands.
///
/// Raise it when a request gains something a worker must not ignore: a new
/// [`Scope`], or a field that changes what a run does. A field that an older
/// worker can safely leave out does not need a new version.
///
/// Version 2 added [`Recipe`]. A request carries the lowest version that can
/// express it, so a request that asks for nothing new still reads as version
/// 1 and an older worker keeps running it.
pub const CONTRACT_VERSION: u32 = 2;

/// The version of a request that asks for nothing beyond a scope.
const BASE_VERSION: u32 = 1;

/// The version from which a request may name a [`Recipe`].
const RECIPE_VERSION: u32 = 2;

/// What a run does with the entries in its scope: which skills the agent is
/// sent through.
///
/// A recipe is a property of the request and not of the worker: the same
/// worker translates one article and checks the next. The steps of each
/// recipe are in [`super::capabilities::chain`]; a new recipe is a variant
/// here and a chain there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Recipe {
    /// Write the model from the text, then check it against the text.
    #[default]
    Translate,
    /// Check the model that is there against the text and correct what the
    /// text does not support. Writes no model where there is none.
    Verify,
}

impl Recipe {
    /// Whether this is the recipe a request without one stands for.
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// What one enrichment is asked to do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnrichRequest {
    /// The version of this contract the request was written for.
    pub version: u32,
    /// Which part of the law the run is about.
    #[serde(default)]
    pub scope: Scope,
    /// What the run does with it. Left out of the payload when it is the
    /// default, so such a request reads as it did before recipes existed.
    #[serde(default, skip_serializing_if = "Recipe::is_default")]
    pub recipe: Recipe,
}

impl Default for EnrichRequest {
    fn default() -> Self {
        Self {
            version: BASE_VERSION,
            scope: Scope::default(),
            recipe: Recipe::default(),
        }
    }
}

impl EnrichRequest {
    /// A request for these articles and nothing else.
    #[must_use]
    pub fn for_articles(articles: Vec<String>) -> Self {
        Self {
            scope: Scope::Articles { articles },
            ..Self::default()
        }
    }

    /// This request with `recipe`, at the version that can express it.
    #[must_use]
    pub fn with_recipe(mut self, recipe: Recipe) -> Self {
        self.recipe = recipe;
        if !recipe.is_default() {
            self.version = self.version.max(RECIPE_VERSION);
        }
        self
    }

    /// Whether this is the request a payload without one stands for. Such a
    /// request is left out of the payload, so a job for the whole law reads
    /// the same as it did before requests existed.
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Check a raw job payload before it is read into its type.
    ///
    /// The version is read off the JSON first, because a newer request may
    /// hold a shape this worker cannot deserialise at all, and "unknown
    /// variant" would then hide the actual reason.
    ///
    /// # Errors
    ///
    /// Returns a message when the payload asks for a newer contract than
    /// [`CONTRACT_VERSION`].
    pub fn check_version(payload: &serde_json::Value) -> Result<(), String> {
        let Some(request) = payload.get("request") else {
            return Ok(());
        };
        let version = request.get("version");
        match version.and_then(serde_json::Value::as_u64) {
            Some(version) if (1..=u64::from(CONTRACT_VERSION)).contains(&version) => Ok(()),
            // Past the first arm a version is either zero or too new.
            Some(version) if version != 0 => Err(format!(
                "the job asks for enrichment request version {version} and this worker reads \
                 up to version {CONTRACT_VERSION}; a newer worker has to run it"
            )),
            _ => Err(format!(
                "the enrichment request has no usable version (found {}); versions start at 1",
                version.map_or_else(|| "none".to_string(), ToString::to_string)
            )),
        }
    }

    /// Check what the type cannot express.
    ///
    /// # Errors
    ///
    /// Returns a message when the scope names no article, or when the recipe
    /// does not go with the version or the scope.
    pub fn validate(&self) -> Result<(), String> {
        if !self.recipe.is_default() && self.version < RECIPE_VERSION {
            return Err(format!(
                "the enrichment request names a recipe and is written as version {}; a recipe \
                 needs version {RECIPE_VERSION}",
                self.version
            ));
        }
        // A check of what is there has no walk to ride on: the walk over the
        // whole law keeps a cursor for the translation, and a second kind of
        // run moving it would leave neither knowing how far it is.
        if self.recipe == Recipe::Verify && self.scope.is_whole_law() {
            return Err("the verify recipe needs a request for articles".to_string());
        }
        match &self.scope {
            Scope::Articles { articles } if articles.is_empty() => {
                Err("the enrichment request names no article".to_string())
            }
            Scope::Articles { articles }
                if articles.iter().any(|a| a.is_empty() || a.trim() != a) =>
            {
                Err(
                    "the enrichment request names an article that is empty or padded with \
                     whitespace"
                        .to_string(),
                )
            }
            Scope::WholeLaw {} | Scope::Articles { .. } => Ok(()),
        }
    }
}

/// The entries of one article, in document order.
///
/// The harvest splits below article level, so article `69` of the
/// Zorgverzekeringswet is `69.1` through `69.17` with sub-items under those,
/// and `2.1.b` of the Awir is an item of article 2. An article is the unit a
/// reader and a lawyer both recognise; an entry is a rendering choice of the
/// harvester.
///
/// Matches the entry itself and anything the harvest hung under it, on the
/// separator and not on the prefix, so `69` does not take `690`.
#[must_use]
pub fn entries_of(entry_numbers: &[String], article: &str) -> Vec<String> {
    let with_dot = format!("{article}.");
    entry_numbers
        .iter()
        .filter(|n| n.as_str() == article || n.starts_with(&with_dot))
        .cloned()
        .collect()
}

/// Which part of the law a run is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Scope {
    /// The law from the cursor on, a window at a time, until its last entry.
    ///
    /// A variant with braces and no fields, not a unit variant: serde refuses
    /// an unknown field only on a variant that has a body, and a unit variant
    /// read `{"kind": "whole_law", "articles": ["3"]}` as the whole law.
    WholeLaw {},
    /// These articles, in one run. An article is named by its number and
    /// stands for its entry and everything the harvest hung under it: `69` is
    /// `69`, `69.1`, `69.1.a`. The translation and the gates over it change
    /// nothing else, and the run does not move the cursor of the walk over the
    /// whole law. When that walk had already reached the end of the law, the
    /// closing pass follows as it does after the last window and keeps to
    /// these articles. The binding gate follows every request that wrote, and
    /// also answers for a reference elsewhere in the law that the run broke.
    Articles { articles: Vec<String> },
}

impl Default for Scope {
    fn default() -> Self {
        Self::WholeLaw {}
    }
}

impl Scope {
    /// The articles the request names; empty for the whole law.
    #[must_use]
    pub fn articles(&self) -> &[String] {
        match self {
            Self::WholeLaw {} => &[],
            Self::Articles { articles } => articles,
        }
    }

    #[must_use]
    pub fn is_whole_law(&self) -> bool {
        matches!(self, Self::WholeLaw {})
    }

    /// What this scope shares with the scope of another run on the same law.
    ///
    /// Two runs that share an entry would each deliver a proposal for it that
    /// the other does not know about, and the last one taken over wins. Runs
    /// on articles that share nothing deliver proposals that are taken over
    /// article by article, so they can run side by side.
    ///
    /// An article stands for everything the harvest hung under it (see
    /// [`entries_of`]), so `69` and `69.1` overlap and `69` and `690` do not.
    #[must_use]
    pub fn overlap(&self, other: &Self) -> Overlap {
        match (self, other) {
            (Self::WholeLaw {}, _) | (_, Self::WholeLaw {}) => Overlap::WholeLaw,
            (Self::Articles { articles: ours }, Self::Articles { articles: theirs }) => {
                let shared: Vec<String> = theirs
                    .iter()
                    .filter(|b| ours.iter().any(|a| nested(a, b) || nested(b, a)))
                    .cloned()
                    .collect();
                if shared.is_empty() {
                    Overlap::None
                } else {
                    Overlap::Articles(shared)
                }
            }
        }
    }
}

/// Whether `inner` is `outer` or an entry the harvest hung under it.
fn nested(inner: &str, outer: &str) -> bool {
    inner
        .strip_prefix(outer)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// What two runs on the same law have in common; see [`Scope::overlap`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Overlap {
    /// Nothing: they can run side by side.
    None,
    /// One of them is about the whole law.
    WholeLaw,
    /// These articles of the other scope, the one already running, are also
    /// in this one. Named from the other side so a refusal says what runs.
    Articles(Vec<String>),
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_request_without_a_recipe_reads_as_it_did_before_recipes() {
        let request = EnrichRequest::for_articles(vec!["3".to_string()]);
        let json = serde_json::to_value(&request).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"version": 1, "scope": {"kind": "articles", "articles": ["3"]}})
        );
        assert_eq!(
            request.clone().with_recipe(Recipe::Translate),
            request,
            "the default recipe does not raise the version"
        );
    }

    #[test]
    fn a_recipe_raises_the_version_so_an_older_worker_refuses_it() {
        let request =
            EnrichRequest::for_articles(vec!["3".to_string()]).with_recipe(Recipe::Verify);
        let json = serde_json::to_value(&request).unwrap();
        assert_eq!(json["version"], 2);
        assert_eq!(json["recipe"], "verify");
        assert_eq!(request.validate(), Ok(()));
        assert_eq!(
            serde_json::from_value::<EnrichRequest>(json).unwrap(),
            request
        );

        // Written by hand as version 1, the recipe would be dropped by a
        // worker that predates it.
        let mut by_hand = request;
        by_hand.version = 1;
        assert!(by_hand.validate().is_err());
    }

    #[test]
    fn the_verify_recipe_is_refused_for_the_whole_law() {
        let request = EnrichRequest::default().with_recipe(Recipe::Verify);
        assert!(request.validate().is_err());
    }
    use serde_json::json;

    #[test]
    fn a_request_for_articles_reads_back_as_it_was_written() {
        let request = EnrichRequest::for_articles(vec!["3".to_string(), "4a".to_string()]);

        let wire = serde_json::to_value(&request).unwrap();

        assert_eq!(
            wire,
            json!({ "version": 1, "scope": { "kind": "articles", "articles": ["3", "4a"] } })
        );
        assert_eq!(
            serde_json::from_value::<EnrichRequest>(wire).unwrap(),
            request
        );
    }

    #[test]
    fn a_payload_without_a_request_passes_the_version_check() {
        assert_eq!(
            EnrichRequest::check_version(&json!({ "law_id": "wet_x" })),
            Ok(())
        );
    }

    #[test]
    fn a_newer_version_is_refused_before_its_shape_is_read() {
        let payload = json!({
            "law_id": "wet_x",
            "request": { "version": 3, "scope": { "kind": "chapter", "chapter": "2" } },
        });

        let refused = EnrichRequest::check_version(&payload).unwrap_err();

        assert!(refused.contains("version 3"), "{refused}");
        assert!(refused.contains("up to version 2"), "{refused}");
    }

    fn refusal(wire: serde_json::Value) -> String {
        serde_json::from_value::<EnrichRequest>(wire)
            .unwrap_err()
            .to_string()
    }

    #[test]
    fn an_unknown_field_at_a_known_version_is_an_error() {
        let wire = json!({ "version": 1, "scope": { "kind": "whole_law" }, "model": "x" });

        assert!(refusal(wire).contains("unknown field `model`"));
    }

    #[test]
    fn an_unknown_field_inside_the_scope_is_an_error() {
        let wire = json!({
            "version": 1,
            "scope": { "kind": "articles", "articles": ["3"], "neighbours": true },
        });

        assert!(refusal(wire).contains("unknown field `neighbours`"));
    }

    #[test]
    fn articles_under_the_whole_law_kind_are_an_error_and_not_the_whole_law() {
        let wire = json!({
            "version": 1,
            "scope": { "kind": "whole_law", "articles": ["3"] },
        });

        assert!(refusal(wire).contains("unknown field `articles`"));
    }

    #[test]
    fn the_whole_law_is_written_as_its_kind_alone() {
        let wire = serde_json::to_value(Scope::default()).unwrap();

        assert_eq!(wire, json!({ "kind": "whole_law" }));
    }

    #[test]
    fn a_version_that_is_zero_or_not_a_number_is_refused() {
        for version in [json!(0), json!("2"), json!(null)] {
            let payload = json!({ "request": { "version": version } });

            let refused = EnrichRequest::check_version(&payload).unwrap_err();

            assert!(refused.contains("no usable version"), "{refused}");
        }
    }

    #[test]
    fn an_article_padded_with_whitespace_is_invalid() {
        let request = EnrichRequest::for_articles(vec![" 4 ".to_string()]);

        assert!(request.validate().unwrap_err().contains("padded"));
        assert_eq!(
            EnrichRequest::for_articles(vec!["4".to_string()]).validate(),
            Ok(())
        );
    }

    #[test]
    fn a_scope_without_articles_is_invalid() {
        let request = EnrichRequest::for_articles(Vec::new());

        assert_eq!(
            request.validate(),
            Err("the enrichment request names no article".to_string())
        );
    }

    #[test]
    fn the_default_request_is_the_whole_law() {
        let request = EnrichRequest::default();

        assert!(request.is_default());
        assert!(!EnrichRequest::for_articles(vec!["4".to_string()]).is_default());
        assert!(request.scope.is_whole_law());
        assert_eq!(request.validate(), Ok(()));
    }

    fn articles(numbers: &[&str]) -> Scope {
        Scope::Articles {
            articles: numbers.iter().map(ToString::to_string).collect(),
        }
    }

    #[test]
    fn runs_on_different_articles_share_nothing() {
        assert_eq!(
            articles(&["3", "4"]).overlap(&articles(&["5"])),
            Overlap::None
        );
    }

    #[test]
    fn the_whole_law_overlaps_every_scope() {
        let whole = Scope::default();

        assert_eq!(whole.overlap(&articles(&["5"])), Overlap::WholeLaw);
        assert_eq!(articles(&["5"]).overlap(&whole), Overlap::WholeLaw);
        assert_eq!(whole.overlap(&Scope::default()), Overlap::WholeLaw);
    }

    #[test]
    fn a_shared_article_is_named_as_the_other_scope_has_it() {
        assert_eq!(
            articles(&["3", "4", "7"]).overlap(&articles(&["7", "5", "4"])),
            Overlap::Articles(vec!["7".to_string(), "4".to_string()])
        );
    }

    #[test]
    fn an_article_overlaps_what_the_harvest_hung_under_it_and_not_a_longer_number() {
        assert_eq!(
            articles(&["69"]).overlap(&articles(&["69.1"])),
            Overlap::Articles(vec!["69.1".to_string()])
        );
        assert_eq!(
            articles(&["69.1"]).overlap(&articles(&["69"])),
            Overlap::Articles(vec!["69".to_string()])
        );
        assert_eq!(
            articles(&["69"]).overlap(&articles(&["690"])),
            Overlap::None
        );
        assert_eq!(
            articles(&["69.1"]).overlap(&articles(&["69.10"])),
            Overlap::None
        );
    }
}
