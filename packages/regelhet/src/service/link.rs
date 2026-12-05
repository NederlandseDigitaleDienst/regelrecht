//! The link with the servers of other cells: which party this server works
//! for, which cells it exchanges records with, what goes out to them, and
//! the external parties as the admin panel shows them.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use regelrecht_cel::Gram;
use regelrecht_poc_chronolexografie::kern;
use regelrecht_poc_chronolexografie::stand::Stand;
use regelrecht_poc_chronolexografie::verzoek;
use serde_json::Value;

use crate::external;
use crate::store::{Actor, IdempotencyKey, StoredChronicle};

use super::{Service, ServiceError, Step, TakeOver, Waiting, blocking, restore, stands_of};

/// What a link with the servers of other cells makes of this one
/// ([`Service::with_link`]).
#[derive(Debug, Clone, Default)]
pub(super) struct LinkRole {
    /// The external party this server works for, when it is not the
    /// executor's: its staff log in here and record its acts themselves.
    party: Option<String>,
    /// The cells whose own servers this one exchanges records with.
    linked: BTreeSet<String>,
    /// Whether the executor's admin may still enter what a linked party did
    /// ([`Service::with_fallback_entry`]).
    fallback: bool,
}

/// A record of the cell this server works for that the server of the cell
/// `to` has not received yet ([`Service::outbound`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Outbound {
    pub to: String,
    pub gram: Gram,
}

/// An external party as the admin panel shows it ([`Service::external_parties`]).
#[derive(Debug, Clone, PartialEq)]
pub struct ExternalParty {
    /// The cell, by its recording actor.
    pub cell: String,
    /// The name a screen shows for it.
    pub name: String,
    /// Whether it has a server of its own and is entered for here as a
    /// fallback only ([`Service::enters_as_fallback`]).
    pub fallback: bool,
    /// The submissions in its chronicle that wait for its decision, each
    /// with the record to decide after when an earlier decision was revoked.
    pub open: Vec<Waiting>,
    /// Its decisions of which no other cell received a copy yet.
    pub unsent: Vec<Gram>,
    /// The requests of the executor it received and did not answer yet,
    /// each by its receipt in the party's chronicle.
    pub requests: Vec<OpenRequest>,
    /// The requests it answered, each with its answer, latest first: only on
    /// the party's own server ([`Service::party`]), where its staff look
    /// back at their own work. The executor's admin panel never gets them,
    /// since it shows of a party only what an input needs.
    pub answered: Vec<AnsweredRequest>,
}

/// A request an external party answered, as its own server shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct AnsweredRequest {
    /// Its receipt in the party's chronicle.
    pub received: Gram,
    /// The party's answer, in its own chronicle.
    pub answer: Gram,
}

/// A request of the executor that an external party received and did not
/// answer yet, as the admin panel shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenRequest {
    /// Its receipt in the party's chronicle: what the request holds.
    pub received: Gram,
    /// The fact by which the party answers it, `<regelwerk>#<article>#<fact>`.
    pub answer: String,
}

impl Service {
    /// Whether `cell` is a cell of the case other than the executor: a
    /// party whose acts an admin enters in the admin panel.
    pub fn is_external(&self, cell: &str) -> bool {
        cell != self.executor() && self.cells.iter().any(|c| c == cell)
    }

    /// This service linked with the servers of the cells `linked`, working
    /// for the external party `party` when given and else for the executor.
    ///
    /// # Errors
    ///
    /// [`ServiceError::UnknownCell`] when `party` is no external party of
    /// the case, or a linked cell is no cell of the case or is the cell
    /// this server works for itself.
    pub fn with_link(
        mut self,
        party: Option<&str>,
        linked: impl IntoIterator<Item = String>,
    ) -> Result<Self, ServiceError> {
        if let Some(party) = party.filter(|p| !self.is_external(p)) {
            return Err(ServiceError::UnknownCell(party.to_string()));
        }
        let own = party.unwrap_or(self.executor()).to_string();
        let linked: BTreeSet<String> = linked.into_iter().collect();
        if let Some(cell) = linked
            .iter()
            .find(|c| **c == own || !self.cells.contains(*c))
        {
            return Err(ServiceError::UnknownCell(cell.clone()));
        }
        self.link = LinkRole {
            party: party.map(str::to_string),
            linked,
            fallback: self.link.fallback,
        };
        Ok(self)
    }

