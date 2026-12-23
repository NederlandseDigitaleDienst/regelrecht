//! The procedure an item of `produces` belongs to, and its place there
//! (schema v0.10.0, RFC-062).
//!
//! The items of one procedure share a label (`procedure: <label>`); an item
//! without one belongs to the procedure of its article. No template says
//! what the procedure is. The transitions in the articles of the regelwerken
//! in force (`procedure_transitions`) do: the start is the item that no
//! transition from another item leads to, and the nodes are the acts the
//! transitions reach from there. An item fills the node of its kind and its
//! variant, or failing that of its kind, and otherwise stands on its own.
//!
//! A regelwerk below schema v0.10.0 is read as it was written, without
//! rewriting it. A stage list (`procedure:`) that applies to its decision is
//! read as a chain of acts, each stage after the one before. A `BESCHIKKING`
//! is a `BESLUIT` with that characteristic, and a submission that names a
//! decision with `requests` joins the procedure of the article it names.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fmt;

use chrono::NaiveDate;
use regelrecht_law_model::{
    ActPattern, Article, ArticleBasedLaw, ArticleRoles, Place, ProcedureAppliesTo,
    ProcedureDefinition, ProcedureTransition, Produced, ProducedItem, Role, Stage, full_article,
};

use crate::error::{EngineError, Result};
use crate::hook_act::{NamedVariant, named_stage_act, same_named_or_none};
use crate::resolver::{RuleResolver, short_kind};

/// Which procedure an item belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum GroupKey {
    /// The procedure of an article: its items without a label.
    Article { law_id: String, article: String },
    /// Below schema v0.10.0, the procedure a submission joins by naming
    /// another article with `requests`: the procedure of that article, or
    /// the label its items carry ([`RuleResolver::compose`]).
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

/// An item of a procedure, with the article and law it is in. The object
/// form of `produces` that names a `submission` beside its own kind gives
/// two members: the submission, and the act the article concludes with.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Member<'a> {
    pub(crate) law: &'a ArticleBasedLaw,
    pub(crate) article: &'a Article,
    pub(crate) item: Produced<'a>,
    /// Whether this member is the `submission` of the object form.
    pub(crate) submission: bool,
}

impl<'a> Member<'a> {
    /// Whether the regelwerk of this member is below schema v0.10.0.
    fn legacy(&self) -> bool {
        !self.law.derives_roles()
    }

    /// The kind of act this member performs, read as its version reads it.
    pub(crate) fn kind(&self) -> Option<&'a str> {
        match self.item {
            Produced::Object(p) if self.submission => {
                p.submission.as_ref().map(|s| s.kind.as_str())
            }
            Produced::Object(p) => {
                p.item_type
                    .as_deref()
                    .or(p.legal_character.as_deref())
                    .map(|k| {
                        if self.legacy() {
                            regelrecht_law_model::legacy_kind(k)
                        } else {
                            k
                        }
                    })
            }
            Produced::Item(_) => self.item.act_kind(self.legacy()),
        }
    }

    /// The variant this member names as a string, if any, with its
    /// regelwerk where that is on schema v0.10.0.
    fn variant(&self) -> Option<NamedVariant<'a>> {
        if self.submission {
            return None;
        }
        let written_in = (!self.legacy()).then_some(self.law.id.as_str());
        self.item
            .variant()
            .map(|name| NamedVariant { name, written_in })
    }

    /// Whether the variant of this member follows from an output of its
    /// article (`variant: $<output>`): it is known only once the article
    /// ran, so it may be any variant of its kind.
    fn variant_follows_output(&self) -> bool {
        !self.submission
            && self
                .item
                .variant_spec()
                .is_some_and(|spec| spec.output().is_some())
    }

    /// The characteristic of the record this member gives.
    pub(crate) fn characteristic(&self) -> Option<&'a str> {
        if self.submission {
            None
        } else {
            self.item.characteristic(self.legacy())
        }
    }

    /// The article this member is in, as `<law>#<article>`.
    pub(crate) fn basis(&self) -> String {
        format!("{}#{}", self.law.id, self.article.number)
    }

    /// Whether this member is `item` of `article`. A caller may hold its
    /// own copy of the regelwerk, so a copy of the article counts as the
    /// article, and an item as the item at the same place in it.
    fn is(&self, article: &Article, item: Produced<'_>) -> bool {
        if std::ptr::eq(self.article, article) {
            return self.item.same_as(item);
        }
        let at = |a: &Article, i: Produced<'_>| a.get_produced().iter().position(|p| p.same_as(i));
        same_article(self.article, article)
            && at(self.article, self.item).is_some_and(|own| at(article, item) == Some(own))
    }
}

