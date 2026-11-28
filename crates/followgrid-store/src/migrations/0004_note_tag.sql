-- Additive: nullable tag on notes. NULL is an ordinary note; 'marker' is a quick marker.
-- The allowed values are checked in the domain, so new kinds need no table rebuild.

ALTER TABLE notes ADD COLUMN tag TEXT;
