-- Several people can save for one goal. Everybody's part is a goal of its own
-- with the same name, picture and target.
CREATE TABLE new_goal (
    -- Never given twice, since a restored backup tells by it who still has part.
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    -- Null for a part that lies on no account its person sees.
    account_id INTEGER REFERENCES account ON DELETE CASCADE,
    name       TEXT NOT NULL,
    art        TEXT NOT NULL,
    target     INTEGER NOT NULL CONSTRAINT amount_too_large CHECK (target BETWEEN -10000000000000 AND 10000000000000),
    saved      INTEGER NOT NULL DEFAULT 0 CONSTRAINT amount_too_large CHECK (saved BETWEEN -10000000000000 AND 10000000000000),
    monthly    INTEGER NOT NULL DEFAULT 0 CONSTRAINT amount_too_large CHECK (monthly BETWEEN -10000000000000 AND 10000000000000),
    -- Whose it is. Null for one that belongs to everybody who sees its account.
    person_id  INTEGER REFERENCES person ON DELETE CASCADE,
    -- The part of whoever shares the goal, for that one its own number.
    joint_id   INTEGER REFERENCES goal,
    -- The day something was last put in.
    paid       TEXT,
    UNIQUE (joint_id, person_id),
    CHECK (person_id IS NOT NULL OR account_id IS NOT NULL AND joint_id IS NULL)
) STRICT;
INSERT INTO new_goal (id, account_id, name, art, target, saved, monthly) SELECT id, account_id, name, art, target, saved, monthly FROM goal;
DROP TABLE goal;
ALTER TABLE new_goal RENAME TO goal;
