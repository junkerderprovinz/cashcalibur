-- What stands for a person without a photo, such as the id of one of the people
-- the page has drawn.
ALTER TABLE person ADD COLUMN picture TEXT;

-- A photo gets another mark each time, so that a page knows when to load it anew.
CREATE TABLE photo (
    person_id INTEGER PRIMARY KEY REFERENCES person ON DELETE CASCADE,
    mark      TEXT NOT NULL,
    jpeg      BLOB NOT NULL
) STRICT;
