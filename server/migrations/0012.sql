-- Sorting goes through the bookings by name, up to a thousand names at once.
CREATE INDEX booking_name ON booking (name);

-- Whoever typed a booking or read it in. Null for older ones, which count as
-- those of whoever holds the account.
ALTER TABLE booking ADD COLUMN named_by INTEGER REFERENCES person ON DELETE SET NULL;
ALTER TABLE category ADD COLUMN made_by INTEGER REFERENCES person ON DELETE SET NULL;

-- The last booking there was when its maker chose what belongs to it. One that
-- others enter later does not open it to them.
ALTER TABLE contract ADD COLUMN newest INTEGER NOT NULL DEFAULT 0;
ALTER TABLE project ADD COLUMN newest INTEGER NOT NULL DEFAULT 0;
ALTER TABLE rule ADD COLUMN newest INTEGER NOT NULL DEFAULT 0;
UPDATE contract SET newest = (SELECT coalesce(max(id), 0) FROM booking);
UPDATE project SET newest = (SELECT coalesce(max(id), 0) FROM booking);
UPDATE rule SET newest = (SELECT coalesce(max(id), 0) FROM booking);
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
