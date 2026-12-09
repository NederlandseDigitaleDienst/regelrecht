-- What a test setup keeps beside the chronicles.

-- The test clock (src/clock.rs): the day an admin set the clock to, so every
-- instance on this database runs its steps on the same day. An instance for
-- citizens and one for the back office tell the same date. One row at most;
-- no row means the clock was never set, and an instance starts on the case's
-- `speeldatum`.
CREATE TABLE regelhet.test_clock (
    singleton BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (singleton),
    day DATE NOT NULL,
    set_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- The generation: how often the store was reset. A step reads it with its
-- chronicles and its commit names it, so a step read before a reset is
-- refused even when the heads stand where they stood before it. A reset
-- raises it in the transaction that empties the chronicles; nothing else
-- writes it.
CREATE TABLE regelhet.generation (
    singleton BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (singleton),
    generation BIGINT NOT NULL CHECK (generation >= 0)
);
INSERT INTO regelhet.generation (generation) VALUES (0);
