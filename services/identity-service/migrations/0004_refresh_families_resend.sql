-- Each login creates an independent refresh-token family with a fixed absolute lifetime.
CREATE TABLE session_families (
    id uuid PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    expires_at timestamptz NOT NULL,
    revoked_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now()
);
INSERT INTO session_families (id, user_id, expires_at, revoked_at, created_at)
SELECT id, user_id, expires_at, revoked_at, created_at FROM sessions;
ALTER TABLE sessions ADD COLUMN family_id uuid;
UPDATE sessions SET family_id = id;
ALTER TABLE sessions ALTER COLUMN family_id SET NOT NULL;
ALTER TABLE sessions ADD CONSTRAINT sessions_family_id_fk
    FOREIGN KEY (family_id) REFERENCES session_families(id) ON DELETE CASCADE;
ALTER TABLE sessions ADD COLUMN replaced_at timestamptz;
ALTER TABLE sessions ADD COLUMN replacement_refresh_token_encrypted bytea;
CREATE INDEX session_families_user_idx ON session_families(user_id);
CREATE INDEX sessions_family_idx ON sessions(family_id);

-- Only keyed email fingerprints are persisted; raw addresses never enter this table.
CREATE TABLE identity_verification_resend_limits (
    email_fingerprint bytea PRIMARY KEY,
    requests integer NOT NULL CHECK (requests > 0),
    window_started_at timestamptz NOT NULL,
    last_requested_at timestamptz NOT NULL
);
CREATE INDEX identity_verification_resend_limits_window_idx
    ON identity_verification_resend_limits(window_started_at);
