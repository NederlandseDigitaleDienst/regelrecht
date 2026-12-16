-- The regelwerken the members of a traject picked to work on, shared by all of
-- them. The sidebar section "In dit traject" shows these together with the
-- regelwerken changed on the traject's branch, so a pick stays listed when its
-- edits are undone and a regelwerk can be listed before anyone edits it.
--
-- `added_by` is kept when the account goes: a pick belongs to the traject, not
-- to the member who made it.
CREATE TABLE traject_laws (
    traject_id  UUID NOT NULL REFERENCES trajects(id) ON DELETE CASCADE,
    law_id      TEXT NOT NULL,
    added_by    UUID REFERENCES accounts(id) ON DELETE SET NULL,
    added_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (traject_id, law_id)
);
