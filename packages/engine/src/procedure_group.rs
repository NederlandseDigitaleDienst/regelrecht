//! The procedure an item of `produces` belongs to, and its place there
//! (schema v0.10.0, RFC-062).
//!
//! A procedure is the items that the transitions in force join. A
//! transition whose `from` and `to` each name an article, short for one of
//! the writing regelwerk or in full as `<law>#<article>`, joins the item of
//! the one article to the item of the other: an application in one article
//! and the decision on it in another, or in another regelwerk, are one
//! procedure. An item that no such transition joins belongs to the
//! procedure of its own article. A transition that names only a kind joins
//! nothing: it orders the items of that kind already in the procedure.
//!
//! No template says what the procedure is. The transitions in the articles
//! of the regelwerken in force (`procedure_transitions`) do: the start is
//! the item that no transition from another item leads to, and the nodes
//! are the acts the transitions reach from there. A node is an item: it is
//! known by its kind and the article it is in, and an act no item performs,
//! such as an announcement, by its kind and the article that declares that
//! kind. An item the transitions do not reach stands on its own. A
//! `variant`, `refers_to` or `leads_to` in a transition picks no node: it is
//! a condition on the edge, kept with it, since a variant is only known once
//! the act is performed. A node has any number of records when it runs.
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
use crate::hook_act::named_stage_act;
use crate::resolver::{RuleResolver, short_kind};

/// Which procedure an item belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum GroupKey {
    /// The procedure of an article: its items, and on schema v0.10.0 the
    /// items the transitions in force join to them
    /// ([`RuleResolver::joined_articles`]).
    Article { law_id: String, article: String },
    /// Below schema v0.10.0, the procedure a submission joins by naming
    /// another article with `requests`: the procedure of that article
    /// ([`RuleResolver::compose`]).
    Requested { law_id: String, article: String },
}

impl fmt::Display for GroupKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Article { law_id, article } | Self::Requested { law_id, article } => {
                write!(f, "the procedure of {law_id}#{article}")
            }
        }
    }
}

/// The procedure `item` of `article` of `law` belongs to: the procedure of
/// its article, which on schema v0.10.0 the transitions in force may join to
/// the items of other articles ([`RuleResolver::joined_articles`]). Below
/// v0.10.0 a submission that names another article with `requests` joins
/// the procedure of that article ([`GroupKey::Requested`]).
pub(crate) fn group_of(law: &ArticleBasedLaw, article: &Article, item: Produced<'_>) -> GroupKey {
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

/// A node of a procedure: the item that fills it, or for an act without an
/// item of its own its kind and the article that declares that kind. Its
/// variant is no part of it: that is what a record of the node turns out to
/// be.
#[derive(Debug, Clone)]
pub(crate) struct Node<'a> {
    /// The kind of act, as the item or the transition names it.
    pub(crate) kind: &'a str,
    /// The regelwerk whose text names `kind`: that of the item, or of the
    /// transition that leads to the node. A short kind is read there first.
    pub(crate) named_in: &'a str,
    /// The article the act is performed under (`<law>#<article>`): the
    /// article of the item that fills it, or for an act without one the
    /// article that declares its kind (RFC-062). With the kind, it tells
    /// the node apart from the other nodes of the procedure.
    pub(crate) article: String,
    /// The characteristic of the record the act concerns.
    characteristic: Option<&'a str>,
    /// The member that fills the node.
    pub(crate) filled_by: Option<usize>,
    /// Other members that fill it, being items of its kind that nothing
    /// leads to, such as a second application in another regelwerk for the
    /// same decision.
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
    /// For an act without an item of its own, the members whose records it
    /// is about as far as the transitions tell before the run: the items of
    /// the nodes it follows. Empty for a node an item fills.
    about: Vec<usize>,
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
    /// How a trace or an error names the procedure: the article of its
    /// start, `<law>#<article>`.
    pub(crate) name: String,
    pub(crate) members: Vec<Member<'a>>,
    pub(crate) nodes: Vec<Node<'a>>,
    /// The nodes in an order the transitions allow: each after every node a
    /// transition leads to it from. A node no item fills, of a kind an item
    /// fills elsewhere, is passed over.
    pub(crate) order: Vec<usize>,
    /// The edges between the nodes, each with the transitions that give it.
    edges: Vec<Edge<'a>>,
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

    /// The name of node `at` in a run, a trace and an error: its short
    /// kind, and where the procedure runs through more than one node of that
    /// kind, with the article it is performed under in full, as
    /// `BESLUIT/wet_subsidie#4`. A node is its item, so the article tells
    /// two nodes of one kind apart; a variant is what a record turns out to
    /// be, and names no node.
    pub(crate) fn node_name(&self, at: usize) -> String {
        let node = &self.nodes[at];
        let kind = short_kind(node.kind);
        let shared = self
            .order
            .iter()
            .filter(|other| short_kind(self.nodes[**other].kind) == kind)
            .count()
            > 1;
        if shared {
            format!("{kind}/{}", node.article)
        } else {
            kind.to_string()
        }
    }

    /// The conditions on the transitions that lead to the node at the
    /// stage named `name`: each transition with a `variant`, `refers_to` or
    /// `leads_to` in its `from` or `to`. The procedure holds them without
    /// applying them: whether a record meets them is known once the acts
    /// are performed (RFC-062).
    pub(crate) fn conditions_at_stage(&self, name: &str) -> impl Iterator<Item = &Condition<'a>> {
        let at = self
            .order
            .iter()
            .copied()
            .find(|at| self.node_name(*at) == name);
        self.edges
            .iter()
            .filter(move |e| Some(e.to) == at)
            .flat_map(|e| e.conditions.iter())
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
                        variant: None,
                        article: Some(node.article.clone()),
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

/// What a node is, as a pattern of a transition is matched against it.
struct Act<'s> {
    kind: &'s str,
    /// The article the act is performed under (`<law>#<article>`)
    /// ([`Node::article`]).
    article: &'s str,
    characteristic: Option<&'s str>,
}

