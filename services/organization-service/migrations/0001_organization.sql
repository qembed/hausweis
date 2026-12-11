CREATE TABLE organizations (
 id uuid PRIMARY KEY, display_name text NOT NULL, kind smallint NOT NULL CHECK (kind IN (1, 2)),
 registration_number text, created_by_user_id uuid NOT NULL,
 created_at timestamptz NOT NULL DEFAULT now(), updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE memberships (
 id uuid PRIMARY KEY, organization_id uuid NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
 user_id uuid NOT NULL, status smallint NOT NULL DEFAULT 1 CHECK (status BETWEEN 1 AND 3),
 joined_at timestamptz NOT NULL DEFAULT now(), UNIQUE (organization_id, user_id)
);
CREATE INDEX memberships_user_id_idx ON memberships(user_id);
CREATE TABLE invitations (
 id uuid PRIMARY KEY, organization_id uuid NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
 email_normalized text NOT NULL, invited_by_user_id uuid NOT NULL, role_key text NOT NULL,
 token_hash bytea NOT NULL UNIQUE, expires_at timestamptz NOT NULL, accepted_by_user_id uuid,
 accepted_at timestamptz, revoked_at timestamptz, created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX invitations_org_idx ON invitations(organization_id);
CREATE TABLE outbox_events (
 id uuid PRIMARY KEY, event_type text NOT NULL, event_version integer NOT NULL, payload bytea NOT NULL,
 occurred_at timestamptz NOT NULL DEFAULT now(), published_at timestamptz, attempts integer NOT NULL DEFAULT 0
);
CREATE INDEX organization_outbox_pending_idx ON outbox_events(occurred_at) WHERE published_at IS NULL;
CREATE TABLE inbox_messages (message_id uuid PRIMARY KEY, received_at timestamptz NOT NULL DEFAULT now());