/// Whether `a` and `b` are the same article: the one article, or a copy of
/// it that a caller holds.
fn same_article(a: &Article, b: &Article) -> bool {
    std::ptr::eq(a, b) || (a.number == b.number && a == b)
}

/// The members `article` of `law` gives for `item`: one, or two for the
/// object form with a `submission` and a kind of its own.
fn members_of<'a>(
    law: &'a ArticleBasedLaw,
    article: &'a Article,
    item: Produced<'a>,
) -> Vec<Member<'a>> {
    let one = |submission| Member {
        law,
        article,
        item,
        submission,
    };
    match item {
        Produced::Object(p) => {
            let mut members = Vec::new();
            if p.submission.is_some() {
                members.push(one(true));
            }
            if p.item_type.is_some() || p.legal_character.is_some() {
                members.push(one(false));
            }
            members
        }
        Produced::Item(_) => vec![one(false)],
    }
}

/// A node of a procedure: an act of one kind, and its variant where the
/// transitions give it one.
#[derive(Debug, Clone)]
pub(crate) struct Node<'a> {
    /// The kind of act, as the item or the transition names it.
    pub(crate) kind: &'a str,
    /// The regelwerk whose text names `kind`: that of the item, or of the
    /// transition that leads to the node. A short kind is read there first.
    pub(crate) named_in: &'a str,
    pub(crate) variant: Option<NamedVariant<'a>>,
    /// The article whose run performs the act: the article of the item
    /// that fills it, or for an act without an item of its own that of the
    /// act it follows (RFC-062).
    basis: String,
    /// The characteristic of the record the act concerns.
    characteristic: Option<&'a str>,
    /// The member that fills the node.
    pub(crate) filled_by: Option<usize>,
    /// Other members that fill it, being items of its kind and variant, such
    /// as a second application in another regelwerk for the same decision.
    also: Vec<usize>,
    /// The members whose records the act concerns: its own, for an act
    /// that refers to nothing yet the items it leads to, and for an act
    /// without an item of its own those of the act it follows.
    pub(crate) concerns: Vec<usize>,
    /// Whether the act is recorded apart, as a fact of its kind
    /// (an act of a declared kind), by the article that declares that fact: it
    /// follows the act before it, but the run does not perform it.
    apart: bool,
    /// The articles that declare a transition leading to the node
    /// (`<law>#<article>`), each once, in the order the composition met
    /// them: the grounds of the step (RFC-062). Empty for the start, and for
    /// a stage list written before schema v0.10.0.
    pub(crate) led_by: Vec<String>,
}

impl Node<'_> {
    /// The members that fill the node.
    fn fillers(&self) -> impl Iterator<Item = usize> + '_ {
        self.filled_by.into_iter().chain(self.also.iter().copied())
    }
}

/// A procedure as the regelwerken in force on a date make it up: its items,
/// its nodes in an order the transitions allow, and the place of each item.
#[derive(Debug)]
pub(crate) struct Composed<'a> {
    /// How a trace or an error names the procedure: its label, or the
    /// article of its start.
    pub(crate) name: String,
    pub(crate) members: Vec<Member<'a>>,
    pub(crate) nodes: Vec<Node<'a>>,
    /// The nodes in an order the transitions allow: each after every node a
    /// transition leads to it from. A node no item fills, of a kind an item
    /// fills elsewhere, is passed over.
    pub(crate) order: Vec<usize>,
    /// The place of each member.
    places: Vec<Place>,
    /// Whether any transition orders two acts of the procedure. A
    /// procedure of a single act without one runs as no procedure.
    pub(crate) has_edges: bool,
    /// Below schema v0.10.0: the stage list the procedure follows, as it
    /// was written, with its `requires`.
    legacy_template: Option<&'a ProcedureDefinition>,
}

impl<'a> Composed<'a> {
    /// The place of `item` of `article` in this procedure.
    fn place_of(&self, article: &Article, item: Produced<'_>) -> Option<Place> {
        self.members
            .iter()
            .zip(&self.places)
            .find(|(m, _)| !m.submission && m.is(article, item))
            .map(|(_, place)| *place)
    }

