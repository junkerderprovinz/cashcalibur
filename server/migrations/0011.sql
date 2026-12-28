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

-- The same for what undo puts back. A word or a booking would otherwise come
-- back to whatever has got the number since.
CREATE TABLE new_rule (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    category_id INTEGER NOT NULL REFERENCES category ON DELETE CASCADE,
    by          TEXT NOT NULL CHECK (by IN ('ki', 'du')),
    made_by     INTEGER REFERENCES person ON DELETE SET NULL
) STRICT;
INSERT INTO new_rule SELECT id, category_id, by, made_by FROM rule;
DROP TABLE rule;
ALTER TABLE new_rule RENAME TO rule;

CREATE TABLE new_project (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    name    TEXT NOT NULL,
    art     TEXT NOT NULL,
    first   TEXT NOT NULL,
    last    TEXT NOT NULL,
    budget  INTEGER,
    words   TEXT NOT NULL DEFAULT '[]',
    early   INTEGER NOT NULL DEFAULT 0,
    made_by INTEGER REFERENCES person ON DELETE SET NULL
) STRICT;
INSERT INTO new_project SELECT id, name, art, first, last, budget, words, early, made_by FROM project;
DROP TABLE project;
ALTER TABLE new_project RENAME TO project;

-- day is the day of the debit, every the months between two of them, and
-- saving_from the day since which money is put aside for it. alias is what the
-- one who made it calls it, where a contract they do not see has the name.
CREATE TABLE new_contract (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT NOT NULL,
    alias       TEXT,
    payee_key   TEXT NOT NULL,
    amount      INTEGER NOT NULL CONSTRAINT amount_too_large CHECK (amount BETWEEN -10000000000000 AND 10000000000000),
    -- The last price that somebody typed, and the newest booking there was then.
    typed       INTEGER,
    typed_after INTEGER,
    day         INTEGER NOT NULL CHECK (day BETWEEN 1 AND 31),
    since       TEXT NOT NULL,
    until       TEXT,
    category_id INTEGER REFERENCES category ON DELETE SET NULL,
    saving_from TEXT,
    notice      TEXT NOT NULL DEFAULT '',
    remind      INTEGER NOT NULL DEFAULT 0,
    remind_in   TEXT,
    remind_from TEXT,
    papers      TEXT,
    made_by     INTEGER REFERENCES person ON DELETE SET NULL,
    -- The day it began and how many months it runs at least.
    start       TEXT,
    term        INTEGER CHECK (term > 0),
    every       INTEGER NOT NULL DEFAULT 1 CHECK (every BETWEEN 1 AND 60)
) STRICT;
INSERT INTO new_contract SELECT id, name, alias, payee_key, amount, typed, typed_after, day, since, until, category_id, saving_from,
    notice, remind, remind_in, remind_from, papers, made_by, start, term, every FROM contract;
DROP TABLE contract;
ALTER TABLE new_contract RENAME TO contract;
CREATE TRIGGER contract_renamed AFTER UPDATE OF name, alias ON contract WHEN new.name <> old.name OR new.alias IS NOT old.alias BEGIN
    UPDATE booking SET rev = (SELECT rev FROM clock) WHERE contract_id = new.id;
END;

CREATE TABLE new_standing (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    contract_id INTEGER NOT NULL REFERENCES contract ON DELETE CASCADE,
    payer_id    INTEGER NOT NULL REFERENCES person ON DELETE CASCADE,
    since       TEXT NOT NULL,
    seen        INTEGER NOT NULL,
    UNIQUE (contract_id, payer_id)
) STRICT;
INSERT INTO new_standing SELECT id, contract_id, payer_id, since, seen FROM standing;
DROP TABLE standing;
ALTER TABLE new_standing RENAME TO standing;
