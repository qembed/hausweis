-- Aggregate login abuse across email addresses and source networks.
-- Scope 1=email (soft delay only), 2=IP (/64 for IPv6), 3=email+IP.
-- All fingerprints are keyed; raw identifiers are never persisted.
DROP TABLE identity_auth_attempts;

CREATE TABLE identity_auth_attempts (
    scope smallint NOT NULL CHECK (scope BETWEEN 1 AND 3),
    fingerprint bytea NOT NULL,
    failed_attempts integer NOT NULL CHECK (failed_attempts > 0),
    window_started_at timestamptz NOT NULL,
    locked_until timestamptz,
    next_allowed_at timestamptz,
    PRIMARY KEY (scope, fingerprint)
);

CREATE INDEX identity_auth_attempts_locked_idx
    ON identity_auth_attempts (scope, locked_until)
    WHERE locked_until IS NOT NULL;

CREATE INDEX identity_auth_attempts_next_allowed_idx
    ON identity_auth_attempts (scope, next_allowed_at)
    WHERE next_allowed_at IS NOT NULL;