    /// The node at the stage named `name` of [`Self::definition`]: the
    /// node of that name ([`Node::name`]), or in a stage list written before
    /// schema v0.10.0 the stage of that name.
    pub(crate) fn node_at_stage(&self, name: &str) -> Option<&Node<'a>> {
        match self.legacy_template {
            Some(template) => template
                .stages
                .iter()
                .position(|s| s.name == name)
                .map(|at| &self.nodes[at]),
            None => self
                .order
                .iter()
                .find(|at| self.node_name(**at) == name)
                .map(|at| &self.nodes[*at]),
        }
    }

    /// The name of node `at` in a run, a trace and an error: its kind, and
    /// where the procedure runs through more than one node of that kind,
    /// with its variant, as `BESLUIT/VOORSCHOT`.
    pub(crate) fn node_name(&self, at: usize) -> String {
        let node = &self.nodes[at];
        let kind = short_kind(node.kind);
        let shared = self
            .order
            .iter()
            .filter(|other| short_kind(self.nodes[**other].kind) == kind)
            .count()
            > 1;
        match node.variant {
            Some(variant) if shared => format!("{kind}/{}", short_kind(variant.name)),
            _ => kind.to_string(),
        }
    }

    /// In a stage list written before schema v0.10.0, the stage named
    /// `name` as the list writes it.
    pub(crate) fn stage_name(&self, name: &str) -> Option<&'a str> {
        self.legacy_template?
            .stages
            .iter()
            .find(|s| s.name == name)
            .map(|s| s.name.as_str())
    }

    /// Whether the procedure is a stage list written before schema v0.10.0.
    pub(crate) fn is_legacy(&self) -> bool {
        self.legacy_template.is_some()
    }

    /// Whether member `member` leads on to an item of another kind in the
    /// procedure, as an application does.
    pub(crate) fn leads_on(&self, member: usize) -> bool {
        self.places.get(member).is_some_and(|p| p.leads_on)
    }

    /// The procedure as a list of stages, one per node in order, as the
    /// engine runs it.
    pub(crate) fn definition(&self) -> ProcedureDefinition {
        if let Some(template) = self.legacy_template {
            return template.clone();
        }
        ProcedureDefinition {
            id: self.name.clone(),
            default: None,
            applies_to: ProcedureAppliesTo {
                legal_character: String::new(),
            },
            stages: self
                .order
                .iter()
                .map(|i| {
                    let node = &self.nodes[*i];
                    Stage {
                        name: self.node_name(*i),
                        description: None,
                        requires: None,
                        kind: Some(node.kind.to_string()),
                        variant: node.variant.map(|v| v.name.to_string()),
                    }
                })
                .collect(),
        }
    }

    /// The members that lead to `item` of `article` through the
    /// transitions: the submissions it is decided on.
    pub(crate) fn leading_to(&self, article: &Article, item: Produced<'_>) -> Vec<Member<'a>> {
        let Some(target) = self
            .members
            .iter()
            .position(|m| !m.submission && m.is(article, item))
        else {
            return Vec::new();
        };
        let mut found: Vec<Member<'a>> = Vec::new();
        for node in &self.nodes {
            if node.concerns.contains(&target) {
                for own in node.fillers().filter(|m| self.places[*m].leads_on) {
                    found.push(self.members[own]);
                }
            }
        }
        found
    }

    /// The members the items `article` holds lead to through the
    /// transitions: those that fill a node after the node of one of them.
    pub(crate) fn led_to_from(&self, article: &Article) -> Vec<Member<'a>> {
        let mut found: Vec<Member<'a>> = Vec::new();
        for (at, node) in self.nodes.iter().enumerate() {
            if !node.fillers().any(|own| {
                same_article(self.members[own].article, article) && self.places[own].leads_on
            }) {
                continue;
            }
            for target in &self.nodes[at].concerns {
                let member = self.members[*target];
                if !found.iter().any(|m| m.item.same_as(member.item)) {
                    found.push(member);
                }
            }
        }
        found
    }
}

/// A transition, with the article that grounds it.
pub(crate) struct Grounded<'a> {
    law_id: &'a str,
    article: &'a str,
    transition: &'a ProcedureTransition,
}

impl Grounded<'_> {
    fn source(&self) -> String {
        format!("{}#{}", self.law_id, self.article)
    }
}

/// What an act is, as a pattern of a transition is matched against it.
struct Act<'s> {
    kind: &'s str,
    variant: Option<NamedVariant<'s>>,
    /// Whether the variant follows from an output, and so is not known
    /// before the article runs ([`Member::variant_follows_output`]).
    variant_open: bool,
    /// The article the act is performed under (`<law>#<article>`): the
    /// article of the item that fills its node, or for an act without one
    /// the article that declares its kind (RFC-062).
    article: &'s str,
    characteristic: Option<&'s str>,
}

/// Whether `pattern` names `act`: the same kind, by its short name, and
/// every narrowing it has matches. An act whose variant follows from an
/// output may be of the variant a pattern names: the transition holds when
/// it is (RFC-062). A short variant or article in the pattern is one of
/// `pattern_law`, the regelwerk of the transition, and variants compare by
/// full name.
fn names(pattern: &ActPattern, pattern_law: &str, act: &Act<'_>) -> bool {
    short_kind(pattern.kind()) == short_kind(act.kind)
        && pattern
            .article()
            .is_none_or(|a| full_article(a, pattern_law) == act.article)
        && pattern
            .legal_character()
            .is_none_or(|lc| Some(lc) == act.characteristic)
        && pattern.variant().is_none_or(|v| {
            let wanted = NamedVariant {
                name: v,
                written_in: Some(pattern_law),
            };
            act.variant.is_some_and(|is| wanted.same(&is))
                || (act.variant.is_none() && act.variant_open)
        })
}

