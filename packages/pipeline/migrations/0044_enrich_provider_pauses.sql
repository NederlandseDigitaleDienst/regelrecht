-- Two tables behind the hourly cap on an enrichment provider
-- (ENRICH_HOURLY_LIMIT, ENRICH_NIGHT_MULTIPLIER in the enrich worker).

-- Every start of an enrichment, with the provider that attempt ran on. The cap
-- counts from here: a job's payload names the provider of its next attempt,
-- which a member can change while the job waits for a retry, and
-- `jobs.started_at` only keeps the last start. A run that happened stays
-- counted whatever becomes of its job afterwards, so there is no foreign key
-- to `jobs`: deleting a job must not give its run back to the hour.
--
-- No backfill. The count also still reads `jobs` (see
-- count_enrich_runs_in_hour), for the claims of workers from before this
-- table, so the runs of the hour in which this lands are counted as they
-- were. For the same reason the index of 0022 stays; it can go, with that
-- half of the count, once every worker writes its starts here.
--
-- The worker prunes rows older than two days.
CREATE TABLE enrich_run_starts (
    job_id UUID NOT NULL,
    -- The provider the attempt ran on: the one in the payload at that moment,
    -- or the claiming worker's default when the payload named none.
    provider TEXT NOT NULL,
    started_at TIMESTAMPTZ NOT NULL
);
-- The count asks for the distinct jobs of one provider in one hour.
CREATE INDEX idx_enrich_run_starts_count
    ON enrich_run_starts (provider, started_at, job_id);

-- The providers the enrich worker holds back, one row per provider, so the
-- editor can tell a member why a pending enrichment does not start. The cap
-- lives in the worker's environment, which the editor-api cannot read.
--
-- The worker writes the row while it skips the provider's jobs and deletes it
-- when it claims them again. Every row expires: a reader ignores it once
-- `paused_until` has passed, so a worker that is gone, or one that runs with
-- other settings, leaves no lasting pause. For a cap that was reached that is
-- the end of the clock hour, when the count starts over. A cap of 0 (the
-- provider does not run at all) has no such end, and gets an expiry that the
-- worker sets from how long it can go without a poll, and keeps extending.
CREATE TABLE enrich_provider_pauses (
    provider TEXT PRIMARY KEY,
    -- The cap that was reached; 0 when the provider has no budget at all.
    hourly_cap INTEGER NOT NULL,
    paused_until TIMESTAMPTZ NOT NULL,
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
