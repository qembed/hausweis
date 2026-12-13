-- Durable retry and dead-letter state for the isolated Notification Worker.
ALTER TABLE identity_notification_deliveries
    ADD COLUMN attempt_count integer NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
    ADD COLUMN next_attempt_at timestamptz NOT NULL DEFAULT now(),
    ADD COLUMN locked_until timestamptz,
    ADD COLUMN last_error_code text,
    ADD COLUMN provider_reference text,
    ADD COLUMN dead_lettered_at timestamptz,
    ADD COLUMN submitted_at timestamptz,
    ADD COLUMN provider_status text,
    ADD COLUMN provider_status_at timestamptz;

DROP INDEX IF EXISTS identity_notification_deliveries_user_pending_idx;
CREATE INDEX identity_notification_deliveries_user_pending_idx
    ON identity_notification_deliveries (user_id, delivery_type, created_at)
    WHERE submitted_at IS NULL AND dead_lettered_at IS NULL;
CREATE INDEX identity_notification_deliveries_due_idx
    ON identity_notification_deliveries (next_attempt_at, created_at)
    WHERE delivered_at IS NULL AND dead_lettered_at IS NULL;

-- This role is created by infrastructure/postgres/init-databases.sh.
-- It can claim/update queue rows, but cannot create, delete, or read other Identity data.
GRANT USAGE ON SCHEMA public TO identity_notification_app;
GRANT SELECT ON identity_notification_deliveries TO identity_notification_app;
GRANT UPDATE (
    attempt_count,
    next_attempt_at,
    locked_until,
    last_error_code,
    provider_reference,
    submitted_at,
    provider_status,
    provider_status_at,
    delivered_at,
    dead_lettered_at,
    encrypted_payload
) ON identity_notification_deliveries TO identity_notification_app;
