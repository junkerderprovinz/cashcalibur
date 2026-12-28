-- What the holder of an account has said about payments between it and an
-- account that somebody else shares with them: 1 if they are transfers.
CREATE TABLE crossing (
    account_id INTEGER NOT NULL REFERENCES account ON DELETE CASCADE,
    other_id   INTEGER NOT NULL REFERENCES account ON DELETE CASCADE,
    moves      INTEGER NOT NULL,
    PRIMARY KEY (account_id, other_id)
) STRICT;
CREATE INDEX booking_iban ON booking (iban, account_id) WHERE iban IS NOT NULL;

-- A bank sends the browser back with a code, which waits here until whoever
-- started confirms it in the app. For that they need the secret that only the
-- browser got which came back.
ALTER TABLE consent ADD COLUMN bank TEXT NOT NULL DEFAULT '';
ALTER TABLE consent ADD COLUMN code BLOB;
ALTER TABLE consent ADD COLUMN secret_hash BLOB;
ALTER TABLE consent ADD COLUMN tries INTEGER NOT NULL DEFAULT 0;
