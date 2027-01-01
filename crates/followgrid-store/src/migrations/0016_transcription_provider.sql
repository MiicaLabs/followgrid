-- Additive: transcription gets an endpoint of its own. A saved speech model keeps the endpoint it
-- used so far, which was the summary's.
INSERT INTO settings (key, value)
SELECT 'byok_stt_base_url', value FROM settings
WHERE key = 'byok_base_url' AND EXISTS (SELECT 1 FROM settings WHERE key = 'byok_stt_model');

-- Marks an endpoint saved before this version, whose key the daemon still has to copy to any
-- keychain account it did not use yet. The keychain cannot be touched from here.
INSERT INTO settings (key, value)
SELECT 'byok_key_inherit', '1' FROM settings WHERE key = 'byok_base_url';
