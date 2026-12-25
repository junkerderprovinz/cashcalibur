-- Whoever holds an account decides who else sees it. sees has only the others.
ALTER TABLE account ADD COLUMN holder INTEGER NOT NULL DEFAULT 1 REFERENCES person ON DELETE CASCADE;

-- Whether the assistant gets the bookings of the accounts they hold.
ALTER TABLE person ADD COLUMN assisted INTEGER NOT NULL DEFAULT 0;
UPDATE person SET assisted = owner, fresh_from = (SELECT rev FROM clock);

-- Two people can have the same bank.
CREATE TABLE bank_held (
    id          INTEGER PRIMARY KEY,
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
INSERT INTO bank_held SELECT id, 1, name, way, access, valid_until, synced_at, trouble, due_at, loading, refusals FROM bank;
DROP TABLE bank;
ALTER TABLE bank_held RENAME TO bank;

CREATE TABLE monthly_limit (
    person_id   INTEGER NOT NULL REFERENCES person ON DELETE CASCADE,
    category_id INTEGER NOT NULL REFERENCES category ON DELETE CASCADE,
    amount      INTEGER NOT NULL,
    PRIMARY KEY (person_id, category_id)
) STRICT;
INSERT INTO monthly_limit SELECT p.id, c.id, c.monthly_limit FROM category c, person p WHERE c.monthly_limit IS NOT NULL;
ALTER TABLE category DROP COLUMN monthly_limit;

ALTER TABLE no_contract RENAME TO old;
CREATE TABLE no_contract (
    person_id INTEGER NOT NULL REFERENCES person ON DELETE CASCADE,
    payee_key TEXT NOT NULL,
    PRIMARY KEY (person_id, payee_key)
) STRICT;
INSERT INTO no_contract SELECT p.id, o.payee_key FROM old o, person p;
DROP TABLE old;

ALTER TABLE moved_in RENAME TO old;
-- Where the accounts of another app went, so that a second file finds them.
CREATE TABLE moved_in (
    person_id  INTEGER NOT NULL REFERENCES person ON DELETE CASCADE,
    source     TEXT NOT NULL,
    name       TEXT NOT NULL,
    account_id INTEGER NOT NULL REFERENCES account ON DELETE CASCADE,
    PRIMARY KEY (person_id, source, name)
) STRICT;
INSERT INTO moved_in SELECT p.id, o.source, o.name, o.account_id FROM old o, person p
WHERE p.owner OR EXISTS (SELECT 1 FROM sees WHERE person_id = p.id AND account_id = o.account_id);
DROP TABLE old;

ALTER TABLE share RENAME TO old;
-- Every ISIN somebody ever held. The money of a sale arrives when the share has
-- already left the depot.
CREATE TABLE share (
    person_id INTEGER NOT NULL REFERENCES person ON DELETE CASCADE,
    isin      TEXT NOT NULL,
    PRIMARY KEY (person_id, isin)
) STRICT;
INSERT INTO share SELECT 1, isin FROM old;
DROP TABLE old;

ALTER TABLE rule_word RENAME TO old;
-- For everybody who sees a rule, its words lead to one place only. key is the
-- word in lower case.
CREATE TABLE rule_word (
    rule_id  INTEGER NOT NULL REFERENCES rule ON DELETE CASCADE,
    key      TEXT NOT NULL,
    word     TEXT NOT NULL,
    position INTEGER NOT NULL,
    PRIMARY KEY (rule_id, key)
) STRICT;
INSERT INTO rule_word SELECT rule_id, key, word, position FROM old;
DROP TABLE old;
CREATE INDEX rule_word_key ON rule_word (key);

UPDATE contract SET made_by = 1 WHERE made_by IS NULL;
UPDATE loan SET made_by = 1 WHERE made_by IS NULL;
UPDATE project SET made_by = 1 WHERE made_by IS NULL;
UPDATE rule SET made_by = 1 WHERE made_by IS NULL;

-- Whoever does not see the account is not told that a booking has left it.
ALTER TABLE gone ADD COLUMN account_id INTEGER;
DROP TRIGGER booking_gone;
CREATE TRIGGER booking_gone AFTER DELETE ON booking BEGIN
    INSERT OR REPLACE INTO gone (booking_id, rev, account_id) VALUES (old.id, (SELECT rev FROM clock), old.account_id);
END;
