//! The timeline of one application: every record that happened about it, in
//! the order it happened, and what can or must happen next. One derivation
//! for both sides; the citizen and the employee each get it kept to what
//! they may see ([`Timeline::within`]).
//!
//! Which records belong to the application, and their order, the kern says
//! ([`tijdlijn`]). What comes next is read from what the kern already knows
//! about those records, never from a step of a particular law:
//!
//! - a submission that waits for a decision ([`Stand::open`]): the cell that
//!   decides on it is to act, the executor or an external party;
//! - a fact the law requires for one of its records and nobody recorded yet
//!   ([`Pending`], `requires[].when`, RFC-060 and RFC-061): the cell that
//!   records it is to act, by a person or by its system, or another
//!   authority the case has no cell for;
//! - a decision of an external party not sent to the cell it concerns
//!   ([`external::unsent`]);
//! - a decision that still counts and gives the field a submission form
//!   reads as its deadline ([`kern::termijnvelden`]), with that day not
//!   passed and no such submission against it yet: whoever may submit
//!   against it can do so until then.
//!
//! [`kern::termijnvelden`]: regelrecht_poc_chronolexografie::kern::termijnvelden

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use regelrecht_cel::Gram;
use regelrecht_poc_chronolexografie::casus::Afleiding;
use regelrecht_poc_chronolexografie::stand::{Rol, Stand};
use regelrecht_poc_chronolexografie::tijdlijn;
use serde::Serialize;
use serde_json::Value;

use crate::external;

/// Who is to act next. On the wire in Dutch, as the rest of the API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Actor {
    /// A person of the executor.
    #[serde(rename = "uitvoerder")]
    Executor,
    /// The system of a cell, which records a fact the law requires by
    /// itself (`executors: system` in the cell).
    #[serde(rename = "systeem")]
    System,
    /// An external party of the case; in this server an admin enters what it
    /// does, in the admin panel. Also an authority the case has no cell for.
    #[serde(rename = "externe_partij")]
    External,
    /// Whoever may make a submission against a decision.
    #[serde(rename = "indiener")]
    Submitter,
}

/// A fact the law requires for a record and nobody recorded yet, as the
/// service reads it from each cell ([`regelrecht_cel::PendingFact`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Pending {
    /// The fact, `<regelwerk>#<article>#<fact>`.
    pub fact: String,
    /// The record it is required for.
    pub record: String,
    /// The first day it can be recorded.
    pub since: NaiveDate,
    /// Who records it.
    pub by: RecordedBy,
}

/// Who records a pending fact.
#[derive(Debug, Clone, PartialEq)]
pub enum RecordedBy {
    /// A person of the cell `cell`.
    Person { cell: String },
    /// The system of the cell `cell`.
    System { cell: String },
    /// The authority `authority`, the cell `cell` when the case has one for
    /// it.
    Elsewhere {
        authority: String,
        cell: Option<String>,
    },
}

/// One thing that can or must happen next.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "soort", rename_all = "snake_case")]
pub enum Next {
    /// The cell `cel` decides on the submission `op`; with `na` again, after
    /// that record.
    Besluit {
        wie: Actor,
        cel: String,
        op: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        na: Option<String>,
    },
    /// The fact `feit` is to be recorded for the record `op`, from the day
    /// `vanaf`: by the cell `cel` when the case has one for it, otherwise by
    /// the authority `door`.
    Feit {
        wie: Actor,
        #[serde(skip_serializing_if = "Option::is_none")]
        cel: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        door: Option<String>,
        op: String,
        feit: String,
        vanaf: NaiveDate,
    },
    /// The cell `cel` sends a copy of its decision `op`.
    Toezending { wie: Actor, cel: String, op: String },
    /// A submission against the decision `op` can be made until `tot`, the
    /// value of its output `veld`.
    Termijn {
        wie: Actor,
        op: String,
        veld: String,
        tot: NaiveDate,
    },
}

