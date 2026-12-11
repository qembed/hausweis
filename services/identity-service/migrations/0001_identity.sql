CREATE TABLE accounts (
 id uuid PRIMARY KEY, email text NOT NULL, email_normalized text NOT NULL UNIQUE,
 password_hash text NOT NULL, display_name text NOT NULL,
 status smallint NOT NULL DEFAULT 1 CHECK (status BETWEEN 1 AND 3),
 email_verified_at timestamptz, created_at timestamptz NOT NULL DEFAULT now(),
 updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE sessions (
 id uuid PRIMARY KEY, user_id uuid NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
 refresh_token_hash bytea NOT NULL UNIQUE, expires_at timestamptz NOT NULL,
 revoked_at timestamptz, replaced_by_session_id uuid REFERENCES sessions(id),
 created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX sessions_user_id_idx ON sessions(user_id);
CREATE TABLE outbox_events (
 id uuid PRIMARY KEY, event_type text NOT NULL, event_version integer NOT NULL,
 payload bytea NOT NULL, occurred_at timestamptz NOT NULL DEFAULT now(),
 published_at timestamptz, attempts integer NOT NULL DEFAULT 0
);
CREATE INDEX identity_outbox_pending_idx ON outbox_events(occurred_at) WHERE published_at IS NULL;
CREATE TABLE inbox_messages (message_id uuid PRIMARY KEY, received_at timestamptz NOT NULL DEFAULT now());
