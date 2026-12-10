//! A clock that takes its day from the server of another cell
//! (`REGELHET_KLOK_VAN`): each time a step asks the day, this server asks
//! that one (`klok`), so one admin sets the day for both. Two servers with
//! a test clock each would otherwise let the inspection service date its
//! inspection before the application it answers, which its cell refuses.
//!
//! The question exists in test mode only, the one mode this build has. A
//! server whose own clock follows another does not answer it, so two
//! servers cannot follow each other in a circle.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::NaiveDate;

use super::wire::{Question, Reply};
use super::{Link, LinkError, LinkFailure};
use crate::clock::{Clock, ClockError};

/// The clock of the server of the linked cell `cell`.
#[derive(Debug)]
pub struct PeerClock {
    cell: String,
    link: Arc<Link>,
}

impl PeerClock {
    /// The clock of `cell`, asked over `link`.
    ///
    /// # Errors
    ///
    /// [`LinkError::ClockOfUnlinked`] when `link` has no such cell.
    pub fn new(cell: &str, link: Arc<Link>) -> Result<Self, LinkError> {
        if !link.cells().any(|c| c == cell) {
            return Err(LinkError::ClockOfUnlinked(cell.to_string()));
        }
        Ok(Self {
            cell: cell.to_string(),
            link,
        })
    }
}

#[async_trait]
impl Clock for PeerClock {
    async fn today(&self) -> Result<NaiveDate, ClockError> {
        match self.link.ask(&self.cell, &Question::Klok {}).await? {
            Reply::Klok { vandaag } => Ok(vandaag),
            _ => Err(ClockError::Peer(LinkFailure::Unreachable {
                cell: self.cell.clone(),
                name: self.link.name_of(&self.cell),
                reason: "it answered another question than `klok`".into(),
            })),
        }
    }

    fn follows(&self) -> Option<&str> {
        Some(&self.cell)
    }
}
