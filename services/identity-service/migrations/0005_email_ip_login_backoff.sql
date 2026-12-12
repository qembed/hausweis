-- Login failures are scoped to a normalized email and a keyed client-IP fingerprint.
-- Counters are intentionally ephemeral; no raw email or IP address is persisted.
DROP TABLE identity_auth_attempts;
CREATE TABLE identity_auth_attempts (
    email_fingerprint bytea NOT NULL,
    ip_fingerprint bytea NOT NULL,
    failed_attempts integer NOT NULL CHECK (failed_attempts > 0),
    window_started_at timestamptz NOT NULL,
    locked_until timestamptz,
    PRIMARY KEY (email_fingerprint, ip_fingerprint)
);
CREATE INDEX identity_auth_attempts_window_idx ON identity_auth_attempts (window_started_at);
CREATE INDEX identity_auth_attempts_locked_idx ON identity_auth_attempts (locked_until)
    WHERE locked_until IS NOT NULL;

-- Re-registration refreshes updated_at, so the pending-account TTL is measured
-- from the latest credential/verification replacement, not original creation.
CREATE INDEX accounts_pending_updated_idx ON accounts (updated_at) WHERE status = 1;
