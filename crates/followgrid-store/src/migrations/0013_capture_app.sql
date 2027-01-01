-- Additive: the app whose sound was recorded (its display name), kept on the meeting because the
-- setting can change later. Null for a whole-system capture and for meetings made before this column.

ALTER TABLE meetings ADD COLUMN capture_app TEXT;