    /// Let the executor's admin enter what a linked party did after all,
    /// for when that party's own server does not work. The executor's
    /// receipt of what is entered this way crosses the link as any of its
    /// records, so the party's server holds the request as answered once it
    /// is reachable. An answer the party recorded itself in the meantime is
    /// then a second answer, which nothing reconciles. Meant for trying the
    /// process out, so a deployment allows it in test mode only.
    #[must_use]
    pub fn with_fallback_entry(mut self, allowed: bool) -> Self {
        self.link.fallback = allowed;
        self
    }

    /// Whether an admin on the executor's server enters for the linked cell
    /// `cell` as a fallback only ([`Service::with_fallback_entry`]).
    pub fn enters_as_fallback(&self, cell: &str) -> bool {
        self.party().is_none() && self.link.fallback && self.is_linked(cell)
    }

    /// The external party this server works for, when it is not the
    /// executor's own server ([`Service::with_link`]).
    pub fn party(&self) -> Option<&str> {
        self.link.party.as_deref()
    }

    /// The cell whose records this server makes itself and sends over its
    /// links: the party it works for, or else the executor.
    pub fn own_cell(&self) -> &str {
        self.party().unwrap_or(self.executor())
    }

    /// Whether the cell `cell` has a server of its own this one is linked
    /// with.
    pub fn is_linked(&self, cell: &str) -> bool {
        self.link.linked.contains(cell)
    }

    /// The external parties the executor asks something of by its own
    /// policy (`verzoek::gevraagde_cellen`), today: the parties that do work
    /// of their own in the process, which a deployment may give a server of
    /// their own.
    ///
    /// # Errors
    ///
    /// When the clock fails or the kern cannot read an article of the policy.
    pub async fn asked_parties(&self) -> Result<Vec<String>, ServiceError> {
        let corpus = Arc::clone(&self.corpus);
        let today = self.today().await?;
        blocking(move || {
            let cellen = corpus.cell()?;
            Ok(verzoek::gevraagde_cellen(&corpus, &cellen, today)?)
        })
        .await
    }

    /// The cells this server is linked with, in their own order.
    pub fn linked_cells(&self) -> impl Iterator<Item = &str> {
        self.link.linked.iter().map(String::as_str)
    }

    /// Whether a person on this server enters what the external party
    /// `cell` did: on the party's own server only that party, and on the
    /// executor's every party without a server of its own, or with one when
    /// the fallback is allowed ([`Service::with_fallback_entry`]).
    pub fn enters_for(&self, cell: &str) -> bool {
        match self.party() {
            Some(party) => party == cell,
            None => self.is_external(cell) && (!self.is_linked(cell) || self.link.fallback),
        }
    }

    /// The records of this server's own cell that a linked cell records a
    /// receipt of (`kern::ontvangers`) and whose server has not confirmed
    /// them yet, in the order of the chronicle. The chronicle is the
    /// outbox: nothing else is kept of a record still to send.
    ///
    /// A record that came about over a link is never sent: the receipt this
    /// cell made of a linked cell's fact is the other half of that same
    /// message, and sending it would bring the fact back to its sender.
    ///
    /// # Errors
    ///
    /// When the store fails or the kern cannot read a record's article.
    pub async fn outbound(&self) -> Result<Vec<Outbound>, ServiceError> {
        if self.link.linked.is_empty() {
            return Ok(Vec::new());
        }
        let read = self.read().await?;
        let corpus = Arc::clone(&self.corpus);
        let own = self.own_cell().to_string();
        let linked = self.link.linked.clone();
        let over_a_link: BTreeSet<String> = read
            .chronicles
            .iter()
            .flat_map(|c| &c.grams)
            .filter(|g| g.recorded_via == Some(crate::store::Channel::Link))
            .map(|g| g.gram.id.clone())
            .collect();
        let candidates = blocking(move || {
            let cellen = restore(&corpus, read)?;
            let engine = corpus.service()?;
            let (cell, _) = cellen.voor(&own)?;
            let mut out = Vec::new();
            let sent_from_here = cell
                .grams()
                .iter()
                .filter(|g| g.recording_actor == own && !over_a_link.contains(&g.id));
            for gram in sent_from_here {
                for to in kern::ontvangers(engine, &cellen, gram)? {
                    if linked.contains(&to) {
                        out.push(Outbound {
                            to,
                            gram: gram.clone(),
                        });
                    }
                }
            }
            Ok(out)
        })
        .await?;
        let mut delivered: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for to in &self.link.linked {
            delivered.insert(to.clone(), self.store.delivered(to).await?);
        }
        Ok(candidates
            .into_iter()
            .filter(|o| !delivered.get(&o.to).is_some_and(|d| d.contains(&o.gram.id)))
            .collect())
    }

