-- What the holder of an account has said about payments between it and an
-- account that somebody else shares with them: 1 if they are transfers.
CREATE TABLE crossing (
    account_id INTEGER NOT NULL REFERENCES account ON DELETE CASCADE,
    other_id   INTEGER NOT NULL REFERENCES account ON DELETE CASCADE,
    moves      INTEGER NOT NULL,
    PRIMARY KEY (account_id, other_id)
) STRICT;
CREATE INDEX booking_iban ON booking (iban, account_id) WHERE iban IS NOT NULL;
