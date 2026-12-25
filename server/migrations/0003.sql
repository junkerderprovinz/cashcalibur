-- The day a contract began and how many months it runs at least.
ALTER TABLE contract ADD COLUMN start TEXT;
ALTER TABLE contract ADD COLUMN term INTEGER CHECK (term > 0);
