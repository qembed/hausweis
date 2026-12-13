-- Abuse controls for unauthenticated account creation and password-reset requests.
-- request_type: 1=registration, 2=password reset; scope: 1=email cooldown,
-- 2=source IP window, 3=email+IP window. Only keyed fingerprints are persisted.
CREATE TABLE identity_sensitive_request_attempts (
    request_type smallint NOT NULL CHECK (request_type BETWEEN 1 AND 2),
    scope smallint NOT NULL CHECK (scope BETWEEN 1 AND 3),
    fingerprint bytea NOT NULL,
    requests integer NOT NULL CHECK (requests > 0),
    window_started_at timestamptz NOT NULL,
    next_allowed_at timestamptz,
    PRIMARY KEY (request_type, scope, fingerprint)
);

CREATE INDEX identity_sensitive_request_attempts_window_idx
    ON identity_sensitive_request_attempts (window_started_at);
CREATE INDEX identity_sensitive_request_attempts_cooldown_idx
    ON identity_sensitive_request_attempts (next_allowed_at)
    WHERE next_allowed_at IS NOT NULL;
