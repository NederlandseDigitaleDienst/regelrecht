-- The notes employees keep beside a record of their own cell
-- (`ChronicleStore::add_note`). A note is no record of the chronicle: no law
-- made it happen, no cell reads it and no decision rests on it, so it lives
-- here, beside the chronicles, not in them. Like the chronicles it only
-- grows: a note is kept with who wrote it and when, and corrected by a later
-- one. A reset of test mode empties it with the chronicles, under the same
-- setting and the same guard of stable mode (0007, 0008).
CREATE TABLE wetsproces.notes (
    seq BIGSERIAL PRIMARY KEY,
    cell TEXT NOT NULL,
    note JSONB NOT NULL,
    stored_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX notes_by_cell ON wetsproces.notes (cell, seq);

CREATE FUNCTION wetsproces.refuse_changing_notes() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'TRUNCATE'
        AND current_setting('wetsproces.leegmaken', true) = 'testomgeving'
        AND NOT EXISTS (SELECT 1 FROM wetsproces.stable) THEN
        RETURN NULL;
    END IF;
    RAISE EXCEPTION 'wetsproces.notes is append-only: % is not allowed', TG_OP
        USING ERRCODE = 'restrict_violation';
END;
$$;

CREATE TRIGGER notes_append_only
    BEFORE UPDATE OR DELETE ON wetsproces.notes
    FOR EACH ROW EXECUTE FUNCTION wetsproces.refuse_changing_notes();

CREATE TRIGGER notes_no_truncate
    BEFORE TRUNCATE ON wetsproces.notes
    FOR EACH STATEMENT EXECUTE FUNCTION wetsproces.refuse_changing_notes();
