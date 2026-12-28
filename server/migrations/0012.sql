-- Sorting goes through the bookings by name, up to a thousand names at once.
CREATE INDEX booking_name ON booking (name);

-- Whoever typed a booking or read it in. Null for older ones, which count as
-- those of whoever holds the account.
ALTER TABLE booking ADD COLUMN named_by INTEGER REFERENCES person ON DELETE SET NULL;
ALTER TABLE category ADD COLUMN made_by INTEGER REFERENCES person ON DELETE SET NULL;

-- The numbers of these three are never given twice, since an undone change could
-- otherwise tie a booking to something new of somebody else. newest is the last
-- booking there was when its maker chose what belongs to it. One that others
-- enter later does not open it to them.
CREATE TABLE new_contract (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT NOT NULL,
    alias       TEXT,
    payee_key   TEXT NOT NULL,
    amount      INTEGER NOT NULL CONSTRAINT amount_too_large CHECK (amount BETWEEN -10000000000000 AND 10000000000000),
    typed       INTEGER,
    typed_after INTEGER,
    day         INTEGER NOT NULL CHECK (day BETWEEN 1 AND 31),
    every       INTEGER NOT NULL DEFAULT 1 CHECK (every BETWEEN 1 AND 60),
    since       TEXT NOT NULL,
    until       TEXT,
    category_id INTEGER REFERENCES category ON DELETE SET NULL,
    saving_from TEXT,
    notice      TEXT NOT NULL DEFAULT '',
    remind      INTEGER NOT NULL DEFAULT 0,
    remind_in   TEXT,
    remind_from TEXT,
    papers      TEXT,
    start       TEXT,
    term        INTEGER CHECK (term > 0),
    made_by     INTEGER REFERENCES person ON DELETE SET NULL,
    newest      INTEGER NOT NULL DEFAULT 0
) STRICT;
INSERT INTO new_contract
SELECT id, name, alias, payee_key, amount, typed, typed_after, day, every, since, until, category_id, saving_from, notice, remind, remind_in, remind_from,
       papers, start, term, made_by, (SELECT coalesce(max(id), 0) FROM booking) FROM contract;
DROP TABLE contract;
ALTER TABLE new_contract RENAME TO contract;
CREATE INDEX contract_payee ON contract (payee_key);
CREATE TRIGGER contract_renamed AFTER UPDATE OF name, alias ON contract WHEN new.name <> old.name OR new.alias IS NOT old.alias BEGIN
    UPDATE booking SET rev = (SELECT rev FROM clock) WHERE contract_id = new.id;
END;

CREATE TABLE new_project (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    name    TEXT NOT NULL,
    art     TEXT NOT NULL,
    first   TEXT NOT NULL,
    last    TEXT NOT NULL,
    budget  INTEGER,
    words   TEXT NOT NULL DEFAULT '[]',
    early   INTEGER NOT NULL DEFAULT 0,
    made_by INTEGER REFERENCES person ON DELETE SET NULL,
    newest  INTEGER NOT NULL DEFAULT 0
) STRICT;
INSERT INTO new_project SELECT id, name, art, first, last, budget, words, early, made_by, (SELECT coalesce(max(id), 0) FROM booking) FROM project;
DROP TABLE project;
ALTER TABLE new_project RENAME TO project;

CREATE TABLE new_rule (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    category_id INTEGER NOT NULL REFERENCES category ON DELETE CASCADE,
    by          TEXT NOT NULL CHECK (by IN ('ki', 'du')),
    made_by     INTEGER REFERENCES person ON DELETE SET NULL,
    newest      INTEGER NOT NULL DEFAULT 0
) STRICT;
INSERT INTO new_rule SELECT id, category_id, by, made_by, (SELECT coalesce(max(id), 0) FROM booking) FROM rule;
DROP TABLE rule;
ALTER TABLE new_rule RENAME TO rule;

-- Bookings repeat the names of what they belong to, so one without an end would
-- make every look at them too large. The number keeps two of them apart.
UPDATE category SET name = substr(name, 1, 500) || ' ' || id WHERE length(name) > 1000;
UPDATE category SET words = substr(words, 1, 20000) WHERE length(words) > 20000;
UPDATE contract SET name = substr(name, 1, 500) || ' ' || id WHERE length(name) > 1000;
UPDATE contract SET alias = substr(alias, 1, 500) || ' ' || id WHERE length(alias) > 1000;
UPDATE account SET name = substr(name, 1, 500) || ' ' || id WHERE length(name) > 1000;
UPDATE project SET name = substr(name, 1, 500) || ' ' || id WHERE length(name) > 1000;
UPDATE person SET name = substr(name, 1, 500) || ' ' || id WHERE length(name) > 1000;
