-- The split of a contract, for the debits from accounts of whoever set it. It
-- goes for those after the day `since` with a number above `seen`, so that one
-- that has had its turn can be changed.
CREATE TABLE standing (
    id          INTEGER PRIMARY KEY,
    contract_id INTEGER NOT NULL REFERENCES contract ON DELETE CASCADE,
    payer_id    INTEGER NOT NULL REFERENCES person ON DELETE CASCADE,
    since       TEXT NOT NULL,
    seen        INTEGER NOT NULL,
    UNIQUE (contract_id, payer_id)
) STRICT;

CREATE TABLE standing_portion (
    standing_id INTEGER NOT NULL REFERENCES standing ON DELETE CASCADE,
    person_id   INTEGER NOT NULL REFERENCES person ON DELETE CASCADE,
    weight      INTEGER NOT NULL CHECK (weight > 0),
    PRIMARY KEY (standing_id, person_id)
) STRICT, WITHOUT ROWID;