/// The graph the transitions span from a set of seed members.
struct Graph<'a> {
    nodes: Vec<Node<'a>>,
    /// The edges, each with the article that grounds it.
    edges: Vec<(usize, usize, String)>,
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
                    members.extend(members_of(law, article, item));
                }
            }
        }
        members
    }

    /// The items of the procedure `key` on `ref_date`, with below schema
    /// v0.10.0 the submissions that join it by naming one of its articles
    /// with `requests`.
    fn members(&self, key: &GroupKey, ref_date: Option<NaiveDate>) -> Vec<Member<'_>> {
        let mut members = self.group_members(key, ref_date);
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
                if !members
                    .iter()
                    .any(|m| m.item.same_as(member.item) && m.submission == member.submission)
                {
                    members.push(member);
                }
            }
        }
        members
    }

    /// The transitions of the regelwerken in force on `ref_date`.
    pub(crate) fn transitions_in_force(&self, ref_date: Option<NaiveDate>) -> Vec<Grounded<'_>> {
        let mut found = Vec::new();
        for law_id in self.transition_laws() {
            let Some(law) = self.get_law_for_date(law_id, ref_date) else {
                continue;
            };
            for (article, transition) in law.transitions() {
                found.push(Grounded {
                    law_id: &law.id,
                    article,
                    transition,
                });
            }
        }
        found
    }

    /// The procedure `key` names, as the regelwerken in force on
    /// `ref_date` make it up (RFC-062).
    ///
    /// # Errors
    ///
    /// When the procedure has no item, has two starts, reaches a kind no
    /// regelwerk in force declares or one two declare by its short name, or
    /// the transitions in it form a cycle; each error names the articles.
    pub(crate) fn compose(
        &self,
        key: &GroupKey,
        ref_date: Option<NaiveDate>,
    ) -> Result<Composed<'_>> {
        let key = &self.resolve(key, ref_date);
        let members = self.members(key, ref_date);
        if members.is_empty() {
            return Err(EngineError::ResolutionError(format!(
                "no item in force on this date belongs to {key} (RFC-062)"
            )));
        }
        if let Some(composed) = self.legacy_composed(key, &members, ref_date) {
            return Ok(composed);
        }
        let transitions = self.transitions_in_force(ref_date);
        let mut graph = Graph {
            nodes: Vec::new(),
            edges: Vec::new(),
        };
        // From each item: which other items the transitions reach.
        let mut reached_by: Vec<Vec<usize>> = vec![Vec::new(); members.len()];
        // Whether a transition leads on from the item at all.
        let mut leads: Vec<bool> = Vec::with_capacity(members.len());
        for seed in 0..members.len() {
            let mut from_seed = Graph {
                nodes: Vec::new(),
                edges: Vec::new(),
            };
            self.explore(&members, &transitions, seed, &mut from_seed, ref_date)?;
            leads.push(!from_seed.edges.is_empty());
            for node in &from_seed.nodes {
                if let Some(other) = node.filled_by
                    && other != seed
                    && !reached_by[other].contains(&seed)
                {
                    reached_by[other].push(seed);
                }
            }
            if seed == 0 {
                graph = from_seed;
            }
        }
        // Items of one kind and variant that nothing leads to fill one start,
        // such as two applications for the same decision. An item from and
        // to which no transition leads stands on its own, such as the
        // withdrawal of an application, and is no start where another item
        // leads on.
        let unreached: Vec<usize> = (0..members.len())
            .filter(|m| reached_by[*m].is_empty())
            .collect();
        let candidates: Vec<usize> = if unreached.iter().any(|m| leads[*m]) {
            unreached.into_iter().filter(|m| leads[*m]).collect()
        } else {
            unreached
        };
        let mut starts: Vec<usize> = Vec::new();
        for m in candidates {
            let same = |other: &usize| {
                members[*other].kind().map(short_kind) == members[m].kind().map(short_kind)
                    && same_named_or_none(members[*other].variant(), members[m].variant())
            };
            if !starts.iter().any(same) {
                starts.push(m);
            }
        }
        let start = match starts.as_slice() {
            [one] => *one,
            [] => {
                return Err(EngineError::InvalidOperation(format!(
                    "{key} has no start: the transitions lead from each of its items ({}) to \
                     another, which is a cycle (RFC-062)",
                    describe(&members, &(0..members.len()).collect::<Vec<_>>())
                )));
            }
            several => {
                return Err(EngineError::InvalidOperation(format!(
                    "{key} has two starts: no transition orders {} (RFC-062)",
                    describe(&members, several)
                )));
            }
        };
        if start != 0 {
            graph = Graph {
                nodes: Vec::new(),
                edges: Vec::new(),
            };
            self.explore(&members, &transitions, start, &mut graph, ref_date)?;
        }
        let name = match key {
            GroupKey::Label { law_id, label } => format!("{law_id}#{label}"),
            _ => members[start].basis(),
        };
        finish(name, members, graph, None)
    }

    /// The nodes the transitions reach from member `seed`, added to `graph`.
    fn explore<'a>(
        &self,
        members: &[Member<'a>],
        transitions: &[Grounded<'a>],
        seed: usize,
        graph: &mut Graph<'a>,
        ref_date: Option<NaiveDate>,
    ) -> Result<()> {
        let first = &members[seed];
        let Some(kind) = first.kind() else {
            return Ok(());
        };
        // Which kinds have a node of their own per variant: an item fills
        // the node of its variant, or failing that the node of its kind.
        let variant_nodes: Vec<(&str, NamedVariant<'_>)> = transitions
            .iter()
            .flat_map(|t| t.transition.to.iter().map(move |p| (t.law_id, p)))
            .filter_map(|(law, p)| {
                let name = p.variant()?;
                Some((
                    short_kind(p.kind()),
                    NamedVariant {
                        name,
                        written_in: Some(law),
                    },
                ))
            })
            .collect();
        graph.nodes.push(Node {
            kind,
            named_in: first.law.id.as_str(),
            variant: first.variant(),
            basis: first.basis(),
            characteristic: first.characteristic(),
            filled_by: Some(seed),
            also: Vec::new(),
            concerns: Vec::new(),
            apart: false,
            led_by: Vec::new(),
        });
        let mut queue = VecDeque::from([0usize]);
        while let Some(at) = queue.pop_front() {
            let from = graph.nodes[at].clone();
            let declared_under = match from.filled_by {
                Some(_) => None,
                None => self.kind_article(from.kind, Some(from.named_in), ref_date)?,
            };
            let act = Act {
                kind: from.kind,
                variant: from.variant,
                variant_open: from
                    .filled_by
                    .is_some_and(|m| members[m].variant_follows_output()),
                article: declared_under.as_deref().unwrap_or(&from.basis),
                characteristic: from.characteristic,
            };
            for grounded in transitions {
                if !grounded
                    .transition
                    .from
                    .iter()
                    .any(|p| names(p, grounded.law_id, &act))
                {
                    continue;
                }
                for to in grounded.transition.to.iter() {
                    if self
                        .kind_owner(to.kind(), Some(grounded.law_id), ref_date)?
                        .is_none()
                    {
                        return Err(EngineError::InvalidOperation(format!(
                            "the transition in {} leads to the kind of act {}, which no \
                             regelwerk in force on this date declares (RFC-062)",
                            grounded.source(),
                            to.kind()
                        )));
                    }
                    let to_variant = to.variant().map(|name| NamedVariant {
                        name,
                        written_in: Some(grounded.law_id),
                    });
                    let filler = members.iter().position(|m| {
                        let Some(kind) = m.kind() else { return false };
                        let own_variant = m.variant();
                        short_kind(kind) == short_kind(to.kind())
                            && match to_variant {
                                Some(v) => own_variant.is_some_and(|own| v.same(&own)),
                                None => own_variant.is_none_or(|v| {
                                    !variant_nodes
                                        .iter()
                                        .any(|(k, n)| *k == short_kind(kind) && n.same(&v))
                                }),
                            }
                            && to
                                .article()
                                .is_none_or(|a| full_article(a, grounded.law_id) == m.basis())
                            && to
                                .legal_character()
                                .is_none_or(|lc| Some(lc) == m.characteristic())
                    });
                    // A node an item fills has the variant of that item, so
                    // a transition narrowed to it leads on from there.
                    let variant = to_variant.or_else(|| filler.and_then(|m| members[m].variant()));
                    let existing = graph.nodes.iter().position(|n| {
                        short_kind(n.kind) == short_kind(to.kind())
                            && same_named_or_none(n.variant, variant)
                    });
                    let target = match existing {
                        Some(target) => target,
                        None => {
                            let node = match filler {
                                Some(m) => Node {
                                    kind: to.kind(),
                                    named_in: grounded.law_id,
                                    variant,
                                    basis: members[m].basis(),
                                    characteristic: members[m].characteristic(),
                                    filled_by: Some(m),
                                    also: Vec::new(),
                                    concerns: Vec::new(),
                                    apart: false,
                                    led_by: Vec::new(),
                                },
                                None => Node {
                                    kind: to.kind(),
                                    named_in: grounded.law_id,
                                    variant,
                                    // An act without an item of its own
                                    // is performed in the run of the act
                                    // it follows.
                                    basis: from.basis.clone(),
                                    characteristic: to.legal_character().or(from.characteristic),
                                    filled_by: None,
                                    also: Vec::new(),
                                    concerns: Vec::new(),
                                    apart: self.kind_recorded_apart(to.kind(), ref_date),
                                    led_by: Vec::new(),
                                },
                            };
                            graph.nodes.push(node);
                            queue.push_back(graph.nodes.len() - 1);
                            graph.nodes.len() - 1
                        }
                    };
                    let source = grounded.source();
                    if !graph.nodes[target].led_by.contains(&source) {
                        graph.nodes[target].led_by.push(source.clone());
                    }
                    if !graph.edges.iter().any(|(a, b, _)| *a == at && *b == target) {
                        graph.edges.push((at, target, source));
                    }
                }
            }
        }
        Ok(())
    }

    /// Below schema v0.10.0: the procedure of `members` as the stage list
    /// that applies to its decision reads it, a chain of acts; `None` when
    /// a member is on v0.10.0 or later, or no stage list applies.
    fn legacy_composed<'a>(
        &'a self,
        key: &GroupKey,
        members: &[Member<'a>],
        ref_date: Option<NaiveDate>,
    ) -> Option<Composed<'a>> {
        if members.iter().any(|m| !m.legacy()) {
            return None;
        }
        let decision = members.iter().find(|m| {
            m.kind()
                .is_some_and(|k| !regelrecht_law_model::legacy_submission_kind(k))
        })?;
        let character = decision.item.kind()?;
        let template = self
            .find_procedure_reported(character, decision.item.procedure_id(), ref_date)
            .ok()?;
        let kind = decision.kind()?;
        let acts: Vec<Option<&str>> = template
            .stages
            .iter()
            .map(|s| named_stage_act(&s.name, Some(kind)))
            .collect();
        let decision_at = members
            .iter()
            .position(|m| std::ptr::eq(m, decision))
            .unwrap_or_default();
        let mut graph = Graph {
            nodes: Vec::new(),
            edges: Vec::new(),
        };
        // The stage of the decision, from which a later stage that performs
        // a submission started a run of its own, as an objection after the
        // announcement did: such a submission fills no stage of this run.
        let decided_at = acts.iter().position(|a| *a == Some(kind));
        for (at, stage) in template.stages.iter().enumerate() {
            let act = acts[at].unwrap_or(stage.name.as_str());
            let own_run = decided_at.is_some_and(|d| at > d)
                && regelrecht_law_model::legacy_submission_kind(act);
            let filled_by = members.iter().position(|m| {
                !own_run && m.kind() == Some(act) && acts[..at].iter().all(|a| *a != Some(act))
            });
            graph.nodes.push(Node {
                kind: act,
                named_in: decision.law.id.as_str(),
                variant: None,
                basis: decision.basis(),
                characteristic: decision.characteristic(),
                filled_by,
                also: Vec::new(),
                concerns: vec![decision_at],
                apart: false,
                led_by: Vec::new(),
            });
            if at > 0 {
                graph
                    .edges
                    .push((at - 1, at, format!("the procedure '{}'", template.id)));
            }
        }
        let name = match key {
            GroupKey::Label { law_id, label } => format!("{law_id}#{label}"),
            _ => decision.basis(),
        };
        finish(name, members.to_vec(), graph, Some(template)).ok()
    }
}

