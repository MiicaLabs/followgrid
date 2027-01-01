-- Additive: why the last summary failed, as 'timeout', 'credentials', 'rate_limit' or 'other'
-- (never the provider's message). Null unless the summary state is 'failed'.

ALTER TABLE meetings ADD COLUMN summary_failure TEXT;