    /// Keep that the server of the cell `to` confirmed the record `gram`.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub async fn confirm_delivery(&self, gram: &str, to: &str) -> Result<(), ServiceError> {
        Ok(self.store.mark_delivered(gram, to).await?)
    }

    /// Take over the record `id` that the server of the linked cell `from`
    /// made and sent: that cell records the fact here too, on the day it
    /// recorded it there, and what the fact sends this server's own cell
    /// arrives in the same commit. A record taken over before is answered
    /// as it was then and recorded once, under a key made of the cell and
    /// the record's id.
    ///
    /// With `follow_clock`, in test mode, the test clock then moves on to
    /// the record's day when the sender's clock is ahead: each server of a
    /// test setup has a clock of its own, and the next step here must not
    /// fall before the record just taken over.
    ///
    /// # Errors
    ///
    /// [`ServiceError::UnknownCell`] when `from` is no linked cell, and
    /// what [`Service::perform`] refuses.
    pub async fn take_over(
        &self,
        from: &str,
        id: &str,
        step: TakeOver,
        follow_clock: bool,
    ) -> Result<Value, ServiceError> {
        if !self.is_linked(from) || step.cell != from {
            return Err(ServiceError::UnknownCell(from.to_string()));
        }
        let key: IdempotencyKey = format!("koppeling:{from}:{id}")
            .parse()
            .map_err(ServiceError::Refused)?;
        let on = step.on;
        let actor = Actor {
            account: from.to_string(),
            channel: crate::store::Channel::Link,
        };
        let answer = self
            .perform(Some(key), Step::TakeOver(step), &actor)
            .await?;
        if follow_clock && on > self.today().await? {
            self.store.set_test_day(on).await?;
        }
        Ok(answer)
    }

    /// Per external party, in the order of the case, what the admin panel
    /// needs to enter its acts: the submissions that wait for its decision
    /// and its decisions of which no copy was received yet. Not its
    /// chronicle: what else the party recorded stays out of view.
    ///
    /// # Errors
    ///
    /// When the store fails, or the kern cannot read a record's article.
    pub async fn external_parties(&self) -> Result<Vec<ExternalParty>, ServiceError> {
        // One read for both, so a commit in between cannot show a request
        // as open beside a standing that already holds its answer.
        let read = self.read().await?;
        let corpus = Arc::clone(&self.corpus);
        let (requests, chronicles, stands) = blocking(move || {
            let chronicles: Vec<Vec<Gram>> = read
                .chronicles
                .iter()
                .cloned()
                .map(StoredChronicle::into_grams)
                .collect();
            let stands = stands_of(&corpus, &chronicles)?;
            let cellen = restore(&corpus, read)?;
            let requests = verzoek::verzoeken(&corpus, &cellen)?;
            Ok((requests, chronicles, stands))
        })
        .await?;
        let afleiding = &self.corpus.afleiding;
        let chronicles: Vec<(&str, Vec<Gram>, Stand)> = self
            .cells
            .iter()
            .map(String::as_str)
            .zip(chronicles)
            .zip(stands)
            .map(|((cell, grams), stand)| (cell, grams, stand))
            .collect();
        let parties = chronicles
            .iter()
            .filter(|(cell, _, _)| self.enters_for(cell))
            .map(|(cell, grams, stand)| {
                let elsewhere: Vec<&Gram> = chronicles
                    .iter()
                    .filter(|(other, _, _)| other != cell)
                    .flat_map(|(_, g, _)| g)
                    .collect();
                ExternalParty {
                    cell: (*cell).to_string(),
                    name: self.corpus.cel_naam(cell).to_string(),
                    fallback: self.enters_as_fallback(cell),
                    open: stand.open(grams).into_iter().map(Waiting::from).collect(),
                    unsent: external::unsent(grams, &elsewhere, stand, afleiding)
                        .into_iter()
                        .cloned()
                        .collect(),
                    requests: requests
                        .iter()
                        .filter(|r| r.aan == *cell && r.open())
                        .filter_map(|r| {
                            Some(OpenRequest {
                                received: r.ontvangen.clone()?,
                                answer: r.antwoordfeit.clone()?,
                            })
                        })
                        .collect(),
                    answered: requests
                        .iter()
                        .rev()
                        .filter(|r| r.aan == *cell && self.party() == Some(*cell))
                        .filter_map(|r| {
                            Some(AnsweredRequest {
                                received: r.ontvangen.clone()?,
                                answer: r.antwoord.clone()?,
                            })
                        })
                        .collect(),
                }
            })
            .collect();
        Ok(parties)
    }
}
