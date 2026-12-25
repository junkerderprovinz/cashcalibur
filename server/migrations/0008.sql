-- A debit can come less often than every two years. A column takes its check
-- along when it is dropped, which spares a new table for contract.
ALTER TABLE contract RENAME COLUMN every TO narrow;
ALTER TABLE contract ADD COLUMN every INTEGER NOT NULL DEFAULT 1 CHECK (every BETWEEN 1 AND 60);
UPDATE contract SET every = narrow;
ALTER TABLE contract DROP COLUMN narrow;
