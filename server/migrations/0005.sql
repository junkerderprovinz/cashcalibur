-- Something bought for several people, paid by whoever holds the account of the
-- booking.
CREATE TABLE common (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    booking_id INTEGER NOT NULL UNIQUE REFERENCES booking ON DELETE CASCADE,
    added      TEXT NOT NULL
) STRICT;

-- What one person bears of it. The amounts add up to what the booking comes to
-- and follow it by weight. Nobody is named once the person is gone.
CREATE TABLE portion (
    id        INTEGER PRIMARY KEY,
    common_id INTEGER NOT NULL REFERENCES common ON DELETE CASCADE,
    person_id INTEGER REFERENCES person ON DELETE SET NULL,
    weight    INTEGER NOT NULL CHECK (weight > 0),
    amount    INTEGER NOT NULL,
    UNIQUE (common_id, person_id)
) STRICT;
CREATE INDEX portion_person ON portion (person_id);

-- Money that one person gave another to be even, and the booking it arrived
-- with, which then counts as no income. was_category_id and was_aside are
-- what that booking had before.
CREATE TABLE settlement (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    from_id         INTEGER NOT NULL REFERENCES person ON DELETE CASCADE,
    to_id           INTEGER NOT NULL REFERENCES person ON DELETE CASCADE,
    amount          INTEGER NOT NULL CHECK (amount > 0),
    day             TEXT NOT NULL,
    booking_id      INTEGER UNIQUE REFERENCES booking ON DELETE SET NULL,
    was_category_id INTEGER REFERENCES category ON DELETE SET NULL,
    was_aside       INTEGER NOT NULL DEFAULT 0
) STRICT;

-- What is left of expenses and settlements that went with a person or an
-- account, so that everybody else is owed what they were before.
CREATE TABLE carried (
    person_id INTEGER PRIMARY KEY REFERENCES person ON DELETE CASCADE,
    amount    INTEGER NOT NULL
) STRICT;

-- What the others bear of a booking.
CREATE VIEW borne AS
SELECT c.booking_id, sum(p.amount) AS amount
FROM common c JOIN portion p ON p.common_id = c.id JOIN booking b ON b.id = c.booking_id JOIN account a ON a.id = b.account_id
WHERE p.person_id IS NOT a.holder
GROUP BY c.booking_id;

DROP VIEW spending;
-- counts is the part of the amount that is not borne by others. paid_contract is
-- set on every part of a divided debit, contract_id only on the first.
CREATE VIEW spending AS
SELECT b.*, b.amount + coalesce((SELECT amount FROM borne WHERE booking_id = b.id), 0) AS counts,
       coalesce(c.parent_id, c.id) AS top_id, coalesce(b.contract_id, (SELECT contract_id FROM booking w WHERE w.id = b.split_of)) AS paid_contract
FROM booking b
LEFT JOIN category c ON c.id = b.category_id
WHERE NOT b.aside AND c.kind IS NULL;
