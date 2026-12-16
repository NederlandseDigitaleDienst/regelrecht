-- One row per start of an enrichment, which the hourly cap on a provider
-- counts. No foreign key to `jobs`: deleting a job must not give its run back
-- to the hour. No backfill: the count also reads `jobs` until every worker
-- writes its starts here, and until then the index of 0022 stays.
CREATE TABLE enrich_run_starts (
    job_id UUID NOT NULL,
    -- The payload's provider at the claim, or the claiming worker's default.
    provider TEXT NOT NULL,
    started_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX idx_enrich_run_starts_count
    ON enrich_run_starts (provider, started_at, job_id);

-- The providers the enrich worker holds back, for the editor-api, which
-- cannot read the worker's cap settings. A reader ignores a row once
-- `paused_until` has passed, so a worker that is gone leaves no lasting pause.
CREATE TABLE enrich_provider_pauses (
    provider TEXT PRIMARY KEY,
    -- 0 when the provider has no budget at all.
    hourly_cap INTEGER NOT NULL,
    paused_until TIMESTAMPTZ NOT NULL,
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
