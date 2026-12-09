-- The chronicles of the cells, in the schema `regelhet`. The store creates
-- the schema before it migrates and connects with it first in its
-- search_path, so sqlx's migration table lives here as well. Nothing in this
-- schema refers to another one.

-- Per cell its head: the number of records in its chronicle. A commit locks
-- the head of the cell it appends to, and holds a shared lock on the heads
-- of the cells it only read, so commits on one cell take turns and a commit
-- that read a cell waits for one that appends to it.
CREATE TABLE regelhet.heads (
    cell TEXT PRIMARY KEY,
    head BIGINT NOT NULL CHECK (head >= 0)
);

-- One row per record, append-only. `seq` counts from 1 per cell and orders
-- the records of one chronicle; nothing orders records of different
-- chronicles. `format_version` says how `gram` is to be read.
--
-- Beside the record, never in it: who asked for the step that recorded it
-- (`recorded_by`, the account's `sub`, or the article for what a cell's
-- system recorded) and the channel that account came in by
-- (`recorded_via`). Both NULL for what the server recorded itself, such as
-- the case's beginning. The check admits every channel the server knows
-- (`Channel` in src/store.rs), also those this build does not write.
CREATE TABLE regelhet.grams (
    cell TEXT NOT NULL REFERENCES regelhet.heads (cell),
    seq BIGINT NOT NULL CHECK (seq >= 1),
    gram_id TEXT NOT NULL UNIQUE,
    format_version INTEGER NOT NULL,
    gram JSONB NOT NULL,
    recorded_by TEXT,
    recorded_via TEXT CHECK (recorded_via IN (
        'keycloak', 'testlogin', 'fsc4b', 'beheerpaneel', 'beleid', 'koppeling', 'organisatie'
    )),
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (cell, seq)
);

-- What a request under an idempotency key answered.
CREATE TABLE regelhet.receipts (
    key TEXT PRIMARY KEY,
    request JSONB NOT NULL,
    response JSONB NOT NULL,
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- A chronicle only grows: a stored record is never changed or removed. The
-- one exception is emptying a test setup (`ChronicleStore::reset`): a
-- TRUNCATE in a transaction that set `regelhet.reset` to `test` itself
-- (`set_config(..., true)`, which lasts until the transaction ends). Only
-- the reset of the server sets it. This guards against a mistake in the
-- server, not against someone who can run SQL on this database: such a user
-- can set the setting too.
CREATE FUNCTION regelhet.refuse_changing_grams() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'TRUNCATE'
        AND current_setting('regelhet.reset', true) = 'test' THEN
        RETURN NULL;
    END IF;
    RAISE EXCEPTION 'regelhet.grams is append-only: % is not allowed', TG_OP
        USING ERRCODE = 'restrict_violation';
END;
$$;

CREATE TRIGGER grams_append_only
    BEFORE UPDATE OR DELETE ON regelhet.grams
    FOR EACH ROW EXECUTE FUNCTION regelhet.refuse_changing_grams();

CREATE TRIGGER grams_no_truncate
    BEFORE TRUNCATE ON regelhet.grams
    FOR EACH STATEMENT EXECUTE FUNCTION regelhet.refuse_changing_grams();
