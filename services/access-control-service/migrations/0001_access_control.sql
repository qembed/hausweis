CREATE TABLE permissions (permission_key text PRIMARY KEY, description text NOT NULL);
CREATE TABLE roles (role_key text PRIMARY KEY, description text NOT NULL, assignable boolean NOT NULL DEFAULT true);
CREATE TABLE role_permissions (
 role_key text NOT NULL REFERENCES roles(role_key) ON DELETE CASCADE,
 permission_key text NOT NULL REFERENCES permissions(permission_key) ON DELETE CASCADE,
 PRIMARY KEY (role_key, permission_key)
);
CREATE TABLE role_bindings (
 id uuid PRIMARY KEY, subject_user_id uuid NOT NULL, role_key text NOT NULL REFERENCES roles(role_key),
 scope_type smallint NOT NULL CHECK (scope_type BETWEEN 1 AND 4), scope_id uuid,
 granted_by_user_id uuid NOT NULL, created_at timestamptz NOT NULL DEFAULT now(), revoked_at timestamptz
);
CREATE INDEX role_bindings_subject_scope_idx ON role_bindings(subject_user_id, scope_type, scope_id) WHERE revoked_at IS NULL;
CREATE TABLE delegation_rules (
 grantor_role_key text NOT NULL REFERENCES roles(role_key), grantable_role_key text NOT NULL REFERENCES roles(role_key),
 scope_type smallint NOT NULL CHECK (scope_type BETWEEN 1 AND 4),
 PRIMARY KEY (grantor_role_key, grantable_role_key, scope_type)
);
CREATE TABLE policy_state (singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton), policy_version bigint NOT NULL DEFAULT 1);
INSERT INTO policy_state(singleton, policy_version) VALUES (true, 1);
CREATE TABLE outbox_events (
 id uuid PRIMARY KEY, event_type text NOT NULL, event_version integer NOT NULL, payload bytea NOT NULL,
 occurred_at timestamptz NOT NULL DEFAULT now(), published_at timestamptz, attempts integer NOT NULL DEFAULT 0
);
CREATE INDEX access_outbox_pending_idx ON outbox_events(occurred_at) WHERE published_at IS NULL;
CREATE TABLE inbox_messages (message_id uuid PRIMARY KEY, received_at timestamptz NOT NULL DEFAULT now());
