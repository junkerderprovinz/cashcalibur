-- The last day of the guarantee on what was bought, for a booking with a
-- receipt.
ALTER TABLE booking ADD COLUMN guarantee TEXT;
