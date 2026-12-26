-- The last day of the guarantee on what was bought, for a booking with a
-- receipt.
ALTER TABLE booking ADD COLUMN guarantee TEXT;

-- Categories whose bookings a person gathers for their tax return. One that is
-- marked takes its subcategories along.
CREATE TABLE tax_category (
    person_id   INTEGER NOT NULL REFERENCES person ON DELETE CASCADE,
    category_id INTEGER NOT NULL REFERENCES category ON DELETE CASCADE,
    PRIMARY KEY (person_id, category_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX tax_category_category ON tax_category (category_id);

-- Bookings a person treats otherwise than their category.
CREATE TABLE tax_booking (
    person_id  INTEGER NOT NULL REFERENCES person ON DELETE CASCADE,
    booking_id INTEGER NOT NULL REFERENCES booking ON DELETE CASCADE,
    counts     INTEGER NOT NULL,
    PRIMARY KEY (person_id, booking_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX tax_booking_booking ON tax_booking (booking_id);
