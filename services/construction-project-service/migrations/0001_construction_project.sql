CREATE TABLE construction_projects (
    id uuid PRIMARY KEY,
    owner_user_id uuid NOT NULL,
    status smallint NOT NULL DEFAULT 1 CHECK (status IN (1, 2)),
    current_baseline_version bigint NOT NULL DEFAULT 1 CHECK (current_baseline_version > 0),
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX construction_projects_owner_created_idx
    ON construction_projects (owner_user_id, created_at DESC, id DESC);

CREATE TABLE project_baselines (
    project_id uuid NOT NULL REFERENCES construction_projects(id) ON DELETE RESTRICT,
    version bigint NOT NULL CHECK (version > 0),
    display_name text NOT NULL CHECK (char_length(display_name) BETWEEN 1 AND 160),
    house_profile smallint NOT NULL CHECK (house_profile = 1),
    country_code char(2) NOT NULL CHECK (country_code = 'LV'),
    cadastral_designation text NOT NULL DEFAULT '' CHECK (octet_length(cadastral_designation) <= 128),
    address text NOT NULL DEFAULT '' CHECK (octet_length(address) <= 512),
    municipality text NOT NULL DEFAULT '' CHECK (octet_length(municipality) <= 160),
    latitude double precision,
    longitude double precision,
    change_reason text NOT NULL DEFAULT '',
    published_by_user_id uuid NOT NULL,
    published_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (project_id, version),
    CHECK ((latitude IS NULL) = (longitude IS NULL)),
    CHECK (latitude IS NULL OR latitude BETWEEN -90 AND 90),
    CHECK (longitude IS NULL OR longitude BETWEEN -180 AND 180),
    CHECK (cadastral_designation <> '' OR address <> '' OR latitude IS NOT NULL)
);

ALTER TABLE construction_projects
    ADD CONSTRAINT construction_projects_current_baseline_fk
    FOREIGN KEY (id, current_baseline_version)
    REFERENCES project_baselines(project_id, version)
    DEFERRABLE INITIALLY DEFERRED;

CREATE TABLE project_idempotency_keys (
    owner_user_id uuid NOT NULL,
    idempotency_key text NOT NULL CHECK (char_length(idempotency_key) BETWEEN 1 AND 128),
    request_hash bytea NOT NULL CHECK (octet_length(request_hash) = 32),
    project_id uuid NOT NULL REFERENCES construction_projects(id) ON DELETE RESTRICT,
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (owner_user_id, idempotency_key)
);

CREATE TABLE project_audit_events (
    id uuid PRIMARY KEY,
    project_id uuid NOT NULL REFERENCES construction_projects(id) ON DELETE RESTRICT,
    actor_user_id uuid NOT NULL,
    action text NOT NULL,
    aggregate_version bigint NOT NULL,
    occurred_at timestamptz NOT NULL DEFAULT now(),
    metadata bytea NOT NULL DEFAULT ''::bytea
);
CREATE INDEX project_audit_events_project_idx
    ON project_audit_events(project_id, occurred_at, id);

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
CREATE INDEX construction_project_outbox_pending_idx
    ON outbox_events(occurred_at, id) WHERE published_at IS NULL;

-- Baseline history is append-only, including protection against accidental application writes.
CREATE FUNCTION reject_project_baseline_mutation() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'project baselines are immutable' USING ERRCODE = '55000';
END;
$$;
CREATE TRIGGER project_baselines_immutable
    BEFORE UPDATE OR DELETE ON project_baselines
    FOR EACH ROW EXECUTE FUNCTION reject_project_baseline_mutation();
CREATE TRIGGER project_audit_events_immutable
    BEFORE UPDATE OR DELETE ON project_audit_events
    FOR EACH ROW EXECUTE FUNCTION reject_project_baseline_mutation();