/// Whether `pattern` picks `act`: the same kind, by its short name, and the
/// same article and characteristic where the pattern names them. A short
/// article in the pattern is one of `pattern_law`, the regelwerk of the
/// transition. Its `variant`, `refers_to` and `leads_to` pick nothing: they
/// are conditions on the edge ([`Condition`]).
fn names(pattern: &ActPattern, pattern_law: &str, act: &Act<'_>) -> bool {
    short_kind(pattern.kind()) == short_kind(act.kind)
        && pattern
            .article()
            .is_none_or(|a| full_article(a, pattern_law) == act.article)
        && pattern
            .legal_character()
            .is_none_or(|lc| Some(lc) == act.characteristic)
}

/// Whether the `refers_to` of `pattern` can hold for an act about the
/// records of `about`, by what is known of them before the run: their kind,
/// article and characteristic. An act whose records are not known before
/// the run, such as an act an item fills (`about` empty), may be about any
/// record. So the announcement of a decision under Awb 7:11 is one the
/// transitions of Awb 7:12 lead on from, and the announcement of another
/// decision is not. The variant of the record is known only once it is
/// made, so it stays a condition.
fn may_refer_to(
    pattern: &ActPattern,
    pattern_law: &str,
    about: &[usize],
    members: &[Member<'_>],
) -> bool {
    let Some(relation) = pattern.refers_to.as_deref() else {
        return true;
    };
    about.is_empty()
        || about.iter().any(|m| {
            let member = &members[*m];
            member
                .kind()
                .is_some_and(|k| short_kind(k) == short_kind(&relation.kind))
                && relation
                    .article
                    .as_deref()
                    .is_none_or(|a| full_article(a, pattern_law) == member.basis())
                && relation
                    .legal_character
                    .as_deref()
                    .is_none_or(|lc| Some(lc) == member.characteristic())
        })
}

/// A transition that gives an edge, with what it asks beyond the kind and
/// article of the two nodes: the `variant`, `refers_to` and `leads_to` of
/// its `from` and `to`. These are conditions on the edge, not on the nodes:
/// a record that does not meet them is still recorded, and a later view of
/// the procedure shows it as out of order (#2303).
#[derive(Debug, Clone)]
pub(crate) struct Condition<'a> {
    /// The article that declares the transition (`<law>#<article>`).
    pub(crate) declared_in: String,
    /// The regelwerk the transition is written in: a short name in it is
    /// one of that regelwerk.
    pub(crate) written_in: &'a str,
    pub(crate) from: &'a ActPattern,
    pub(crate) to: &'a ActPattern,
}

