//! The procedure an item of `produces` belongs to, the template it follows,
//! and the role of the item there (schema v0.10.0, RFC-062).
//!
//! The items of one procedure share a label (`procedure: <label>`); an item
//! without one belongs to the procedure of its article. The template, named
//! by `template` on any one item or else the default for the kind of one of
//! them, gives each item its role: the item whose type is the kind the
//! template applies to is the outcome, an item whose type is the act of
//! another stage fills that stage, and any other stands on its own.
//!
//! The roles come from the loaded templates. A regelwerk on schema v0.10.0
//! loaded without one has no outcome until a template is loaded; one below
//! that version keeps the role its kinds gave where no template applies. Below schema v0.10.0 a submission that names a decision with
//! `requests` joins the procedure of the article it names, or the label of
//! its outcome there. That translation stays here; the regelwerk is not
//! rewritten.

use std::collections::HashMap;
use std::fmt;

use chrono::NaiveDate;
use regelrecht_law_model::{
    Article, ArticleBasedLaw, ArticleRoles, ProcedureDefinition, Produced, ProducedItem, Role,
};

use crate::error::{EngineError, Result};
use crate::hook_act::stage_act;
use crate::resolver::{ProcedureMiss, RuleResolver};

/// Which procedure an item belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum GroupKey {
    /// The procedure of an article: its items without a label.
    Article { law_id: String, article: String },
    /// Below schema v0.10.0, the procedure a submission joins by naming
    /// another article with `requests`: the procedure of that article, or
    /// the label its items carry ([`RuleResolver::group`]).
    Requested { law_id: String, article: String },
    /// The procedure a label names, keyed by the law whose label it is.
    Label { law_id: String, label: String },
}

impl fmt::Display for GroupKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Article { law_id, article } | Self::Requested { law_id, article } => {
                write!(f, "the procedure of {law_id}#{article}")
            }
            Self::Label { law_id, label } => write!(f, "the procedure '{label}' of {law_id}"),
        }
    }
}

/// The procedure `item` of `article` of `law` belongs to: the one its label
/// names, a label of another law when qualified (`other_law#label`), and
/// otherwise the procedure of its article. Below schema v0.10.0 a submission
/// that names another article with `requests` joins the procedure of that
/// article ([`GroupKey::Requested`]).
pub(crate) fn group_of(law: &ArticleBasedLaw, article: &Article, item: Produced<'_>) -> GroupKey {
    if let Some(label) = item.procedure_label() {
        return match label.split_once('#') {
            Some((other, label)) => GroupKey::Label {
                law_id: other.to_string(),
                label: label.to_string(),
            },
            None => GroupKey::Label {
                law_id: law.id.clone(),
                label: label.to_string(),
            },
        };
    }
    if !law.derives_roles()
        && let Some((other, number)) = item.requests().and_then(|t| t.split_once('#'))
        && (other != law.id || number != article.number)
    {
        return GroupKey::Requested {
            law_id: other.to_string(),
            article: number.to_string(),
        };
    }
    own_article(law, article)
}

/// The procedure of `article` of `law` itself.
fn own_article(law: &ArticleBasedLaw, article: &Article) -> GroupKey {
    GroupKey::Article {
        law_id: law.id.clone(),
        article: article.number.clone(),
    }
}

/// The role an item of kind `kind` of `law` plays without a template. A
/// regelwerk below schema v0.10.0 said it with the kind of the item, and
/// that is lifted as it was written: a submission kind fills a stage, any
/// other kind is the outcome. Such a regelwerk keeps working on a date when
/// no template is in force yet. From v0.10.0 the item stands on its own.
fn role_without_template(law: &ArticleBasedLaw, kind: &str) -> Role {
    if law.derives_roles() {
        Role::Alone
    } else if regelrecht_law_model::legacy_submission_kind(kind) {
        Role::Stage
    } else {
        Role::Outcome
    }
}

/// The role an item of kind `kind` plays under `template`: the outcome when
/// it is the kind the template applies to, a stage's act when another stage
/// performs it, and otherwise on its own, as in a procedure without a
/// template.
fn role_in(template: Option<&ProcedureDefinition>, kind: &str) -> Role {
    let Some(template) = template else {
        return Role::Alone;
    };
    let outcome = template.applies_to.legal_character.as_str();
    if kind == outcome {
        Role::Outcome
    } else if template
        .stages
        .iter()
        .any(|s| stage_act(template, s) == Some(kind))
    {
        Role::Stage
    } else {
        Role::Alone
    }
}

