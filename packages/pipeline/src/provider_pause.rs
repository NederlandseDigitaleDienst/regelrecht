//! The provider an enrich worker holds back on its hourly cap, recorded in
//! `enrich_provider_pauses` for the editor-api, which cannot read the worker's
//! settings. [`PauseRecorder`] is the worker's half, [`CurrentPauses`] the
//! reader's.
//!
//! Workers that share a database write the same row, so they must share the
//! cap settings (`ENRICH_HOURLY_LIMIT`, `ENRICH_NIGHT_MULTIPLIER`). Only a
//! worker on its way out may differ: every worker rewrites its decision every
//! five minutes and every row expires.

use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use serde::Serialize;
use sqlx::PgPool;

use crate::enrich::ENRICH_PROVIDERS;
use crate::error::Result;
use crate::models::{JobStatus, JobType};

/// Workers share the row and can overwrite each other; writing again bounds
/// how long the row disagrees with this worker.
const REASSERT_AFTER: TimeDelta = TimeDelta::minutes(5);

const NO_BUDGET_MARGIN: Duration = Duration::from_secs(5 * 60);

/// How long a pause without a budget stays valid after its last write. The
/// worker runs its jobs inline and only writes at a poll, so a shorter expiry
/// would let the pause lapse in the middle of a job.
#[must_use]
pub fn no_budget_expiry(job_timeout: Duration, max_poll_interval: Duration) -> Duration {
    job_timeout
        .saturating_add(max_poll_interval)
        .saturating_add(NO_BUDGET_MARGIN)
}

/// Why a worker holds a provider back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pause {
    /// `cap` runs were reached in the clock hour that ends at `until`.
    HourlyCap { cap: u32, until: DateTime<Utc> },
    /// The provider has no hourly budget. The record lapses `expires_in`
    /// after its last write (see [`no_budget_expiry`]).
    NoBudget { expires_in: Duration },
}

/// Record that `provider` is held back.
///
/// # Errors
///
/// Returns an error when the statement fails.
pub async fn record_pause(pool: &PgPool, provider: &str, pause: Pause) -> Result<()> {
    let (cap, until) = match pause {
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

/// Remove the pause of `provider`.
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Recorded {
    /// Nothing written since this worker started.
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
    fn needs_write(self, decision: Option<Pause>, now: DateTime<Utc>) -> bool {
        let (same, at) = match (self, decision) {
            (Recorded::Clear { at }, None) => (true, at),
            (Recorded::Paused { pause, at }, Some(decided)) => (pause == decided, at),
            _ => return true,
        };
        !same || now - at >= REASSERT_AFTER
    }
}

/// Records the worker's pause decision for one provider, without a write per
/// poll.
#[derive(Debug)]
pub struct PauseRecorder {
    provider: &'static str,
    recorded: Recorded,
}

impl PauseRecorder {
    /// The first [`sync`](Self::sync) always writes, so a pause left by an
    /// earlier worker with other settings does not outlive the restart.
    #[must_use]
    pub fn new(provider: &'static str) -> Self {
        Self {
            provider,
            recorded: Recorded::Unknown,
        }
    }

    #[must_use]
    pub fn provider(&self) -> &'static str {
        self.provider
    }

    /// Write this poll's decision: `Some` when the provider is held back,
    /// `None` when its jobs are claimed. A failure is only logged: the record
    /// is for display and must not stop the worker.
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
    HourlyLimit,
    /// The provider does not run in this deployment.
    NoBudget,
}

/// What a pending enrichment waits for, as the editor shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunWait {
    pub reason: WaitReason,
    pub provider: String,
    /// The end of the clock hour; `None` for [`WaitReason::NoBudget`].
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

/// The pauses that have not expired.
#[derive(Debug, Clone, Default)]
pub struct CurrentPauses(Vec<ProviderPause>);

impl CurrentPauses {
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
    /// showing without them.
    pub async fn load_or_none(pool: &PgPool) -> Self {
        Self::load(pool).await.unwrap_or_else(|e| {
            tracing::warn!(error = %e, "failed to read the provider pauses; runs are listed without them");
            Self::default()
        })
    }

    #[must_use]
    pub fn is_paused(&self, provider: &str) -> bool {
        self.pause_of(provider).is_some()
    }

    #[must_use]
    pub fn pause_of(&self, provider: &str) -> Option<WaitReason> {
        let pause = self.0.iter().find(|pause| pause.provider == provider)?;
        Some(pause.reason())
    }

    /// `Some` only for a pending enrichment that names a provider held back
    /// now. A job that names none runs on the default of whichever worker
    /// claims it, which is not known here.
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
