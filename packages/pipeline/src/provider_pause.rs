//! The provider an enrich worker holds back, on record for the people waiting.
//!
//! The worker decides each poll whether a provider's hourly runs are used up
//! (see the hourly cap in [`crate::worker`]) and then skips that provider's
//! jobs. That decision lives in the worker's environment; this module writes
//! it to `enrich_provider_pauses`, so the editor-api can say why a pending
//! enrichment does not start and which providers it could run on instead.
//!
//! Two halves: [`PauseRecorder`] is the worker's, [`CurrentPauses`] the
//! reader's. Neither knows a provider by name: which provider is capped is the
//! worker's to say, and the names a run can move to are
//! [`crate::enrich::ENRICH_PROVIDERS`].
//!
//! Workers that share a database write the same row, so they must share the
//! cap settings (`ENRICH_HOURLY_LIMIT`, `ENRICH_NIGHT_MULTIPLIER`). A second
//! deployment with other settings on the same database is not supported: the
//! row would follow whoever wrote last and go back and forth. The one case
//! that is handled is a worker on its way out, during a rolling deploy or a
//! restart with new settings: every worker writes its decision again every
//! five minutes, and every row expires, so what the departing one wrote last
//! does not stay.

use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use serde::Serialize;
use sqlx::PgPool;

use crate::enrich::ENRICH_PROVIDERS;
use crate::error::Result;
use crate::models::{JobStatus, JobType};

/// How long a worker trusts what it last wrote before it writes it again.
/// Workers share the row: one that still holds the provider back can write
/// after another cleared, and the other way around. Writing again bounds how
/// long the row says something this worker does not.
const REASSERT_AFTER: TimeDelta = TimeDelta::minutes(5);

/// How long a worker can go without writing its pause again, beyond the
/// time it is busy: one reassert, as the margin on [`no_budget_expiry`].
const NO_BUDGET_MARGIN: Duration = Duration::from_secs(5 * 60);

/// How long a pause without a budget stays valid after its last write, for a
/// worker that runs a job for at most `job_timeout` and then waits at most
/// `max_poll_interval` for its next poll. The worker only writes at a poll,
/// and runs its jobs inline; an expiry shorter than that would let the pause
/// lapse in the middle of a job.
#[must_use]
pub fn no_budget_expiry(job_timeout: Duration, max_poll_interval: Duration) -> Duration {
    job_timeout
        .saturating_add(max_poll_interval)
        .saturating_add(NO_BUDGET_MARGIN)
}

/// Why a worker holds a provider back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pause {
    /// The provider reached `cap` runs in this clock hour, which ends at
    /// `until` (see [`crate::job_queue::HourlyRuns::hour_ends_at`]).
    HourlyCap { cap: u32, until: DateTime<Utc> },
    /// The provider has no hourly budget: it does not run in this deployment.
    /// The pause has no end of its own; the record of it lapses `expires_in`
    /// after its last write (see [`no_budget_expiry`]).
    NoBudget { expires_in: Duration },
}

/// Record that `provider` is held back. The row expires at the end of the
/// clock hour for a cap that was reached, and for a provider without a budget
/// as long after this write as the pause says.
///
/// Idempotent: every worker that holds the provider back writes the same row.
///
/// # Errors
///
/// Returns an error when the statement fails.
pub async fn record_pause(pool: &PgPool, provider: &str, pause: Pause) -> Result<()> {
    let (cap, until) = match pause {
        // A cap beyond i32 is recorded as the largest one the column holds.
        Pause::HourlyCap { cap, until } => (i32::try_from(cap).unwrap_or(i32::MAX), Some(until)),
        Pause::NoBudget { .. } => (0, None),
    };
    let expires_in = match pause {
        Pause::NoBudget { expires_in } => expires_in.as_secs_f64(),
        Pause::HourlyCap { .. } => 0.0,
    };
    sqlx::query(
        r#"
        INSERT INTO enrich_provider_pauses (provider, hourly_cap, paused_until)
        VALUES ($1, $2, COALESCE($3, now() + make_interval(secs => $4)))
        ON CONFLICT (provider) DO UPDATE
        SET hourly_cap = EXCLUDED.hourly_cap,
            paused_until = EXCLUDED.paused_until,
            recorded_at = now()
        "#,
    )
    .bind(provider)
    .bind(cap)
    .bind(until)
    .bind(expires_in)
    .execute(pool)
    .await?;
    Ok(())
}

/// Remove the pause of `provider`: the worker claims its jobs again.
///
/// # Errors
///
/// Returns an error when the statement fails.
pub async fn clear_pause(pool: &PgPool, provider: &str) -> Result<()> {
    sqlx::query("DELETE FROM enrich_provider_pauses WHERE provider = $1")
        .bind(provider)
        .execute(pool)
        .await?;
    Ok(())
}

