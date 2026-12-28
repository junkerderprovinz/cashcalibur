-- Sorting goes through the bookings by name, up to a thousand names at once.
CREATE INDEX booking_name ON booking (name);

-- Whoever typed a booking, read it in or moved it, and the revision in which
-- they did. Older ones have no name there and count as those of whoever holds the
-- account. The number of somebody who is gone stays, since it goes to nobody else.
ALTER TABLE booking ADD COLUMN named_by INTEGER;
ALTER TABLE booking ADD COLUMN named_at INTEGER NOT NULL DEFAULT 1;
ALTER TABLE category ADD COLUMN made_by INTEGER REFERENCES person ON DELETE SET NULL;

-- The revision in which its maker chose what belongs to it. A booking that others
-- name later does not open it to them.
ALTER TABLE contract ADD COLUMN chosen_at INTEGER NOT NULL DEFAULT 0;
ALTER TABLE project ADD COLUMN chosen_at INTEGER NOT NULL DEFAULT 0;
ALTER TABLE rule ADD COLUMN chosen_at INTEGER NOT NULL DEFAULT 0;
UPDATE contract SET chosen_at = (SELECT rev FROM clock);
UPDATE project SET chosen_at = (SELECT rev FROM clock);
UPDATE rule SET chosen_at = (SELECT rev FROM clock);
CREATE INDEX contract_payee ON contract (payee_key);

-- Whoever added a goal, which can lie on an account of somebody else.
ALTER TABLE goal ADD COLUMN made_by INTEGER;
UPDATE goal SET made_by = coalesce(person_id, (SELECT holder FROM account WHERE id = account_id));

-- Bookings repeat the names of what they belong to, so one without an end would
-- make every look at them too large. The number keeps two of them apart.
UPDATE category SET name = substr(name, 1, 500) || ' ' || id WHERE length(name) > 1000;
UPDATE category SET words = substr(words, 1, 20000) WHERE length(words) > 20000;
UPDATE contract SET name = substr(name, 1, 500) || ' ' || id WHERE length(name) > 1000;
UPDATE contract SET alias = substr(alias, 1, 500) || ' ' || id WHERE length(alias) > 1000;
UPDATE account SET name = substr(name, 1, 500) || ' ' || id WHERE length(name) > 1000;
UPDATE project SET name = substr(name, 1, 500) || ' ' || id WHERE length(name) > 1000;
UPDATE person SET name = substr(name, 1, 500) || ' ' || id WHERE length(name) > 1000;