impl Next {
    /// The ids of the records it names.
    fn ids(&self) -> impl Iterator<Item = &str> {
        let (op, na) = match self {
            Self::Besluit { op, na, .. } => (op, na.as_deref()),
            Self::Feit { op, .. } | Self::Toezending { op, .. } | Self::Termijn { op, .. } => {
                (op, None)
            }
        };
        std::iter::once(op.as_str()).chain(na)
    }
}

/// The timeline of one application.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Timeline {
    /// The application at the top; left out for a reader who may not learn
    /// its id ([`Timeline::within`]).
    #[serde(rename = "stuk", skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    /// The records that belong to it, in the order they happened.
    #[serde(rename = "grammen")]
    pub grams: Vec<Gram>,
    /// What the kern says of those records: what each is, which are revoked
    /// and what answers each submission.
    pub stand: Stand,
    /// Per record a cell's system recorded, the article that declares its
    /// fact.
    pub door_het_systeem: BTreeMap<String, String>,
    /// What can or must happen next.
    #[serde(rename = "volgende")]
    pub next: Vec<Next>,
}

impl Timeline {
    /// What of it a reader gets who may see the records for which `shown`
    /// holds, and learn the ids for which `named` holds: those records, the
    /// entries of the standing that name no other id ([`Stand::binnen`]),
    /// and the next steps that name no other id. A citizen sees and names
    /// the records of their dossier; an employee sees the executor's own
    /// records and may learn the id of what reached it from another cell,
    /// as for why a decision came out so. No other id reaches the reader.
    #[must_use]
    pub fn within(self, shown: impl Fn(&str) -> bool, named: impl Fn(&str) -> bool) -> Self {
        Self {
            root: self.root.filter(|r| named(r)),
            grams: self.grams.into_iter().filter(|g| shown(&g.id)).collect(),
            stand: self.stand.binnen(&named),
            door_het_systeem: self
                .door_het_systeem
                .into_iter()
                .filter(|(id, _)| shown(id))
                .collect(),
            next: self
                .next
                .into_iter()
                .filter(|n| n.ids().all(&named))
                .collect(),
        }
    }
}

/// What the timeline is derived from: every chronicle of the case as it is
/// now, with what the kern says of each.
pub struct Sources<'a> {
    /// Per cell of the case, in its order: its id, its records and its
    /// standing.
    pub cells: &'a [(String, Vec<Gram>, Stand)],
    pub executor: &'a str,
    /// The facts the law requires of the cells and nobody recorded yet.
    pub pending: &'a [Pending],
    pub afleiding: &'a Afleiding,
    /// Per submission article, the field that holds its deadline.
    pub deadlines: &'a BTreeMap<String, String>,
    pub by_policy: &'a BTreeMap<String, String>,
    pub today: NaiveDate,
}

/// The timeline of the application the record `id` belongs to; `None` when
/// no cell holds `id`.
pub fn derive(src: &Sources<'_>, id: &str) -> Option<Timeline> {
    // Every record names the record it hangs under itself: a fact required
    // for a record refers to it, or holds it as received.
    let onder = BTreeMap::new();
    let all: Vec<&Gram> = src.cells.iter().flat_map(|(_, g, _)| g).collect();
    let root = tijdlijn::wortel(&all, &onder, id)?;
    let chronicles: Vec<&[Gram]> = src.cells.iter().map(|(_, g, _)| g.as_slice()).collect();
    let grams: Vec<Gram> = tijdlijn::stukken(&chronicles, &onder, &root.id)
        .into_iter()
        .cloned()
        .collect();
    let ids: BTreeSet<&str> = grams.iter().map(|g| g.id.as_str()).collect();
    let within = |x: &str| ids.contains(x);

    let mut stand = Stand::default();
    for (_, _, s) in src.cells {
        stand.neem_op(s.clone().binnen(within));
    }
    let mut next = Vec::new();
    decisions(src, &within, &mut next);
    facts(src, &within, &mut next);
    copies(src, &within, &mut next);
    deadlines(src, &grams, &stand, &mut next);
    let door_het_systeem = src
        .by_policy
        .iter()
        .filter(|(id, _)| within(id))
        .map(|(id, artikel)| (id.clone(), artikel.clone()))
        .collect();
    Some(Timeline {
        root: Some(root.id.clone()),
        grams,
        stand,
        door_het_systeem,
        next,
    })
}

