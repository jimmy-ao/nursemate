-- Nurses, groups, sign-in sessions and the audit log.

CREATE TABLE nurses (
    id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    first_name    text NOT NULL CHECK (length(trim(first_name)) BETWEEN 1 AND 100),
    last_name     text NOT NULL CHECK (length(trim(last_name)) BETWEEN 1 AND 100),
    phone_number  text CHECK (phone_number ~ '^\+[1-9][0-9]{6,14}$'),
    email         text NOT NULL UNIQUE CHECK (email = lower(email)),
    street        text,
    postal_code   text,
    city          text,
    country       text,
    created_at    timestamptz NOT NULL DEFAULT now(),
    updated_at    timestamptz NOT NULL DEFAULT now(),
    created_by    uuid REFERENCES nurses (id),
    updated_by    uuid REFERENCES nurses (id)
);

-- Build-phase password sign-in. Kept apart from nurses so it can be dropped
-- when Pro Santé Connect replaces it.
CREATE TABLE demo_credentials (
    nurse_id       uuid PRIMARY KEY REFERENCES nurses (id) ON DELETE CASCADE,
    password_hash  text NOT NULL
);

-- Only a hash of each email is kept, to slow down password guessing.
CREATE TABLE sign_in_failures (
    id            bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    email_sha256  bytea NOT NULL,
    failed_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX sign_in_failures_lookup ON sign_in_failures (email_sha256, failed_at);

-- Only a hash of each token is kept, so a database leak does not expose sessions.
CREATE TABLE sessions (
    token_sha256  bytea PRIMARY KEY,
    nurse_id      uuid NOT NULL REFERENCES nurses (id) ON DELETE CASCADE,
    created_at    timestamptz NOT NULL DEFAULT now(),
    expires_at    timestamptz NOT NULL,
    revoked_at    timestamptz,
    CHECK (expires_at > created_at)
);
CREATE INDEX sessions_nurse ON sessions (nurse_id);

CREATE TABLE practice_groups (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    name        text NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 200),
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    created_by  uuid REFERENCES nurses (id),
    updated_by  uuid REFERENCES nurses (id)
);

CREATE TABLE group_members (
    group_id   uuid NOT NULL REFERENCES practice_groups (id) ON DELETE CASCADE,
    nurse_id   uuid NOT NULL REFERENCES nurses (id) ON DELETE CASCADE,
    joined_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (group_id, nurse_id)
);
CREATE INDEX group_members_nurse ON group_members (nurse_id);

-- Who did what to which record, and when. Never holds field values.
-- No foreign keys: entries must outlive the records they describe.
CREATE TABLE audit_log (
    id              bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    occurred_at     timestamptz NOT NULL DEFAULT now(),
    actor_nurse_id  uuid NOT NULL,
    action          text NOT NULL,
    entity_type     text NOT NULL,
    entity_id       uuid NOT NULL,
    request_id      uuid NOT NULL
);
CREATE INDEX audit_log_entity ON audit_log (entity_type, entity_id, occurred_at);
CREATE INDEX audit_log_actor ON audit_log (actor_nurse_id, occurred_at);

CREATE FUNCTION reject_audit_change() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'audit_log is append-only';
END;
$$;

CREATE TRIGGER audit_log_append_only
    BEFORE UPDATE OR DELETE OR TRUNCATE ON audit_log
    FOR EACH STATEMENT EXECUTE FUNCTION reject_audit_change();
