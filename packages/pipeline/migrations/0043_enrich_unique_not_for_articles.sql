-- An enrichment of named articles falls outside the active-enrich uniqueness.
-- Requests for different articles of one law in one traject may run side by
-- side, also on the same provider; whether they touch each other is decided by
-- the editor-api with traject_enrich_overlap, which looks at the articles. For
-- the whole law a second active job stays a duplicate: the corpus-wide lane
-- and the continuation jobs rely on that, and a request for articles gets no
-- continuation job.
DROP INDEX idx_unique_active_enrich_job;
CREATE UNIQUE INDEX idx_unique_active_enrich_job
    ON jobs (law_id, job_type, (payload->>'provider'), COALESCE(traject_ref, ''))
    WHERE job_type = 'enrich' AND status IN ('pending', 'processing')
      AND (payload->'request'->'scope'->>'kind') IS DISTINCT FROM 'articles';
