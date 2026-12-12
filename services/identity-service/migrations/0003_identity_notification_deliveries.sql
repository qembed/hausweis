-- Remove legacy secret-bearing notification events before deploying the
-- non-secret domain-event contract. These events have no publisher yet.
DELETE FROM outbox_events
WHERE event_type IN ('identity.email_verification.requested', 'identity.password_reset.requested');

CREATE TABLE identity_notification_deliveries (
    id uuid PRIMARY KEY,
    delivery_type text NOT NULL CHECK (delivery_type IN ('email_verification', 'password_reset')),
    user_id uuid NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    recipient text NOT NULL,
    display_name text NOT NULL,
    encrypted_payload bytea NOT NULL,
    expires_at timestamptz NOT NULL,
    delivered_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX identity_notification_deliveries_pending_idx
    ON identity_notification_deliveries (created_at)
    WHERE delivered_at IS NULL;
CREATE INDEX identity_notification_deliveries_expiry_idx
    ON identity_notification_deliveries (expires_at);

CREATE TABLE identity_auth_attempts (
    email_fingerprint bytea PRIMARY KEY,
    attempts integer NOT NULL CHECK (attempts > 0),
    window_started_at timestamptz NOT NULL
);
CREATE INDEX identity_auth_attempts_window_idx ON identity_auth_attempts (window_started_at);