impl RuleResolver {
    /// Below schema v0.10.0, where no procedure applies: the decision of
    /// the procedure `key`, its first item that was no submission then.
    pub(crate) fn legacy_decision_of(
        &self,
        key: &GroupKey,
        ref_date: Option<NaiveDate>,
    ) -> Option<Member<'_>> {
        let key = self.resolve(key, ref_date);
        self.members(&key, ref_date).into_iter().find(|m| {
            !m.submission
                && m.kind()
                    .is_some_and(|k| !regelrecht_law_model::legacy_submission_kind(k))
        })
    }
}

impl RuleResolver {
    /// Below schema v0.10.0: the submissions of the procedure `key`, the
    /// items whose kind was a submission then, which ask for its decision
    /// as they did.
    pub(crate) fn legacy_submissions_of(
        &self,
        key: &GroupKey,
        ref_date: Option<NaiveDate>,
    ) -> Vec<Member<'_>> {
        let key = self.resolve(key, ref_date);
        self.members(&key, ref_date)
            .into_iter()
            .filter(|m| {
                m.submission
                    || matches!(m.item, Produced::Item(_))
                        && m.kind()
                            .is_some_and(regelrecht_law_model::legacy_submission_kind)
            })
            .collect()
    }
}

/// The items `which` of `members`, by article, for a message.
fn describe(members: &[Member<'_>], which: &[usize]) -> String {
    which
        .iter()
        .map(|m| {
            let member = &members[*m];
            format!(
                "{} in {}",
                member.kind().unwrap_or("an item"),
                member.basis()
            )
        })
        .collect::<Vec<_>>()
        .join(" and ")
}

/// The procedure `graph` spans, named `name`: its order, the place of each
/// member, and what each node concerns.
///
/// # Errors
///
/// When the transitions in it form a cycle.
fn finish<'a>(
    name: String,
    members: Vec<Member<'a>>,
    mut graph: Graph<'a>,
    legacy_template: Option<&'a ProcedureDefinition>,
) -> Result<Composed<'a>> {
    let n = graph.nodes.len();
    let mut incoming = vec![0usize; n];
    for (_, to, _) in &graph.edges {
        incoming[*to] += 1;
    }
    let mut ready: VecDeque<usize> = (0..n).filter(|i| incoming[*i] == 0).collect();
    let mut order: Vec<usize> = Vec::new();
    while let Some(at) = ready.pop_front() {
        order.push(at);
        for (from, to, _) in &graph.edges {
            if *from == at {
                incoming[*to] -= 1;
                if incoming[*to] == 0 {
                    ready.push_back(*to);
                }
            }
        }
    }
    if order.len() < n {
        let mut sources: Vec<&str> = graph
            .edges
            .iter()
            .filter(|(from, to, _)| incoming[*from] > 0 || incoming[*to] > 0)
            .map(|(_, _, source)| source.as_str())
            .collect();
        sources.sort_unstable();
        sources.dedup();
        return Err(EngineError::InvalidOperation(format!(
            "the transitions of the procedure {name} form a cycle, through {} (RFC-062)",
            sources.join(", ")
        )));
    }
    // What each node comes after, directly or through other nodes.
    let mut after: Vec<Vec<usize>> = vec![Vec::new(); n];
    for at in order.iter().rev() {
        let mut reach: Vec<usize> = Vec::new();
        for (from, to, _) in &graph.edges {
            if from == at {
                for r in std::iter::once(*to).chain(after[*to].iter().copied()) {
                    if !reach.contains(&r) {
                        reach.push(r);
                    }
                }
            }
        }
        after[*at] = reach;
    }
    let mut places = vec![
        Place {
            role: Role::Alone,
            leads_on: false,
            leads_to_own_kind: false,
        };
        members.len()
    ];
    for (at, node) in graph.nodes.iter().enumerate() {
        if let Some(m) = node.filled_by {
            // An item leads on when the transitions reach an item of another
            // kind: an application leads on to the decision. A decision on
            // an advance reaches the decision that settles it, of its own
            // kind: it stays a decision, but does not conclude its article
            // when that article holds the settlement too. An advance in an
            // article of its own still concludes that article.
            let own_kind = |r: usize| short_kind(graph.nodes[r].kind) == short_kind(node.kind);
            places[m] = Place {
                role: Role::Node,
                leads_on: after[at]
                    .iter()
                    .any(|r| graph.nodes[*r].filled_by.is_some() && !own_kind(*r)),
                leads_to_own_kind: after[at].iter().any(|r| {
                    graph.nodes[*r].filled_by.is_some_and(|f| {
                        own_kind(*r)
                            && members[f].law.id == members[m].law.id
                            && same_article(members[f].article, members[m].article)
                    })
                }),
            };
        }
    }
    // An item of the kind and variant of a filled node fills it as well,
    // such as a second application for the same decision.
    if legacy_template.is_none() {
        for m in 0..members.len() {
            if places[m].role == Role::Node {
                continue;
            }
            let (Some(kind), variant) = (members[m].kind(), members[m].variant()) else {
                continue;
            };
            if let Some(at) = graph.nodes.iter().position(|n| {
                n.filled_by.is_some()
                    && short_kind(n.kind) == short_kind(kind)
                    && same_named_or_none(n.variant, variant)
            }) {
                graph.nodes[at].also.push(m);
                places[m] = graph.nodes[at].filled_by.map_or(places[m], |f| places[f]);
            }
        }
    }
    // What each act concerns: its own record; for an act that leads on to
    // other items, the records it leads to; for an act without an item of
    // its own, the records of the act it follows.
    for at in order.clone() {
        let concerns = match graph.nodes[at].filled_by {
            Some(own) if places[own].leads_on => after[at]
                .iter()
                .filter_map(|r| graph.nodes[*r].filled_by)
                .collect(),
            Some(own) => vec![own],
            None if !graph.nodes[at].concerns.is_empty() => graph.nodes[at].concerns.clone(),
            None => graph
                .edges
                .iter()
                .find(|(_, to, _)| *to == at)
                .map(|(from, _, _)| graph.nodes[*from].concerns.clone())
                .unwrap_or_default(),
        };
        graph.nodes[at].concerns = concerns;
    }
    // A node no item fills, of a kind an item fills elsewhere, such as a
    // decision of no variant beside the decisions of each variant, is
    // passed over.
    let filled_kinds: Vec<String> = graph
        .nodes
        .iter()
        .filter(|n| n.filled_by.is_some())
        .map(|n| short_kind(n.kind).to_string())
        .collect();
    order.retain(|at| {
        let node = &graph.nodes[*at];
        legacy_template.is_some()
            || node.filled_by.is_some()
            || !filled_kinds.iter().any(|k| k == short_kind(node.kind))
    });
    // An act recorded apart is no part of the run, and neither is an act
    // that follows only acts recorded apart, such as the issue of a card
    // after its order (RFC-062).
    let mut passed_over = vec![false; graph.nodes.len()];
    for at in &order {
        let mut before = graph
            .edges
            .iter()
            .filter(|(_, to, _)| to == at)
            .map(|(from, _, _)| *from)
            .peekable();
        let reached_only_apart = before.peek().is_some() && before.all(|from| passed_over[from]);
        passed_over[*at] = graph.nodes[*at].apart || reached_only_apart;
    }
    order.retain(|at| !passed_over[*at]);
    Ok(Composed {
        name,
        members,
        has_edges: !graph.edges.is_empty(),
        nodes: graph.nodes,
        order,
        places,
        legacy_template,
    })
}

