-- Sorting goes through the bookings by name, up to a thousand names at once.
CREATE INDEX booking_name ON booking (name);
