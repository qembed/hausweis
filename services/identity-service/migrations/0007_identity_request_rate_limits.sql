-- Application-level request throttles. Fingerprints are keyed HMACs; raw
-- email addresses and client IPs are never persisted.
-- 1=registration email (3/day), 2=registration IP (20/hour),
-- 3=password-reset email (3/hour), 4=password-reset IP (10/hour).
CREATE TABLE identity_request_limits (
    scope smallint NOT NULL CHECK (scope BETWEEN 1 AND 4),
    fingerprint bytea NOT NULL,
    requests integer NOT NULL CHECK (requests > 0),
    window_started_at timestamptz NOT NULL,
    PRIMARY KEY (scope, fingerprint)
);

CREATE INDEX identity_request_limits_window_idx
    ON identity_request_limits (window_started_at);
