//! The turns for heavy evaluations: how many run at once on one instance,
//! and how long a request waits for one ([`HeavyWork`]).

use std::num::NonZeroUsize;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use super::ServiceError;

/// How many heavy evaluations one instance runs at once, and how long a
/// request waits for its turn before the service refuses it
/// ([`ServiceError::AtCapacity`]). A heavy evaluation takes a whole decision
/// on every chronicle of the case: a preview, "Waarom", and the decision
/// itself, and the outcomes and tables beside a submission, which take every
/// earlier decision a field of the submission refers to (an objection, an
/// appeal) again with the trace. Its memory adds up per evaluation that runs,
/// so without a limit quick clicks on the decision screen pile up until the
/// instance runs out of memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeavyWork {
    pub limit: NonZeroUsize,
    pub wait: Duration,
}

/// Heavy evaluations at once when `REGELHET_HEAVY_LIMIT` is not set.
pub const DEFAULT_HEAVY_LIMIT: NonZeroUsize = NonZeroUsize::MIN.saturating_add(1);

/// How long a heavy evaluation waits for its turn when
/// `REGELHET_HEAVY_WAIT_SECONDS` is not set: longer than one preview takes,
/// shorter than the platform in front of the server waits for an answer.
pub const DEFAULT_HEAVY_WAIT: Duration = Duration::from_secs(30);

impl Default for HeavyWork {
    fn default() -> Self {
        Self {
            limit: DEFAULT_HEAVY_LIMIT,
            wait: DEFAULT_HEAVY_WAIT,
        }
    }
}

/// The turns for heavy evaluations of one instance ([`HeavyWork`]).
#[derive(Debug)]
pub(super) struct Turns {
    permits: Arc<Semaphore>,
    wait: Duration,
}

impl Turns {
    pub(super) fn new(work: HeavyWork) -> Self {
        Self {
            permits: Arc::new(Semaphore::new(work.limit.get())),
            wait: work.wait,
        }
    }

    /// A turn, once one is free; refused after the wait. A request whose
    /// client goes away while it waits is dropped with its wait, so it never
    /// runs. The turn ends when the permit is dropped: hand it to the work.
    pub(super) async fn take(&self) -> Result<OwnedSemaphorePermit, ServiceError> {
        match tokio::time::timeout(self.wait, Arc::clone(&self.permits).acquire_owned()).await {
            Ok(Ok(permit)) => Ok(permit),
            Ok(Err(_)) => Err(ServiceError::Internal(
                "the turns for heavy evaluations are closed".into(),
            )),
            Err(_) => Err(ServiceError::AtCapacity),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_heavy_evaluation_past_the_limit_waits_and_is_refused_after_the_wait() {
        let turns = Turns::new(HeavyWork {
            limit: NonZeroUsize::MIN,
            wait: Duration::from_millis(10),
        });
        let first = turns.take().await.unwrap();
        assert!(matches!(turns.take().await, Err(ServiceError::AtCapacity)));
        drop(first);
        assert!(turns.take().await.is_ok());
    }
}
