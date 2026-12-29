-- Accounts that somebody would like to share with a person who has not agreed so
-- far. They see it only once they are in sees, where everybody stays who was
-- there before.
CREATE TABLE offer (
    person_id  INTEGER NOT NULL REFERENCES person ON DELETE CASCADE,
    account_id INTEGER NOT NULL REFERENCES account ON DELETE CASCADE,
    declined   INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (person_id, account_id)
) STRICT;
