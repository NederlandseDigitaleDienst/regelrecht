-- Models an enrichment wrote for entries outside its scope.
--
-- The run's scope guard puts such an entry back, so the model is never
-- delivered. It is kept here, one per entry of a regelwerk in a traject, and
-- handed as a draft to the run that is later asked for that entry
-- (pipeline::enrich_v2::kept). A newer proposal for the same entry replaces
-- the older one; a run that delivers the entry removes it.
CREATE TABLE enrich_kept_proposals (
    -- By id, not by ref: a ref changes when the traject is renamed.
    traject_id UUID NOT NULL REFERENCES trajects (id) ON DELETE CASCADE,
    law_id TEXT NOT NULL,
    article TEXT NOT NULL,
    -- The machine_readable the run wrote, as YAML.
    proposed TEXT NOT NULL,
    -- sha256 of the entry's text when the proposal was written. A proposal
    -- for another text than the entry has now is not handed out.
    text_digest TEXT NOT NULL,
    -- The entries the run that wrote it was asked for; empty for a walk over
    -- the whole regelwerk.
    requested JSONB NOT NULL DEFAULT '[]'::jsonb,
    job_id UUID REFERENCES jobs (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (traject_id, law_id, article)
);
