CREATE TABLE new_bank (
    -- Never given twice, since a fetch that is under way knows its bank by it.
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    holder      INTEGER NOT NULL DEFAULT 1 REFERENCES person ON DELETE CASCADE,
    name        TEXT NOT NULL,
    way         TEXT NOT NULL,
    access      BLOB,
    valid_until TEXT,
    synced_at   TEXT,
    trouble     TEXT,
    -- When the app comes back by itself. Null for at once.
    due_at      TEXT,
    -- Older bookings are still on their way.
    loading     INTEGER NOT NULL DEFAULT 0,
    -- How often in a row a bank turned the app down without saying why.
    refusals    INTEGER NOT NULL DEFAULT 0,
    UNIQUE (holder, name)
) STRICT;
INSERT INTO new_bank SELECT id, holder, name, way, access, valid_until, synced_at, trouble, due_at, loading, refusals FROM bank;
DROP TABLE bank;
ALTER TABLE new_bank RENAME TO bank;