/// What a worker last wrote about its capped provider, and when.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Recorded {
    /// Nothing yet since this worker started: the table may hold anything.
    Unknown,
    Clear {
        at: DateTime<Utc>,
    },
    Paused {
        pause: Pause,
        at: DateTime<Utc>,
    },
}

impl Recorded {
    /// Whether `decision` has to be written at `now`: it differs from the
    /// last write, or that write is [`REASSERT_AFTER`] old. A cap reached in
    /// a new hour differs through its `until`.
    fn needs_write(self, decision: Option<Pause>, now: DateTime<Utc>) -> bool {
        let (same, at) = match (self, decision) {
            (Recorded::Clear { at }, None) => (true, at),
            (Recorded::Paused { pause, at }, Some(decided)) => (pause == decided, at),
            _ => return true,
        };
        !same || now - at >= REASSERT_AFTER
    }
}

/// Keeps the recorded pause of one provider in step with what the worker
/// decides each poll, without a write per poll.
#[derive(Debug)]
pub struct PauseRecorder {
    provider: &'static str,
    recorded: Recorded,
}

impl PauseRecorder {
    /// A recorder for `provider` that has written nothing yet, so the first
    /// [`sync`](Self::sync) always writes: a pause left by an earlier worker
    /// with other settings does not outlive the restart.
    #[must_use]
    pub fn new(provider: &'static str) -> Self {
        Self {
            provider,
            recorded: Recorded::Unknown,
        }
    }

    /// The provider this recorder writes about.
    #[must_use]
    pub fn provider(&self) -> &'static str {
        self.provider
    }

    /// Bring the record in step with this poll's decision at `now`: `Some`
    /// when the provider is held back, `None` when its jobs are claimed. The
    /// clock is a parameter so that a test can let time pass.
    ///
    /// Both outcomes are written again every five minutes, the delete
    /// included: another worker on the same queue may have written the
    /// opposite in between.
    ///
    /// A failure is logged and tried again at the next poll; the record is
    /// for display and must not stop the worker.
    pub async fn sync(&mut self, pool: &PgPool, decision: Option<Pause>, now: DateTime<Utc>) {
        if !self.recorded.needs_write(decision, now) {
            return;
        }
        let written = match decision {
            Some(pause) => record_pause(pool, self.provider, pause)
                .await
                .map(|()| Recorded::Paused { pause, at: now }),
            None => clear_pause(pool, self.provider)
                .await
                .map(|()| Recorded::Clear { at: now }),
        };
        match written {
            Ok(recorded) => self.recorded = recorded,
            Err(e) => {
                tracing::warn!(error = %e, provider = self.provider, "failed to write the provider pause");
            }
        }
    }
}

/// Why a pending run does not start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WaitReason {
    /// The provider's runs of this hour are used up.
    HourlyLimit,
    /// The provider has no hourly budget in this deployment: it does not run.
    NoBudget,
}

/// What a pending enrichment waits for, as the editor shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunWait {
    pub reason: WaitReason,
    /// The provider that is held back: the one the run was requested with.
    pub provider: String,
    /// When the provider's jobs are claimed again: the end of the clock
    /// hour. `None` for [`WaitReason::NoBudget`], which has no end.
    pub until: Option<DateTime<Utc>>,
    /// The providers that are not held back, which the run could move to.
    pub alternatives: Vec<String>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct ProviderPause {
    provider: String,
    hourly_cap: i32,
    paused_until: DateTime<Utc>,
}

impl ProviderPause {
    fn reason(&self) -> WaitReason {
        if self.hourly_cap > 0 {
            WaitReason::HourlyLimit
        } else {
            WaitReason::NoBudget
        }
    }
}

/// The pauses that hold now: those that have not expired.
#[derive(Debug, Clone, Default)]
pub struct CurrentPauses(Vec<ProviderPause>);

impl CurrentPauses {
    /// Read the current pauses.
    ///
    /// # Errors
    ///
    /// Returns an error when the query fails.
    pub async fn load(pool: &PgPool) -> Result<Self> {
        let pauses = sqlx::query_as::<_, ProviderPause>(
            "SELECT provider, hourly_cap, paused_until FROM enrich_provider_pauses \
             WHERE paused_until > now() \
             ORDER BY provider",
        )
        .fetch_all(pool)
        .await?;
        Ok(Self(pauses))
    }