impl<'a> Condition<'a> {
    /// The condition `grounded` sets on an edge from `from` to `to`, or
    /// `None` when it sets none.
    fn of(grounded: &Grounded<'a>, from: &'a ActPattern, to: &'a ActPattern) -> Option<Self> {
        let narrows = |p: &ActPattern| p.variant().is_some() || p.relations().next().is_some();
        (narrows(from) || narrows(to)).then(|| Self {
            declared_in: grounded.source(),
            written_in: grounded.law_id,
            from,
            to,
        })
    }
}

/// An edge of a procedure: node `to` can follow node `from`.
#[derive(Debug, Clone)]
struct Edge<'a> {
    from: usize,
    to: usize,
    /// The article of the first transition that gives the edge.
    source: String,
    /// The conditions of the transitions that give it; empty when one of
    /// them sets none.
    conditions: Vec<Condition<'a>>,
    /// Whether a transition without conditions gives the edge.
    unconditional: bool,
}

/// The pattern of a transition a node leads on to, as
/// [`RuleResolver::reach`] reads it.
#[derive(Clone, Copy)]
struct Reach<'a, 'g> {
    grounded: &'g Grounded<'a>,
    to: &'a ActPattern,
    /// The node the transition leads on from.
    from: &'g Node<'a>,
    /// What an act without an item of its own after `from` is about.
    about: &'g [usize],
}

/// Add to `about` the members of `more` it lacks; whether it grew.
fn widen(about: &mut Vec<usize>, more: &[usize]) -> bool {
    let before = about.len();
    for m in more {
        if !about.contains(m) {
            about.push(*m);
        }
    }
    about.len() > before
}

/// The graph the transitions span from a set of seed members.
struct Graph<'a> {
    nodes: Vec<Node<'a>>,
    edges: Vec<Edge<'a>>,
}

impl<'a> Graph<'a> {
    /// An empty graph.
    fn new() -> Self {
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
        }
    }

    /// Add the edge from `from` to `to` that `source` grounds, with
    /// `condition`; a second transition for the same edge adds its
    /// condition to it. A transition from a node to itself orders nothing:
    /// a node has any number of records. It comes from a broad `to` that
    /// also matches the item of `from`, and is dropped; one that names the
    /// same item on both sides by kind and article the loader refuses.
    fn connect(
        &mut self,
        from: usize,
        to: usize,
        source: String,
        condition: Option<Condition<'a>>,
    ) {
        if from == to {
            return;
        }
        let at = match self.edges.iter().position(|e| e.from == from && e.to == to) {
            Some(at) => at,
            None => {
                self.edges.push(Edge {
                    from,
                    to,
                    source,
                    conditions: Vec::new(),
                    unconditional: false,
                });
                self.edges.len() - 1
            }
        };
        let edge = &mut self.edges[at];
        match condition {
            Some(condition) if !edge.unconditional => edge.conditions.push(condition),
            Some(_) => {}
            None => {
                edge.unconditional = true;
                edge.conditions.clear();
            }
        }
    }
}

impl RuleResolver {
    /// File under its procedure every item of `law` below schema v0.10.0
    /// whose procedure is not the one of its own article: a submission that
    /// names another article with `requests`. The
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

