CREATE TABLE project_documents (
    id uuid PRIMARY KEY,
    project_id uuid NOT NULL,
    document_type smallint NOT NULL CHECK (document_type BETWEEN 1 AND 9),
    display_name text NOT NULL CHECK (char_length(display_name) BETWEEN 1 AND 160),
    classification smallint NOT NULL DEFAULT 1 CHECK (classification = 1),
    state smallint NOT NULL DEFAULT 1 CHECK (state IN (1, 2)),
    current_version bigint NOT NULL CHECK (current_version > 0),
    created_by_actor_id uuid NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX project_documents_project_created_idx
    ON project_documents (project_id, created_at DESC, id DESC);

CREATE TABLE project_document_versions (
    document_id uuid NOT NULL REFERENCES project_documents(id) ON DELETE RESTRICT,
    version bigint NOT NULL CHECK (version > 0),
    baseline_version bigint NOT NULL CHECK (baseline_version > 0),
    object_id uuid NOT NULL UNIQUE,
    original_sha256 bytea CHECK (original_sha256 IS NULL OR octet_length(original_sha256) = 32),
    size_bytes bigint NOT NULL CHECK (size_bytes BETWEEN 1 AND 104857600),
    declared_media_type text NOT NULL CHECK (declared_media_type IN ('application/pdf', 'image/jpeg', 'image/png')),
    detected_media_type text,
    original_filename text NOT NULL CHECK (char_length(original_filename) BETWEEN 1 AND 255),
    uploaded_by_actor_id uuid NOT NULL,
    uploaded_at timestamptz NOT NULL DEFAULT now(),
    finalized_at timestamptz,
    supersedes_version bigint,
    PRIMARY KEY (document_id, version),
    FOREIGN KEY (document_id, supersedes_version)
        REFERENCES project_document_versions(document_id, version)
        DEFERRABLE INITIALLY DEFERRED,
    CHECK (supersedes_version IS NULL OR supersedes_version < version)
);

ALTER TABLE project_documents
    ADD CONSTRAINT project_documents_current_version_fk
    FOREIGN KEY (id, current_version)
    REFERENCES project_document_versions(document_id, version)
    DEFERRABLE INITIALLY DEFERRED;

CREATE TABLE project_document_version_status (
    document_id uuid NOT NULL,
    version bigint NOT NULL,
    scan_state smallint NOT NULL DEFAULT 1 CHECK (scan_state BETWEEN 1 AND 5),
    lifecycle_state smallint NOT NULL DEFAULT 1 CHECK (lifecycle_state BETWEEN 1 AND 4),
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (document_id, version),
    FOREIGN KEY (document_id, version)
        REFERENCES project_document_versions(document_id, version)
        ON DELETE RESTRICT
);

CREATE TABLE project_document_scan_events (
    id uuid PRIMARY KEY,
    document_id uuid NOT NULL,
    version bigint NOT NULL,
    scan_state smallint NOT NULL CHECK (scan_state BETWEEN 1 AND 5),
    scanner_name text NOT NULL,
    scanner_version text NOT NULL,
    signature_database_version text NOT NULL,
    result_reference text NOT NULL DEFAULT '',
    occurred_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (document_id, version)
        REFERENCES project_document_versions(document_id, version)
        ON DELETE RESTRICT
);
CREATE INDEX project_document_scan_events_version_idx
    ON project_document_scan_events(document_id, version, occurred_at, id);

CREATE TABLE project_document_upload_intents (
    id uuid PRIMARY KEY,
    document_id uuid NOT NULL,
    target_version bigint NOT NULL CHECK (target_version > 0),
    project_id uuid NOT NULL,
    baseline_version bigint NOT NULL CHECK (baseline_version > 0),
    object_id uuid NOT NULL UNIQUE,
    object_key text NOT NULL UNIQUE,
    actor_id uuid NOT NULL,
    idempotency_key text NOT NULL CHECK (char_length(idempotency_key) BETWEEN 1 AND 128),
    request_fingerprint bytea NOT NULL CHECK (octet_length(request_fingerprint) = 32),
    expected_size_bytes bigint NOT NULL CHECK (expected_size_bytes BETWEEN 1 AND 104857600),
    declared_media_type text NOT NULL CHECK (declared_media_type IN ('application/pdf', 'image/jpeg', 'image/png')),
    expected_sha256 bytea CHECK (expected_sha256 IS NULL OR octet_length(expected_sha256) = 32),
    state smallint NOT NULL DEFAULT 1 CHECK (state BETWEEN 1 AND 9),
    expires_at timestamptz NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    finalized_at timestamptz,
    UNIQUE (actor_id, idempotency_key),
    FOREIGN KEY (document_id) REFERENCES project_documents(id) ON DELETE RESTRICT
);
CREATE INDEX project_document_upload_intents_expiry_idx
    ON project_document_upload_intents(expires_at)
    WHERE state IN (1, 2, 3);

CREATE TABLE project_document_scan_tasks (
    id uuid PRIMARY KEY,
    document_id uuid NOT NULL,
    version bigint NOT NULL,
    state smallint NOT NULL DEFAULT 1 CHECK (state BETWEEN 1 AND 5),
    attempts integer NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    available_at timestamptz NOT NULL DEFAULT now(),
    lease_expires_at timestamptz,
    last_error_code text NOT NULL DEFAULT '',
    created_at timestamptz NOT NULL DEFAULT now(),
    completed_at timestamptz,
    UNIQUE (document_id, version),
    FOREIGN KEY (document_id, version)
        REFERENCES project_document_versions(document_id, version)
        ON DELETE RESTRICT
);
CREATE INDEX project_document_scan_tasks_claim_idx
    ON project_document_scan_tasks(available_at, created_at)
    WHERE state IN (1, 2);

CREATE TABLE project_document_audit_events (
    id uuid PRIMARY KEY,
    project_id uuid NOT NULL,
    document_id uuid,
    actor_id uuid NOT NULL,
    action text NOT NULL,
    occurred_at timestamptz NOT NULL DEFAULT now(),
    metadata bytea NOT NULL DEFAULT ''::bytea
);
CREATE INDEX project_document_audit_project_idx
    ON project_document_audit_events(project_id, occurred_at, id);

CREATE TABLE project_document_outbox_events (
    id uuid PRIMARY KEY,
    aggregate_id uuid NOT NULL,
    aggregate_version bigint NOT NULL CHECK (aggregate_version > 0),
    event_type text NOT NULL,
    event_version integer NOT NULL DEFAULT 1 CHECK (event_version > 0),
    payload bytea NOT NULL,
    occurred_at timestamptz NOT NULL DEFAULT now(),
    published_at timestamptz,
    attempts integer NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    UNIQUE (aggregate_id, aggregate_version, event_type)
);
CREATE INDEX project_document_outbox_pending_idx
    ON project_document_outbox_events(occurred_at, id)
    WHERE published_at IS NULL;

CREATE FUNCTION reject_project_document_immutable_mutation() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'project document version and audit history are immutable'
        USING ERRCODE = '55000';
END;
$$;

CREATE TRIGGER project_document_versions_immutable
    BEFORE UPDATE OR DELETE ON project_document_versions
    FOR EACH ROW EXECUTE FUNCTION reject_project_document_immutable_mutation();

CREATE TRIGGER project_document_scan_events_immutable
    BEFORE UPDATE OR DELETE ON project_document_scan_events
    FOR EACH ROW EXECUTE FUNCTION reject_project_document_immutable_mutation();

CREATE TRIGGER project_document_audit_events_immutable
    BEFORE UPDATE OR DELETE ON project_document_audit_events
    FOR EACH ROW EXECUTE FUNCTION reject_project_document_immutable_mutation();