/// The role an item of kind `kind` of `law` plays in a procedure that
/// follows `template`, or none. Below schema v0.10.0 an item the template
/// gives no role, of a kind that was no submission, is the outcome, as it
/// was read then.
fn role_of(law: &ArticleBasedLaw, template: Option<&ProcedureDefinition>, kind: &str) -> Role {
    if template.is_none() {
        return role_without_template(law, kind);
    }
    match role_in(template, kind) {
        Role::Alone
            if !law.derives_roles() && !regelrecht_law_model::legacy_submission_kind(kind) =>
        {
            Role::Outcome
        }
        role => role,
    }
}

/// An item of a procedure, with the article and law it is in.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Member<'a> {
    pub(crate) law: &'a ArticleBasedLaw,
    pub(crate) article: &'a Article,
    pub(crate) item: Produced<'a>,
}

/// A procedure as the laws in force on a date make it up: its items and the
/// template they follow, if any.
#[derive(Debug)]
pub(crate) struct Group<'a> {
    pub(crate) template: Option<&'a ProcedureDefinition>,
    pub(crate) members: Vec<Member<'a>>,
}

impl<'a> Group<'a> {
    /// The role of `member` in this procedure: what the template says of
    /// its kind.
    pub(crate) fn role(&self, member: &Member<'a>) -> Role {
        let Some(kind) = member.item.kind() else {
            return Role::Alone;
        };
        role_of(member.law, self.template, kind)
    }

    /// The item that is the outcome of this procedure, the decision.
    pub(crate) fn outcome(&self) -> Option<&Member<'a>> {
        self.members.iter().find(|m| self.role(m) == Role::Outcome)
    }

    /// The items that establish a submission in this procedure, such as the
    /// applications for its decision: those that fill a stage, and an
    /// object form that names its `submission`.
    pub(crate) fn submissions(&self) -> impl Iterator<Item = &Member<'a>> {
        self.members.iter().filter(|m| match m.item {
            Produced::Object(p) => p.submission.is_some(),
            Produced::Item(_) => self.role(m) == Role::Stage,
        })
    }
}

impl RuleResolver {
    /// File under its procedure every item of `law` whose procedure is not
    /// the one of its own article: a labelled item, and below schema v0.10.0
    /// a submission that names another article with `requests`. The
    /// procedure of an article finds its own items without the index.
    pub(crate) fn index_groups_of(
        index: &mut HashMap<GroupKey, Vec<(String, String)>>,
        law_id: &str,
        law: &ArticleBasedLaw,
    ) {
        for article in &law.articles {
            for item in article.get_produced() {
                let key = group_of(law, article, item);
                if key != own_article(law, article) {
                    let articles = index.entry(key).or_default();
                    let entry = (law_id.to_string(), article.number.clone());
                    if !articles.contains(&entry) {
                        articles.push(entry);
                    }
                }
            }
        }
    }

