-- Counts every write. A client asks for what changed since the number it knows.
CREATE TABLE clock (
    rev INTEGER NOT NULL
) STRICT;
INSERT INTO clock VALUES (1);

CREATE TABLE setting (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT;

-- Keys and tokens of outside services, sealed with a key of their own.
CREATE TABLE secret (
    key   TEXT PRIMARY KEY,
    value BLOB NOT NULL
) STRICT;

CREATE TABLE person (
    -- Never given twice, since a browser tells people apart by it.
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    name       TEXT NOT NULL,
    owner      INTEGER NOT NULL DEFAULT 0,
    password   TEXT,
    -- What passkeys know the person by.
    handle     BLOB NOT NULL DEFAULT (randomblob(16)),
    -- Clients that know an older revision start over.
    fresh_from INTEGER NOT NULL DEFAULT 0
) STRICT;
INSERT INTO person (id, name, owner) VALUES (1, '', 1);

CREATE TABLE pref (
    person_id INTEGER NOT NULL REFERENCES person ON DELETE CASCADE,
    key       TEXT NOT NULL,
    value     TEXT NOT NULL,
    PRIMARY KEY (person_id, key)
) STRICT;

CREATE TABLE session (
    token_hash BLOB PRIMARY KEY,
    person_id  INTEGER NOT NULL REFERENCES person ON DELETE CASCADE,
    via        TEXT NOT NULL,
    created    TEXT NOT NULL,
    seen       TEXT NOT NULL,
    -- When the person last proved who they are.
    signed_at  TEXT NOT NULL,
    address    TEXT,
    agent      TEXT NOT NULL
) STRICT;

-- The secret of an authenticator app, sealed, and the latest step of time that
-- one of its codes was taken for.
CREATE TABLE second_factor (
    person_id INTEGER PRIMARY KEY REFERENCES person ON DELETE CASCADE,
    secret    BLOB NOT NULL,
    step      INTEGER NOT NULL
) STRICT;

CREATE TABLE recovery_code (
    person_id INTEGER NOT NULL REFERENCES person ON DELETE CASCADE,
    mac       BLOB NOT NULL,
    PRIMARY KEY (person_id, mac)
) STRICT;

CREATE TABLE passkey (
    id         INTEGER PRIMARY KEY,
    person_id  INTEGER NOT NULL REFERENCES person ON DELETE CASCADE,
    name       TEXT NOT NULL,
    host       TEXT NOT NULL,
    credential BLOB NOT NULL UNIQUE,
    public_key TEXT NOT NULL,
    created    TEXT NOT NULL,
    used       TEXT
) STRICT;

CREATE TABLE invitation (
    code_hash BLOB PRIMARY KEY,
    person_id INTEGER NOT NULL REFERENCES person ON DELETE CASCADE,
    until     TEXT NOT NULL
) STRICT;

-- What came of the presses of the last day, sealed because it can hold the code
-- of an invitation. A press whose answer was lost comes again with the same id.
CREATE TABLE press (
    person_id INTEGER NOT NULL REFERENCES person ON DELETE CASCADE,
    id        TEXT NOT NULL,
    at        INTEGER NOT NULL DEFAULT (unixepoch()),
    outcome   BLOB NOT NULL,
    PRIMARY KEY (person_id, id)
) STRICT;

-- Devices that get messages. The browser's public key and its secret encrypt
-- what is sent there, and a session takes its device with it.
CREATE TABLE push (
    endpoint  TEXT PRIMARY KEY,
    person_id INTEGER NOT NULL REFERENCES person ON DELETE CASCADE,
    session   BLOB REFERENCES session ON UPDATE CASCADE ON DELETE CASCADE,
    browser   BLOB NOT NULL,
    secret    BLOB NOT NULL
) STRICT;

-- Every event is told once.
CREATE TABLE told (
    person_id INTEGER NOT NULL REFERENCES person ON DELETE CASCADE,
    event     TEXT NOT NULL,
    day       TEXT NOT NULL,
    PRIMARY KEY (person_id, event)
) STRICT;

CREATE TABLE bank (
    id          INTEGER PRIMARY KEY,
    name        TEXT NOT NULL UNIQUE,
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
    refusals    INTEGER NOT NULL DEFAULT 0
) STRICT;

-- Sent to a bank to allow access and not back yet.
CREATE TABLE consent (
    state_hash BLOB PRIMARY KEY,
    person_id  INTEGER NOT NULL REFERENCES person ON DELETE CASCADE,
    -- The bank whose access is renewed, null for a new one.
    bank_id    INTEGER REFERENCES bank ON DELETE CASCADE,
    until      TEXT NOT NULL
) STRICT;

-- Amounts end at a hundred billion, so that no sum of them can run over.

-- The balance is always opening plus the sum of the bookings, so every past
-- balance follows from the same two numbers.
CREATE TABLE account (
    -- Never given twice, since old transfers and feeds of goals keep the number.
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    bank_id   INTEGER REFERENCES bank ON DELETE SET NULL,
    -- Kept when the connection goes, null for an account kept by hand.
    bank_name TEXT,
    bank_ref  TEXT,
    name      TEXT NOT NULL,
    iban      TEXT,
    kind      TEXT CHECK (kind IN ('giro', 'sparen', 'depot', 'krypto', 'bar')),
    art       TEXT,
    address   TEXT,
    currency  TEXT NOT NULL DEFAULT 'EUR',
    -- What one unit of every other currency in it was worth at the last fetch.
    rates     TEXT,
    -- Up to when every booking has come. Null asks for all of them.
    synced_at TEXT,
    opening   INTEGER NOT NULL DEFAULT 0 CONSTRAINT amount_too_large CHECK (opening BETWEEN -10000000000000 AND 10000000000000),
    -- The day somebody typed what was on it when the account was made.
    typed_day TEXT,
    -- The day of the last balance that a statement or a correction gave.
    stated_day TEXT,
    -- The newest booking there was then.
    stated_after INTEGER,
    -- What its coins and shares were worth when they first came, and the day.
    first_worth INTEGER,
    first_day TEXT,
    archived  INTEGER NOT NULL DEFAULT 0
) STRICT;

-- Where the accounts of another app went, so that a second file finds them.
CREATE TABLE moved_in (
    source     TEXT NOT NULL,
    name       TEXT NOT NULL,
    account_id INTEGER NOT NULL REFERENCES account ON DELETE CASCADE,
    PRIMARY KEY (source, name)
) STRICT;

-- Accounts of a bank the user has deleted, which the next fetch leaves out.
CREATE TABLE no_account (
    bank_id  INTEGER NOT NULL REFERENCES bank ON DELETE CASCADE,
    bank_ref TEXT NOT NULL,
    PRIMARY KEY (bank_id, bank_ref)
) STRICT;

CREATE TABLE sees (
    person_id  INTEGER NOT NULL REFERENCES person ON DELETE CASCADE,
    account_id INTEGER NOT NULL REFERENCES account ON DELETE CASCADE,
    PRIMARY KEY (person_id, account_id)
) STRICT;

CREATE TABLE coin (
    account_id INTEGER NOT NULL REFERENCES account ON DELETE CASCADE,
    sign       TEXT NOT NULL,
    amount     REAL NOT NULL,
    PRIMARY KEY (account_id, sign)
) STRICT;

CREATE TABLE coin_price (
    sign  TEXT PRIMARY KEY,
    name  TEXT NOT NULL,
    price REAL NOT NULL,
    at    TEXT NOT NULL
) STRICT;

-- Prices of shares are in the main currency, not in cents, since many have more
-- than two decimals.
CREATE TABLE holding (
    id         INTEGER PRIMARY KEY,
    account_id INTEGER NOT NULL REFERENCES account ON DELETE CASCADE,
    isin       TEXT NOT NULL,
    name       TEXT NOT NULL,
    -- None once it is sold. The row stays for its bookings.
    pieces     REAL NOT NULL,
    price      REAL NOT NULL,
    paid       REAL,
    -- When the price last came from a trade and not from the bank.
    traded_at  TEXT,
    UNIQUE (account_id, isin)
) STRICT;

-- Every ISIN that was ever held. The money of a sale arrives when the share has
-- already left the depot.
CREATE TABLE share (
    isin TEXT PRIMARY KEY
) STRICT;

-- What coins and shares were worth at the end of a month, in cents. The row of
-- the running month follows every fetch.
CREATE TABLE worth (
    account_id INTEGER NOT NULL REFERENCES account ON DELETE CASCADE,
    month      TEXT NOT NULL,
    value      INTEGER NOT NULL,
    PRIMARY KEY (account_id, month)
) STRICT;

-- kind says where money does not count as spent: income, savings and moves
-- between own accounts. hue is a place in the palette or a colour as a hex.
CREATE TABLE category (
    id            INTEGER PRIMARY KEY,
    parent_id     INTEGER REFERENCES category ON DELETE CASCADE,
    kind          TEXT CHECK (kind IN ('in', 'save', 'move')),
    name          TEXT NOT NULL,
    art           TEXT,
    hue           TEXT NOT NULL DEFAULT '0',
    monthly_limit INTEGER,
    words         TEXT NOT NULL DEFAULT '',
    edited        INTEGER NOT NULL DEFAULT 0,
    position      INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX category_parent ON category (parent_id);

-- day is the day of the debit, every the months between two of them, and
-- saving_from the day since which money is put aside for it. alias is what the
-- one who made it calls it, where a contract they do not see has the name.
CREATE TABLE contract (
    id          INTEGER PRIMARY KEY,
    name        TEXT NOT NULL,
    alias       TEXT,
    payee_key   TEXT NOT NULL,
    amount      INTEGER NOT NULL CONSTRAINT amount_too_large CHECK (amount BETWEEN -10000000000000 AND 10000000000000),
    -- The last price that somebody typed, and the newest booking there was then.
    typed       INTEGER,
    typed_after INTEGER,
    day         INTEGER NOT NULL CHECK (day BETWEEN 1 AND 31),
    every       INTEGER NOT NULL DEFAULT 1 CHECK (every BETWEEN 1 AND 24),
    since       TEXT NOT NULL,
    until       TEXT,
    category_id INTEGER REFERENCES category ON DELETE SET NULL,
    saving_from TEXT,
    notice      TEXT NOT NULL DEFAULT '',
    remind      INTEGER NOT NULL DEFAULT 0,
    remind_in   TEXT,
    remind_from TEXT,
    papers      TEXT,
    made_by     INTEGER REFERENCES person ON DELETE SET NULL
) STRICT;

CREATE TABLE no_contract (
    payee_key TEXT PRIMARY KEY
) STRICT;

CREATE TABLE loan (
    id          INTEGER PRIMARY KEY,
    contract_id INTEGER REFERENCES contract ON DELETE SET NULL,
    name        TEXT NOT NULL,
    art         TEXT NOT NULL,
    sum         INTEGER NOT NULL CONSTRAINT amount_too_large CHECK (sum BETWEEN -10000000000000 AND 10000000000000),
    rate        REAL NOT NULL,
    pay         INTEGER NOT NULL CONSTRAINT amount_too_large CHECK (pay BETWEEN -10000000000000 AND 10000000000000),
    since       TEXT NOT NULL,
    extras      TEXT NOT NULL DEFAULT '[]',
    made_by     INTEGER REFERENCES person ON DELETE SET NULL
) STRICT;

CREATE TABLE goal (
    id         INTEGER PRIMARY KEY,
    account_id INTEGER NOT NULL REFERENCES account ON DELETE CASCADE,
    name       TEXT NOT NULL,
    art        TEXT NOT NULL,
    target     INTEGER NOT NULL CONSTRAINT amount_too_large CHECK (target BETWEEN -10000000000000 AND 10000000000000),
    saved      INTEGER NOT NULL DEFAULT 0 CONSTRAINT amount_too_large CHECK (saved BETWEEN -10000000000000 AND 10000000000000),
    monthly    INTEGER NOT NULL DEFAULT 0 CONSTRAINT amount_too_large CHECK (monthly BETWEEN -10000000000000 AND 10000000000000)
) STRICT;

-- A recurring booking that adds to a goal by itself.
CREATE TABLE feed (
    goal_id INTEGER NOT NULL REFERENCES goal ON DELETE CASCADE,
    key     TEXT NOT NULL,
    amount  INTEGER NOT NULL CONSTRAINT amount_too_large CHECK (amount BETWEEN -10000000000000 AND 10000000000000),
    PRIMARY KEY (goal_id, key)
) STRICT;

CREATE TABLE project (
    id      INTEGER PRIMARY KEY,
    name    TEXT NOT NULL,
    art     TEXT NOT NULL,
    first   TEXT NOT NULL,
    last    TEXT NOT NULL,
    budget  INTEGER,
    words   TEXT NOT NULL DEFAULT '[]',
    early   INTEGER NOT NULL DEFAULT 0,
    made_by INTEGER REFERENCES person ON DELETE SET NULL
) STRICT;

CREATE TABLE booking (
    -- Never given twice, since a stated balance knows the older ones by it.
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id       INTEGER NOT NULL REFERENCES account ON DELETE CASCADE,
    day              TEXT NOT NULL,
    name             TEXT NOT NULL,
    payee_key        TEXT NOT NULL,
    purpose          TEXT NOT NULL DEFAULT '',
    iban             TEXT,
    amount           INTEGER NOT NULL CONSTRAINT amount_too_large CHECK (amount BETWEEN -10000000000000 AND 10000000000000),
    -- As the bank has it, where that is not in the main currency.
    raw              INTEGER CONSTRAINT amount_too_large CHECK (raw BETWEEN -10000000000000 AND 10000000000000),
    currency         TEXT,
    -- The bank named nobody on the other side, so name is its own text.
    nameless         INTEGER NOT NULL DEFAULT 0,
    category_id      INTEGER REFERENCES category ON DELETE SET NULL,
    contract_id      INTEGER REFERENCES contract ON DELETE SET NULL,
    -- Null until the user writes one, empty when they emptied it.
    note             TEXT,
    hint             TEXT,
    hint_art         TEXT,
    art              TEXT,
    idea_id          INTEGER REFERENCES category ON DELETE SET NULL,
    aside            INTEGER NOT NULL DEFAULT 0,
    own              INTEGER NOT NULL DEFAULT 0,
    fix              INTEGER NOT NULL DEFAULT 0,
    -- Entered by hand before a balance was stated, which holds it: 1 for that
    -- of a statement, 2 for a correction.
    settled          INTEGER NOT NULL DEFAULT 0,
    -- What stated_day and stated_after of the account were before this correction.
    was_stated_day   TEXT,
    was_stated_after INTEGER,
    -- The app it was moved in from, until the bank has it too.
    source           TEXT,
    route_from       INTEGER,
    route_to         INTEGER,
    split_of         INTEGER,
    split_sum        INTEGER,
    refund_of        INTEGER REFERENCES booking ON DELETE SET NULL,
    was_category_id  INTEGER REFERENCES category ON DELETE SET NULL,
    no_refund        INTEGER NOT NULL DEFAULT 0,
    project_id       INTEGER REFERENCES project ON DELETE SET NULL,
    no_project       INTEGER NOT NULL DEFAULT 0,
    -- The share it is a payout of, and the pieces there were when it came.
    holding_id       INTEGER REFERENCES holding ON DELETE SET NULL,
    held             REAL,
    -- The share that was bought or sold with it.
    trade_id         INTEGER REFERENCES holding ON DELETE SET NULL,
    receipt          TEXT,
    bank_ref         TEXT,
    -- Whether the assistant has looked at it.
    looked           INTEGER NOT NULL DEFAULT 0,
    rev              INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX booking_day ON booking (day DESC, id DESC);
CREATE INDEX booking_payee ON booking (payee_key);
CREATE INDEX booking_account ON booking (account_id, day);
CREATE INDEX booking_ref ON booking (account_id, bank_ref) WHERE bank_ref IS NOT NULL;
CREATE INDEX booking_category ON booking (category_id);
CREATE INDEX booking_contract ON booking (contract_id, day DESC, id DESC);
CREATE INDEX booking_refund ON booking (refund_of) WHERE refund_of IS NOT NULL;
CREATE INDEX booking_split ON booking (split_of) WHERE split_of IS NOT NULL;
CREATE INDEX booking_project ON booking (project_id) WHERE project_id IS NOT NULL;
CREATE INDEX booking_holding ON booking (holding_id) WHERE holding_id IS NOT NULL;
CREATE INDEX booking_trade ON booking (trade_id) WHERE trade_id IS NOT NULL;
CREATE INDEX booking_rev ON booking (rev);

-- What a booking has added to a goal, which goes again with one that was
-- entered by mistake.
CREATE TABLE fed (
    booking_id INTEGER NOT NULL REFERENCES booking ON DELETE CASCADE,
    goal_id    INTEGER NOT NULL REFERENCES goal ON DELETE CASCADE,
    amount     INTEGER NOT NULL,
    PRIMARY KEY (booking_id, goal_id)
) STRICT;

-- What the assistant wrote about facts that are still the same. key is a hash
-- of everything it was asked with.
CREATE TABLE said (
    key    TEXT PRIMARY KEY,
    day    TEXT NOT NULL,
    answer TEXT NOT NULL
) STRICT;

CREATE TABLE gone (
    booking_id INTEGER PRIMARY KEY,
    rev        INTEGER NOT NULL
) STRICT;

CREATE TRIGGER booking_new AFTER INSERT ON booking BEGIN
    UPDATE booking SET rev = (SELECT rev FROM clock) WHERE id = new.id;
END;
CREATE TRIGGER booking_changed AFTER UPDATE ON booking WHEN new.rev = old.rev AND new.rev < (SELECT rev FROM clock) BEGIN
    UPDATE booking SET rev = (SELECT rev FROM clock) WHERE id = new.id;
END;
-- Money that came back is on its own again once its purchase is gone.
CREATE TRIGGER purchase_gone BEFORE DELETE ON booking BEGIN
    UPDATE booking SET category_id = was_category_id, was_category_id = NULL, refund_of = NULL, aside = 0 WHERE refund_of = old.id;
END;
CREATE TRIGGER booking_gone AFTER DELETE ON booking BEGIN
    INSERT OR REPLACE INTO gone VALUES (old.id, (SELECT rev FROM clock));
END;

-- Clients know categories and contracts by name, so a new name is a change to
-- every booking that carries it.
CREATE TRIGGER category_renamed AFTER UPDATE OF name ON category WHEN new.name <> old.name BEGIN
    UPDATE booking SET rev = (SELECT rev FROM clock)
    WHERE category_id = new.id OR idea_id = new.id
       OR category_id IN (SELECT id FROM category WHERE parent_id = new.id)
       OR idea_id IN (SELECT id FROM category WHERE parent_id = new.id);
END;
CREATE TRIGGER contract_renamed AFTER UPDATE OF name, alias ON contract WHEN new.name <> old.name OR new.alias IS NOT old.alias BEGIN
    UPDATE booking SET rev = (SELECT rev FROM clock) WHERE contract_id = new.id;
END;

CREATE TABLE rule (
    id          INTEGER PRIMARY KEY,
    category_id INTEGER NOT NULL REFERENCES category ON DELETE CASCADE,
    by          TEXT NOT NULL CHECK (by IN ('ki', 'du')),
    made_by     INTEGER REFERENCES person ON DELETE SET NULL
) STRICT;

-- A word leads to one place only. key is the word in lower case.
CREATE TABLE rule_word (
    key      TEXT PRIMARY KEY,
    word     TEXT NOT NULL,
    rule_id  INTEGER NOT NULL REFERENCES rule ON DELETE CASCADE,
    position INTEGER NOT NULL
) STRICT;

-- paid_contract is set on every part of a divided debit, contract_id only on
-- the first.
CREATE VIEW spending AS
SELECT b.*, coalesce(c.parent_id, c.id) AS top_id, coalesce(b.contract_id, (SELECT contract_id FROM booking w WHERE w.id = b.split_of)) AS paid_contract
FROM booking b
LEFT JOIN category c ON c.id = b.category_id
WHERE NOT b.aside AND c.kind IS NULL;
