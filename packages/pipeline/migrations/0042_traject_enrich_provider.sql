-- The language model a traject's enrichments run on when a request names
-- none. NULL follows the deployment default (`TASK_ENRICH_PROVIDER` of the
-- editor-api). The names are the pipeline's `ENRICH_PROVIDERS`; the editor-api
-- checks them when the owner sets one, so the list stays in code and not in a
-- CHECK constraint that a new provider would have to migrate.
ALTER TABLE trajects ADD COLUMN enrich_provider TEXT;
