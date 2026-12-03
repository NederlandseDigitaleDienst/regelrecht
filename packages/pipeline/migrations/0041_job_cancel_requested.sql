-- When a member asked to stop a job. A pending job is cancelled at once; a
-- processing one is held by a worker, so the request is recorded here and the
-- worker's heartbeat picks it up, kills the agent and marks the job
-- `cancelled`. `fail_job`, `fail_job_terminal` and the orphan reaper read it
-- too, so a job that fails or loses its worker after the request ends as
-- cancelled instead of being retried.
ALTER TABLE jobs ADD COLUMN cancel_requested_at TIMESTAMPTZ;