    /// File every transition of `law` that names an article in both its
    /// `from` and its `to` under each article it names (`<law>#<article>`
    /// split in two), with the article that declares it. A transition that
    /// names an article on one side only joins no items
    /// ([`Self::joined_articles`]), so it is not filed. The index spans the
    /// versions; whether the version in force declares the transition is
    /// checked where it is read.
    pub(crate) fn index_transitions_of(
        index: &mut HashMap<(String, String), Vec<(String, String)>>,
        law_id: &str,
        law: &ArticleBasedLaw,
    ) {
        for (declared_in, transition) in law.transitions() {
            let named = |patterns: &'_ regelrecht_law_model::ActPatterns| {
                patterns
                    .iter()
                    .filter_map(|p| p.article())
                    .map(|a| full_article(a, law_id).into_owned())
                    .collect::<Vec<_>>()
            };
            let (from, to) = (named(&transition.from), named(&transition.to));
            if from.is_empty() || to.is_empty() {
                continue;
            }
            for full in from.iter().chain(&to) {
                let Some((named_law, number)) = full.split_once('#') else {
                    continue;
                };
                let declarers = index
                    .entry((named_law.to_string(), number.to_string()))
                    .or_default();
                let entry = (law_id.to_string(), declared_in.to_string());
                if !declarers.contains(&entry) {
                    declarers.push(entry);
                }
            }
        }
    }

    /// The articles whose items are one procedure with those of `article` of
    /// `law` on `ref_date` (schema v0.10.0): `article` itself, and each
    /// article a transition in force joins to an article already found. A
    /// transition joins two articles when its `from` names one by its
    /// `article` and its `to` the other, and each has an item there that the
    /// pattern names. It reads only the transitions filed under the articles
    /// found ([`Self::index_transitions_of`]), not every regelwerk, so it
    /// costs the size of the procedure and not of the corpus. A regelwerk
    /// below v0.10.0 joins no procedure this way. The articles come in one
    /// order whichever of them is asked for: by law, then as the law lists
    /// them, so the procedure and its name do not depend on where a caller
    /// enters it.
    pub(crate) fn joined_articles<'a>(
        &'a self,
        law: &'a ArticleBasedLaw,
        article: &'a Article,
        ref_date: Option<NaiveDate>,
    ) -> Vec<(&'a ArticleBasedLaw, &'a Article)> {
        let mut found: Vec<(&ArticleBasedLaw, &Article)> = vec![(law, article)];
        let mut at = 0;
        while let Some((own_law, own)) = found.get(at).copied() {
            at += 1;
            for joined in self.joined_to(own_law, own, ref_date) {
                if !found
                    .iter()
                    .any(|(l, a)| l.id == joined.0.id && same_article(a, joined.1))
                {
                    found.push(joined);
                }
            }
        }
        let position = |l: &ArticleBasedLaw, a: &Article| {
            l.articles
                .iter()
                .position(|own| std::ptr::eq(own, a))
                .unwrap_or(usize::MAX)
        };
        found.sort_by(|(la, aa), (lb, ab)| {
            la.id
                .cmp(&lb.id)
                .then_with(|| position(la, aa).cmp(&position(lb, ab)))
        });
        found
    }

    /// The articles a transition in force on `ref_date` joins to `own` of
    /// `own_law` directly ([`Self::joined_articles`]).
    fn joined_to<'a>(
        &'a self,
        own_law: &ArticleBasedLaw,
        own: &Article,
        ref_date: Option<NaiveDate>,
    ) -> Vec<(&'a ArticleBasedLaw, &'a Article)> {
        let mut declarers: Vec<&(String, String)> = self
            .transition_index_entries(&own_law.id, &own.number)
            .collect();
        declarers.sort();
        let mut joined = Vec::new();
        for (declaring_id, declared_in) in declarers {
            let Some(declaring) = self.get_law_for_date(declaring_id, ref_date) else {
                continue;
            };
            let transitions = declaring
                .transitions()
                .filter(|(number, _)| number == declared_in);
            for (_, transition) in transitions {
                for (side, other) in [
                    (&transition.from, &transition.to),
                    (&transition.to, &transition.from),
                ] {
                    if side
                        .iter()
                        .any(|p| names_item(p, &declaring.id, own_law, own))
                    {
                        joined.extend(
                            other
                                .iter()
                                .filter_map(|p| self.named_article(p, &declaring.id, ref_date)),
                        );
                    }
                }
            }
        }
        joined
    }

    /// The article on schema v0.10.0 in force on `ref_date` that `pattern`,
    /// written in `pattern_law`, names by its `article`, where it has an item
    /// the pattern names; `None` otherwise.
    fn named_article<'a>(
        &'a self,
        pattern: &ActPattern,
        pattern_law: &str,
        ref_date: Option<NaiveDate>,
    ) -> Option<(&'a ArticleBasedLaw, &'a Article)> {
        let full = full_article(pattern.article()?, pattern_law);
        let (law_id, number) = full.split_once('#')?;
        let law = self
            .get_law_for_date(law_id, ref_date)
            .filter(|l| l.derives_roles())?;
        let article = law.find_article_by_number(number)?;
        names_item(pattern, pattern_law, law, article).then_some((law, article))
    }

    /// The procedure `key` stands for. A [`GroupKey::Requested`] stands for
    /// the procedure of the article it names, which on schema v0.10.0 holds
    /// the articles the transitions join to it. Any other key stands for
    /// itself.
    fn resolve(key: &GroupKey) -> GroupKey {
        match key {
            GroupKey::Requested { law_id, article } => GroupKey::Article {
                law_id: law_id.clone(),
                article: article.clone(),
            },
            GroupKey::Article { .. } => key.clone(),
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
            if law.derives_roles() {
                articles.extend(self.joined_articles(law, own, ref_date));
            } else {
                articles.push((law, own));
            }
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
                // On schema v0.10.0 every item of a joined article is in
                // the procedure of the article it was joined to.
                let belongs = law.derives_roles() || group_of(law, article, item) == *key;
                if belongs && !members.iter().any(|m| m.item.same_as(item)) {
                    members.extend(members_of(law, article, item));
                }
            }
        }
        members
    }

    /// The items of the procedure `key` on `ref_date`, with the submissions
    /// below schema v0.10.0 that join it by naming one of its articles with
    /// `requests`.
    fn members(&self, key: &GroupKey, ref_date: Option<NaiveDate>) -> Vec<Member<'_>> {
        let mut members = self.group_members(key, ref_date);
        let articles: Vec<(String, String)> = match key {
            GroupKey::Article { law_id, article } => {
                let mut articles = vec![(law_id.clone(), article.clone())];
                for m in &members {
                    let joined = (m.law.id.clone(), m.article.number.clone());
                    if !articles.contains(&joined) {
                        articles.push(joined);
                    }
                }
                articles
            }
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
        let key = &Self::resolve(key);
        let members = self.members(key, ref_date);
        if members.is_empty() {
            return Err(EngineError::ResolutionError(format!(
                "no item in force on this date belongs to {key} (RFC-062)"
            )));
        }
        if let Some(composed) = self.legacy_composed(&members, ref_date) {
            return Ok(composed);
        }
        let transitions = self.transitions_in_force(ref_date);
        let mut graph = Graph::new();
        // From each item: which other items the transitions reach.
        let mut reached_by: Vec<Vec<usize>> = vec![Vec::new(); members.len()];
        // Whether a transition leads on from the item at all.
        let mut leads: Vec<bool> = Vec::with_capacity(members.len());
        for seed in 0..members.len() {
            let mut from_seed = Graph::new();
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
        // Items of one kind that nothing leads to fill one start, such as two
        // applications in two regelwerken for the same decision. An item
        // that a transition reaches is a node of its own, by its article, so
        // two decisions that a transition orders are no two starts. An item
        // from and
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
            graph = Graph::new();
            self.explore(&members, &transitions, start, &mut graph, ref_date)?;
        }
        let name = members[start].basis();
        finish(name, members, graph, None)
    }

    /// The nodes the transitions reach from member `seed`, added to `graph`.
    /// A transition leads from every node its `from` picks to every node its
    /// `to` picks ([`names`]): to each item of the procedure it names, or
    /// where it names none, to the act of its kind under the article that
    /// declares that kind.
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
        graph.nodes.push(Node {
            kind,
            named_in: first.law.id.as_str(),
            article: first.basis(),
            characteristic: first.characteristic(),
            filled_by: Some(seed),
            also: Vec::new(),
            concerns: Vec::new(),
            apart: false,
            led_by: Vec::new(),
            about: Vec::new(),
        });
        let mut queue = VecDeque::from([0usize]);
        while let Some(at) = queue.pop_front() {
            let from = graph.nodes[at].clone();
            let act = Act {
                kind: from.kind,
                article: &from.article,
                characteristic: from.characteristic,
            };
            // What an act without an item of its own that follows `from`
            // is about: the item of `from`, or what `from` is about.
            let about_after: Vec<usize> = match from.filled_by {
                Some(m) => vec![m],
                None => from.about.clone(),
            };
            for grounded in transitions {
                for from_pattern in grounded.transition.from.iter() {
                    if !names(from_pattern, grounded.law_id, &act)
                        || !may_refer_to(from_pattern, grounded.law_id, &from.about, members)
                    {
                        continue;
                    }
                    for to in grounded.transition.to.iter() {
                        if !may_refer_to(to, grounded.law_id, &about_after, members) {
                            continue;
                        }
                        let targets = self.reach(
                            members,
                            Reach {
                                grounded,
                                to,
                                from: &from,
                                about: &about_after,
                            },
                            graph,
                            &mut queue,
                            ref_date,
                        )?;
                        let source = grounded.source();
                        for target in targets.into_iter().filter(|t| *t != at) {
                            let node = &mut graph.nodes[target];
                            if !node.led_by.contains(&source) {
                                node.led_by.push(source.clone());
                            }
                            // An act without an item of its own that one
                            // more node leads to may be about more records:
                            // what leads on from it is looked at again.
                            if node.filled_by.is_none()
                                && widen(&mut node.about, &about_after)
                                && !queue.contains(&target)
                            {
                                queue.push_back(target);
                            }
                            graph.connect(
                                at,
                                target,
                                source.clone(),
                                Condition::of(grounded, from_pattern, to),
                            );
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// The nodes the pattern `reach.to` of a transition picks, added to
    /// `graph` and `queue` where new: the node of each member it names, or
    /// where it names none, the act of its kind under the article that
    /// declares that kind.
    ///
    /// # Errors
    ///
    /// When no regelwerk in force declares the kind, or two declare it by
    /// its short name.
    fn reach<'a>(
        &self,
        members: &[Member<'a>],
        reach: Reach<'a, '_>,
        graph: &mut Graph<'a>,
        queue: &mut VecDeque<usize>,
        ref_date: Option<NaiveDate>,
    ) -> Result<Vec<usize>> {
        let Reach {
            grounded,
            to,
            from,
            about,
        } = reach;
        if self
            .kind_owner(to.kind(), Some(grounded.law_id), ref_date)?
            .is_none()
        {
            return Err(EngineError::InvalidOperation(format!(
                "the transition in {} leads to the kind of act {}, which no regelwerk in \
                 force on this date declares (RFC-062)",
                grounded.source(),
                to.kind()
            )));
        }
        let mut push = |graph: &mut Graph<'a>, node: Node<'a>| {
            graph.nodes.push(node);
            queue.push_back(graph.nodes.len() - 1);
            graph.nodes.len() - 1
        };
        let fillers: Vec<usize> = (0..members.len())
            .filter(|m| {
                let member = &members[*m];
                member.kind().is_some_and(|k| {
                    names(
                        to,
                        grounded.law_id,
                        &Act {
                            kind: k,
                            article: &member.basis(),
                            characteristic: member.characteristic(),
                        },
                    )
                })
            })
            .collect();
        if fillers.is_empty() {
            // An act without an item of its own is performed under the
            // article that declares its kind (RFC-062).
            let article = self
                .kind_article(to.kind(), Some(grounded.law_id), ref_date)?
                .unwrap_or_else(|| from.article.clone());
            let existing = graph.nodes.iter().position(|n| {
                n.filled_by.is_none()
                    && short_kind(n.kind) == short_kind(to.kind())
                    && n.article == article
            });
            let target = match existing {
                Some(target) => target,
                None => push(
                    graph,
                    Node {
                        kind: to.kind(),
                        named_in: grounded.law_id,
                        article,
                        characteristic: to.legal_character().or(from.characteristic),
                        filled_by: None,
                        also: Vec::new(),
                        concerns: Vec::new(),
                        apart: self.kind_recorded_apart(to.kind(), ref_date),
                        led_by: Vec::new(),
                        about: about.to_vec(),
                    },
                ),
            };
            return Ok(vec![target]);
        }
        Ok(fillers
            .into_iter()
            .map(
                |m| match graph.nodes.iter().position(|n| n.filled_by == Some(m)) {
                    Some(target) => target,
                    None => push(
                        graph,
                        Node {
                            kind: to.kind(),
                            named_in: grounded.law_id,
                            article: members[m].basis(),
                            characteristic: members[m].characteristic(),
                            filled_by: Some(m),
                            also: Vec::new(),
                            concerns: Vec::new(),
                            apart: false,
                            led_by: Vec::new(),
                            about: Vec::new(),
                        },
                    ),
                },
            )
            .collect())
    }

    /// Below schema v0.10.0: the procedure of `members` as the stage list
    /// that applies to its decision reads it, a chain of acts; `None` when
    /// a member is on v0.10.0 or later, or no stage list applies.
    fn legacy_composed<'a>(
        &'a self,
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
        let mut graph = Graph::new();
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
                article: decision.basis(),
                characteristic: decision.characteristic(),
                filled_by,
                also: Vec::new(),
                concerns: vec![decision_at],
                apart: false,
                led_by: Vec::new(),
                about: Vec::new(),
            });
            if at > 0 {
                graph.connect(at - 1, at, format!("the procedure '{}'", template.id), None);
            }
        }
        finish(decision.basis(), members.to_vec(), graph, Some(template)).ok()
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
        let key = Self::resolve(key);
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
        let key = Self::resolve(key);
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

/// Whether `pattern`, written in `pattern_law`, names `article` of `law` by
/// its `article` and an item there by its kind and characteristic
/// ([`names`]). A pattern without an `article` names no article.
fn names_item(
    pattern: &ActPattern,
    pattern_law: &str,
    law: &ArticleBasedLaw,
    article: &Article,
) -> bool {
    pattern.article().is_some()
        && article
            .get_produced()
            .into_iter()
            .flat_map(|item| members_of(law, article, item))
            .any(|member| {
                member.kind().is_some_and(|kind| {
                    names(
                        pattern,
                        pattern_law,
                        &Act {
                            kind,
                            article: &member.basis(),
                            characteristic: member.characteristic(),
                        },
                    )
                })
            })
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
    for edge in &graph.edges {
        incoming[edge.to] += 1;
    }
    let mut ready: VecDeque<usize> = (0..n).filter(|i| incoming[*i] == 0).collect();
    let mut order: Vec<usize> = Vec::new();
    while let Some(at) = ready.pop_front() {
        order.push(at);
        for edge in graph.edges.iter().filter(|e| e.from == at) {
            incoming[edge.to] -= 1;
            if incoming[edge.to] == 0 {
                ready.push_back(edge.to);
            }
        }
    }
    if order.len() < n {
        let mut sources: Vec<&str> = graph
            .edges
            .iter()
            .filter(|e| incoming[e.from] > 0 || incoming[e.to] > 0)
            .map(|e| e.source.as_str())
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
        for edge in graph.edges.iter().filter(|e| e.from == *at) {
            for r in std::iter::once(edge.to).chain(after[edge.to].iter().copied()) {
                if !reach.contains(&r) {
                    reach.push(r);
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
    // An item of the kind of a filled node that the transitions do not
    // reach fills it as well, such as a second application in another
    // regelwerk for the same decision: it joined the start
    // ([`RuleResolver::compose`]).
    if legacy_template.is_none() {
        for m in 0..members.len() {
            if places[m].role == Role::Node {
                continue;
            }
            let Some(kind) = members[m].kind() else {
                continue;
            };
            if let Some(at) = graph
                .nodes
                .iter()
                .position(|n| n.filled_by.is_some() && short_kind(n.kind) == short_kind(kind))
            {
                graph.nodes[at].also.push(m);
                places[m] = graph.nodes[at].filled_by.map_or(places[m], |f| places[f]);
            }
        }
    }
    // What each act concerns: its own record; for an act that leads on to
    // other items, the records it leads to; for an act without an item of
    // its own, the records of the acts it follows.
    for at in order.clone() {
        let concerns = match graph.nodes[at].filled_by {
            Some(own) if places[own].leads_on => after[at]
                .iter()
                .filter_map(|r| graph.nodes[*r].filled_by)
                .collect(),
            Some(own) => vec![own],
            None if !graph.nodes[at].concerns.is_empty() => graph.nodes[at].concerns.clone(),
            None => {
                let mut concerns: Vec<usize> = Vec::new();
                for edge in graph.edges.iter().filter(|e| e.to == at) {
                    widen(&mut concerns, &graph.nodes[edge.from].concerns);
                }
                concerns
            }
        };
        graph.nodes[at].concerns = concerns;
    }
    // A node no item fills, of a kind an item fills elsewhere, such as a
    // decision under an article the procedure has no item in, is passed
    // over.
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
            .filter(|e| e.to == *at)
            .map(|e| e.from)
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
        edges: graph.edges,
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