    /// The procedure `key` names, as the laws in force on `ref_date` make it
    /// up: every item that belongs to it, in any law that is loaded, and the
    /// template they follow. The order the laws were loaded in does not
    /// matter.
    ///
    /// # Errors
    ///
    /// When its items name two templates, when a named template is not
    /// defined on the date, when the defaults of two of its kinds both
    /// apply, or when it has more than one outcome.
    pub(crate) fn group(&self, key: &GroupKey, ref_date: Option<NaiveDate>) -> Result<Group<'_>> {
        let key = &self.resolve(key, ref_date);
        let mut members = self.group_members(key, ref_date);
        // Below schema v0.10.0 a submission joins by naming an article with
        // `requests`: the procedure of that article, or of its label.
        let articles: Vec<(String, String)> = match key {
            GroupKey::Article { law_id, article } => vec![(law_id.clone(), article.clone())],
            GroupKey::Label { law_id, .. } => members
                .iter()
                .filter(|m| m.law.id == *law_id)
                .map(|m| (law_id.clone(), m.article.number.clone()))
                .collect(),
            GroupKey::Requested { .. } => Vec::new(),
        };
        for (law_id, article) in articles {
            let requested = GroupKey::Requested { law_id, article };
            for member in self.group_members(&requested, ref_date) {
                if !members.iter().any(|m| m.item.same_as(member.item)) {
                    members.push(member);
                }
            }
        }
        let template = self.template_of(key, &members, ref_date)?;
        let group = Group { template, members };
        let outcomes: Vec<String> = group
            .members
            .iter()
            .filter(|m| group.role(m) == Role::Outcome)
            .map(|m| format!("{}#{}", m.law.id, m.article.number))
            .collect();
        if outcomes.len() > 1 {
            return Err(EngineError::InvalidOperation(format!(
                "{key} has {} outcomes, in {}; a procedure has one (RFC-062)",
                outcomes.len(),
                outcomes.join(", ")
            )));
        }
        Ok(group)
    }

    /// The procedure `key` stands for. A [`GroupKey::Requested`] stands for
    /// the label the items of the article it names carry, where they carry
    /// one, and else for that article's own procedure. Any other key stands
    /// for itself.
    fn resolve(&self, key: &GroupKey, ref_date: Option<NaiveDate>) -> GroupKey {
        let GroupKey::Requested { law_id, article } = key else {
            return key.clone();
        };
        let named = GroupKey::Article {
            law_id: law_id.clone(),
            article: article.clone(),
        };
        let Some((law, own)) = self
            .get_law_for_date(law_id, ref_date)
            .and_then(|l| Some((l, l.find_article_by_number(article)?)))
        else {
            return named;
        };
        let mut labels: Vec<GroupKey> = Vec::new();
        for item in own.get_produced() {
            let label = group_of(law, own, item);
            if matches!(label, GroupKey::Label { .. }) && !labels.contains(&label) {
                labels.push(label);
            }
        }
        match labels.as_slice() {
            [one] => one.clone(),
            _ => named,
        }
    }

    /// Every item that belongs to the procedure `key`, in the laws in force
    /// on `ref_date`, each once.
    fn group_members(&self, key: &GroupKey, ref_date: Option<NaiveDate>) -> Vec<Member<'_>> {
        let mut articles: Vec<(&ArticleBasedLaw, &Article)> = Vec::new();
        if let GroupKey::Article { law_id, article } = key
            && let Some(law) = self.get_law_for_date(law_id, ref_date)
            && let Some(own) = law.find_article_by_number(article)
        {
            articles.push((law, own));
        }
        let mut indexed: Vec<&(String, String)> = self.group_index_entries(key).collect();
        indexed.sort();
        for (law_id, number) in indexed {
            if let Some(law) = self.get_law_for_date(law_id, ref_date)
                && let Some(article) = law.find_article_by_number(number)
            {
                articles.push((law, article));
            }
        }
        let mut members: Vec<Member<'_>> = Vec::new();
        for (law, article) in articles {
            for item in article.get_produced() {
                if group_of(law, article, item) == *key
                    && !members.iter().any(|m| m.item.same_as(item))
                {
                    members.push(Member { law, article, item });
                }
            }
        }
        members
    }

    /// The template the items `members` of the procedure `key` follow: the
    /// one an item names with `template`, else the default for the kind of
    /// one of them. `None` when neither applies, as for a withdrawal on its
    /// own.
    fn template_of(
        &self,
        key: &GroupKey,
        members: &[Member<'_>],
        ref_date: Option<NaiveDate>,
    ) -> Result<Option<&ProcedureDefinition>> {
        let mut named: Vec<&str> = Vec::new();
        for member in members {
            if let Some(id) = member.item.template()
                && !named.contains(&id)
            {
                named.push(id);
            }
        }
        let kinds: Vec<&str> = members.iter().filter_map(|m| m.item.kind()).collect();
        match named.as_slice() {
            [] => self.default_template(key, &kinds, ref_date),
            [id] => self.named_template(key, id, &kinds, ref_date).map(Some),
            _ => Err(EngineError::InvalidOperation(format!(
                "the items of {key} name the templates {}; a procedure follows one (RFC-062)",
                named.join(" and ")
            ))),
        }
    }

    /// The template `id`, as the version in force on `ref_date` defines it,
    /// for the procedure `key` whose items are of `kinds`.
    fn named_template(
        &self,
        key: &GroupKey,
        id: &str,
        kinds: &[&str],
        ref_date: Option<NaiveDate>,
    ) -> Result<&ProcedureDefinition> {
        let mut characters = self.characters_of_template(id);
        characters.sort_by_key(|c| !kinds.contains(&c.as_str()));
        let mut miss = None;
        for character in &characters {
            match self.find_procedure_reported(character, Some(id), ref_date) {
                Ok(def) => return Ok(def),
                Err(m) => {
                    miss.get_or_insert(m);
                }
            }
        }
        let why = match miss {
            Some(ProcedureMiss::NotInForce { law_id, reason }) => {
                format!("{law_id}, which defines it, is not in force: {reason}")
            }
            _ => "no loaded regelwerk defines it".to_string(),
        };
        Err(EngineError::ResolutionError(format!(
            "{key}, of {}, follows the template '{id}', but {why}. Executing without it would \
             drop the stages that template imposes.",
            kinds.join(" and ")
        )))
    }

    /// The default template for the kind of one of `kinds`, the items of the
    /// procedure `key`; `None` when no kind has one.
    fn default_template(
        &self,
        key: &GroupKey,
        kinds: &[&str],
        ref_date: Option<NaiveDate>,
    ) -> Result<Option<&ProcedureDefinition>> {
        let mut found: Option<&ProcedureDefinition> = None;
        for kind in kinds {
            match self.find_procedure_reported(kind, None, ref_date) {
                Ok(def) => match found {
                    Some(earlier) if !std::ptr::eq(earlier, def) => {
                        return Err(EngineError::InvalidOperation(format!(
                            "{key} could follow the template '{}' or '{}'; name one with \
                             `template` (RFC-062)",
                            earlier.id, def.id
                        )));
                    }
                    _ => found = Some(def),
                },
                // A default template whose regelwerk is not in force yet
                // gives no role: the items stand on their own, as without a
                // template. Running the procedure reports it
                // (`LawExecutionService::procedure_of`).
                Err(
                    ProcedureMiss::NotInForce { .. }
                    | ProcedureMiss::NoneForCharacter
                    | ProcedureMiss::NamedNotFound(_),
                ) => {}
            }
        }
        Ok(found)
    }

    /// What each item of `article` of `law` is to its procedure on
    /// `ref_date` (RFC-062): from schema v0.10.0 derived from the template
    /// each item's procedure follows, below it from the kind of each item.
    ///
    /// # Errors
    ///
    /// When the procedure of one of its items cannot be resolved
    /// ([`Self::group`]).
    pub(crate) fn article_roles<'a>(
        &'a self,
        law: &'a ArticleBasedLaw,
        article: &'a Article,
        ref_date: Option<NaiveDate>,
    ) -> Result<ArticleRoles<'a>> {
        let own = GroupKey::Article {
            law_id: law.id.clone(),
            article: article.number.clone(),
        };
        let mut templates: HashMap<GroupKey, Option<&ProcedureDefinition>> = HashMap::new();
        for item in article.get_produced() {
            let key = group_of(law, article, item);
            if templates.contains_key(&key) {
                continue;
            }
            let group = self.group(&key, ref_date)?;
            // An item that joins a procedure outside its article takes its
            // role from that procedure's outcome; without one it has none,
            // which is a label the engine cannot resolve (RFC-062).
            if key != own && group.outcome().is_none() {
                return Err(self.unresolved(law, article, &key, ref_date));
            }
            templates.insert(key, group.template);
        }
        let roles = ArticleRoles::new(article, |item: &ProducedItem| {
            let key = group_of(law, article, Produced::Item(item));
            role_of(law, templates.get(&key).copied().flatten(), &item.item_type)
        });
        crate::load_check::check_roles(&law.id, &roles)?;
        Ok(roles)
    }

    /// The error for `article` of `law`, whose item joins the procedure
    /// `key` outside its article, where no regelwerk in force on `ref_date`
    /// takes the outcome of that procedure.
    fn unresolved(
        &self,
        law: &ArticleBasedLaw,
        article: &Article,
        key: &GroupKey,
        ref_date: Option<NaiveDate>,
    ) -> EngineError {
        let asking = format!("{}#{}", law.id, article.number);
        let why = match key {
            GroupKey::Article {
                law_id,
                article: number,
            }
            | GroupKey::Requested {
                law_id,
                article: number,
            } => {
                let found = self
                    .get_law_for_date(law_id, ref_date)
                    .and_then(|l| l.find_article_by_number(number));
                let target = format!("{law_id}#{number}");
                let what = if found.is_some() {
                    "which takes no decision (no legal_character)"
                } else {
                    "which no regelwerk in force on this date holds"
                };
                format!("requests the decision of {target}, {what}")
            }
            GroupKey::Label { .. } => format!(
                "belongs to {key}, and no item of it is the outcome of a template in force on \
                 this date"
            ),
        };
        EngineError::ResolutionError(format!("{asking} {why} (RFC-062)"))
    }
}