/// The submissions that wait for a decision of the cell that holds them.
fn decisions(src: &Sources<'_>, within: &dyn Fn(&str) -> bool, next: &mut Vec<Next>) {
    for (cel, grams, stand) in src.cells {
        for open in stand.open(grams).into_iter().filter(|o| within(&o.stuk.id)) {
            next.push(Next::Besluit {
                wie: actor_of(src, cel),
                cel: cel.clone(),
                op: open.stuk.id.clone(),
                na: open.na.map(str::to_string),
            });
        }
    }
}

/// The facts the law requires for a record of the application and nobody
/// recorded yet.
fn facts(src: &Sources<'_>, within: &dyn Fn(&str) -> bool, next: &mut Vec<Next>) {
    for p in src.pending.iter().filter(|p| within(&p.record)) {
        let (wie, cel, door) = match &p.by {
            RecordedBy::Person { cell } => (actor_of(src, cell), Some(cell.clone()), None),
            RecordedBy::System { cell } => (Actor::System, Some(cell.clone()), None),
            RecordedBy::Elsewhere {
                cell: Some(cell), ..
            } => (actor_of(src, cell), Some(cell.clone()), None),
            RecordedBy::Elsewhere {
                authority,
                cell: None,
            } => (Actor::External, None, Some(authority.clone())),
        };
        next.push(Next::Feit {
            wie,
            cel,
            door,
            op: p.record.clone(),
            feit: p.fact.clone(),
            vanaf: p.since,
        });
    }
}

/// The decisions of external parties not sent yet.
fn copies(src: &Sources<'_>, within: &dyn Fn(&str) -> bool, next: &mut Vec<Next>) {
    for (cel, grams, stand) in src.cells.iter().filter(|(c, _, _)| c != src.executor) {
        let elsewhere: Vec<&Gram> = src
            .cells
            .iter()
            .filter(|(other, _, _)| other != cel)
            .flat_map(|(_, g, _)| g)
            .collect();
        for d in external::unsent(grams, &elsewhere, stand, src.afleiding) {
            if within(&d.id) {
                next.push(Next::Toezending {
                    wie: Actor::External,
                    cel: cel.clone(),
                    op: d.id.clone(),
                });
            }
        }
    }
}

/// The deadlines that run: per decision in `grams` that still counts, each
/// output that a submission form reads as its deadline, with that day not
/// passed and no submission with that deadline made against it yet.
fn deadlines(src: &Sources<'_>, grams: &[Gram], stand: &Stand, next: &mut Vec<Next>) {
    let fields: BTreeSet<&String> = src.deadlines.values().collect();
    for d in grams
        .iter()
        .filter(|g| stand.is(&g.id, Rol::Besluit) && !stand.herroepen.contains_key(&g.id))
    {
        for veld in &fields {
            let Some(tot) = d
                .outputs
                .get(*veld)
                .and_then(Value::as_str)
                .and_then(|s| s.parse::<NaiveDate>().ok())
            else {
                continue;
            };
            let against = grams.iter().any(|s| {
                stand.is(&s.id, Rol::Indiening)
                    && src.deadlines.get(&s.basis) == Some(*veld)
                    && (s.refers_to.as_deref() == Some(d.id.as_str())
                        || s.received.as_ref().is_some_and(|r| r.id == d.id))
            });
            if tot >= src.today && !against {
                next.push(Next::Termijn {
                    wie: Actor::Submitter,
                    op: d.id.clone(),
                    veld: (*veld).clone(),
                    tot,
                });
            }
        }
    }
}

/// Who acts for the cell `cel`: a person of the executor, or an external
/// party.
fn actor_of(src: &Sources<'_>, cel: &str) -> Actor {
    if cel == src.executor {
        Actor::Executor
    } else {
        Actor::External
    }
}
