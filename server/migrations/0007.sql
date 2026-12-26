-- The parts the picture of a person was put together from, as JSON. A photo has
-- none.
ALTER TABLE person ADD COLUMN figure TEXT;

-- A picture gets another mark each time, so that a page knows when to load it anew.
CREATE TABLE photo (
    person_id INTEGER PRIMARY KEY REFERENCES person ON DELETE CASCADE,
    mark      TEXT NOT NULL,
    image     BLOB NOT NULL
) STRICT;
