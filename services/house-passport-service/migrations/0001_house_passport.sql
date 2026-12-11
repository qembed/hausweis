CREATE TABLE house_passports (
    id uuid PRIMARY KEY,
    owner_user_id uuid NOT NULL,
    display_name text NOT NULL CHECK (char_length(display_name) BETWEEN 1 AND 120),
    country_code char(2) NOT NULL DEFAULT '',
    location_description text NOT NULL DEFAULT '' CHECK (octet_length(location_description) <= 2000),
    status smallint NOT NULL DEFAULT 1 CHECK (status IN (1, 2)),
    lifecycle_stage smallint NOT NULL DEFAULT 1 CHECK (lifecycle_stage BETWEEN 1 AND 8),
    version bigint NOT NULL DEFAULT 1 CHECK (version > 0),
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    archived_at timestamptz
);
CREATE INDEX house_passports_owner_created_idx
    ON house_passports (owner_user_id, created_at DESC, id DESC);

CREATE TABLE outbox_events (
    id uuid PRIMARY KEY,
    aggregate_id uuid NOT NULL,
    aggregate_version bigint NOT NULL,
    event_type text NOT NULL,
    event_version integer NOT NULL DEFAULT 1,
    payload bytea NOT NULL,
    occurred_at timestamptz NOT NULL DEFAULT now(),
    published_at timestamptz,
    attempts integer NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    UNIQUE (aggregate_id, aggregate_version, event_type)
);
CREATE INDEX house_passport_outbox_pending_idx
    ON outbox_events (occurred_at, id) WHERE published_at IS NULL;
