-- What an account is more exactly than its kind, such as 'kreditkarte'.
ALTER TABLE account ADD COLUMN sort TEXT;

-- The choice had nothing closer than cash for these.
UPDATE account SET kind = 'giro', sort = 'kreditkarte' WHERE kind = 'bar' AND lower(name) LIKE '%kreditkarte%';
UPDATE account SET kind = 'giro', sort = 'online' WHERE kind = 'bar' AND lower(name) LIKE '%paypal%';