/// What the transitions make of the procedure of an item, as
/// [`RuleResolver::article_roles`] reads it.
enum Composition<'a> {
    /// A procedure with transitions between its items.
    Procedure(Composed<'a>),
    /// The item alone, in a procedure of its own without transitions.
    Single,
    /// No procedure: the transitions do not compose one.
    None,
}

/// The place of an item below schema v0.10.0 in a procedure no stage list
/// and no transition gives: a kind that was a submission then leads on to
/// the decision beside it.
fn legacy_place(item: &ProducedItem, others: usize) -> Place {
    Place {
        role: Role::Node,
        leads_on: others > 1 && regelrecht_law_model::legacy_submission_kind(&item.item_type),
        leads_to_own_kind: false,
    }
}

impl RuleResolver {
    /// What each item of `article` of `law` is to its procedure on
    /// `ref_date` (RFC-062), as the transitions in force give it. An item
    /// whose procedure cannot be composed stands on its own; below schema
    /// v0.10.0 its kind then says whether it leads on, as it did. Running
    /// the procedure reports why it cannot be composed
    /// ([`Self::compose`]).
    ///
    /// # Errors
    ///
    /// When the items of the article fail the checks of
    /// [`crate::load_check::check_roles`].
    pub(crate) fn article_roles<'a>(
        &'a self,
        law: &'a ArticleBasedLaw,
        article: &'a Article,
        ref_date: Option<NaiveDate>,
    ) -> Result<ArticleRoles<'a>> {
        let mut composed: BTreeMap<String, Composition<'a>> = BTreeMap::new();
        let produced = article.get_produced();
        for item in &produced {
            let key = group_of(law, article, *item);
            if let std::collections::btree_map::Entry::Vacant(slot) =
                composed.entry(format!("{key:?}"))
            {
                slot.insert(match self.compose(&key, ref_date) {
                    Ok(c) if c.has_edges || c.members.len() > 1 => Composition::Procedure(c),
                    Ok(_) => Composition::Single,
                    Err(_) => Composition::None,
                });
            }
        }
        let legacy = !law.derives_roles();
        let alone = Place {
            role: Role::Alone,
            leads_on: false,
            leads_to_own_kind: false,
        };
        let roles = ArticleRoles::new(article, legacy, |item: &ProducedItem| {
            let key = group_of(law, article, Produced::Item(item));
            match composed.get(&format!("{key:?}")) {
                Some(Composition::Procedure(procedure)) => procedure
                    .place_of(article, Produced::Item(item))
                    .unwrap_or(alone),
                // An item in a procedure of its own fills its one node, as a
                // decision without an application does.
                Some(Composition::Single) => Place {
                    role: Role::Node,
                    leads_on: false,
                    leads_to_own_kind: false,
                },
                _ if legacy => legacy_place(item, produced.len()),
                _ => alone,
            }
        });
        crate::load_check::check_roles(&law.id, &roles)?;
        Ok(roles)
    }
}