    /// The pauses, or none when they cannot be read: a list of runs is worth
    /// showing without them, so the failure is logged and not passed on.
    pub async fn load_or_none(pool: &PgPool) -> Self {
        Self::load(pool).await.unwrap_or_else(|e| {
            tracing::warn!(error = %e, "failed to read the provider pauses; runs are listed without them");
            Self::default()
        })
    }

    /// Whether `provider` is held back now.
    #[must_use]
    pub fn is_paused(&self, provider: &str) -> bool {
        self.pause_of(provider).is_some()
    }

    /// Why `provider` is held back now; `None` when it is not.
    #[must_use]
    pub fn pause_of(&self, provider: &str) -> Option<WaitReason> {
        let pause = self.0.iter().find(|pause| pause.provider == provider)?;
        Some(pause.reason())
    }

    /// What a job waits for: `Some` only for a pending enrichment that names
    /// a provider held back now. A job that names no provider runs on the
    /// default of whichever worker claims it, which is not known here.
    #[must_use]
    pub fn wait_of(
        &self,
        job_type: JobType,
        status: JobStatus,
        provider: Option<&str>,
    ) -> Option<RunWait> {
        if job_type != JobType::Enrich || status != JobStatus::Pending {
            return None;
        }
        let pause = self
            .0
            .iter()
            .find(|p| Some(p.provider.as_str()) == provider)?;
        let reason = pause.reason();
        // Without a budget `paused_until` is only the row's expiry.
        let until = (reason == WaitReason::HourlyLimit).then_some(pause.paused_until);
        Some(RunWait {
            reason,
            provider: pause.provider.clone(),
            until,
            alternatives: ENRICH_PROVIDERS
                .iter()
                .filter(|name| !self.is_paused(name))
                .map(|name| (*name).to_string())
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(minute: u32) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000 + i64::from(minute) * 60, 0)
            .expect("a timestamp in range")
    }

    const NO_BUDGET: Pause = Pause::NoBudget {
        expires_in: Duration::from_secs(1800),
    };

    fn reached(until_minute: u32) -> Pause {
        Pause::HourlyCap {
            cap: 3,
            until: at(until_minute),
        }
    }

    #[test]
    fn a_new_recorder_writes_whatever_is_decided() {
        assert!(Recorded::Unknown.needs_write(None, at(0)));
        assert!(Recorded::Unknown.needs_write(Some(NO_BUDGET), at(0)));
    }

    #[test]
    fn the_same_decision_is_not_written_again_within_the_reassert_time() {
        let paused = Recorded::Paused {
            pause: reached(60),
            at: at(0),
        };
        assert!(!paused.needs_write(Some(reached(60)), at(4)));
        let clear = Recorded::Clear { at: at(0) };
        assert!(!clear.needs_write(None, at(4)));
    }

    #[test]
    fn the_same_decision_is_written_again_after_the_reassert_time() {
        let paused = Recorded::Paused {
            pause: reached(60),
            at: at(0),
        };
        assert!(paused.needs_write(Some(reached(60)), at(5)));
        // The delete too: another worker may have written a pause since.
        let clear = Recorded::Clear { at: at(0) };
        assert!(clear.needs_write(None, at(5)));
    }

    #[test]
    fn a_cap_reached_in_a_new_hour_is_written_at_once() {
        let paused = Recorded::Paused {
            pause: reached(60),
            at: at(58),
        };
        assert!(paused.needs_write(Some(reached(120)), at(61)));
    }

    #[test]
    fn a_changed_decision_is_written_at_once() {
        let paused = Recorded::Paused {
            pause: reached(60),
            at: at(0),
        };
        assert!(paused.needs_write(None, at(1)));
        assert!(paused.needs_write(Some(NO_BUDGET), at(1)));
        let other_cap = Pause::HourlyCap {
            cap: 9,
            until: at(60),
        };
        assert!(paused.needs_write(Some(other_cap), at(1)));
        let clear = Recorded::Clear { at: at(0) };
        assert!(clear.needs_write(Some(reached(60)), at(1)));
    }
}

#[cfg(test)]
mod expiry_tests {
    use super::*;

    #[test]
    fn a_pause_without_a_budget_outlasts_a_job_and_the_wait_for_the_next_poll() {
        let job_timeout = Duration::from_secs(20 * 60);
        let max_poll_interval = Duration::from_secs(60);
        let expiry = no_budget_expiry(job_timeout, max_poll_interval);
        assert!(expiry > job_timeout + max_poll_interval);
        assert_eq!(expiry, Duration::from_secs(26 * 60));
    }

    #[test]
    fn an_expiry_beyond_what_a_duration_holds_saturates() {
        assert_eq!(
            no_budget_expiry(Duration::MAX, Duration::from_secs(1)),
            Duration::MAX
        );
    }
}
