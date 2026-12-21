-- Nurses bring a colleague into their practice with a one-time code. Joining
-- gives access to the practice's patients, so only a hash of the code is
-- kept, it expires after 48 hours and works once.
CREATE TABLE practice_invites (
    id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    group_id     uuid NOT NULL REFERENCES practice_groups (id),
    code_sha256  bytea NOT NULL UNIQUE,
    created_by   uuid NOT NULL REFERENCES nurses (id),
    created_at   timestamptz NOT NULL DEFAULT now(),
    expires_at   timestamptz NOT NULL,
    used_at      timestamptz,
    used_by      uuid REFERENCES nurses (id),
    CHECK (expires_at > created_at),
    CHECK ((used_at IS NULL) = (used_by IS NULL))
);

CREATE INDEX practice_invites_active ON practice_invites (group_id) WHERE used_at IS NULL;

-- Wrong codes, to slow down guessing.
CREATE TABLE join_failures (
    id         bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    nurse_id   uuid NOT NULL REFERENCES nurses (id) ON DELETE CASCADE,
    failed_at  timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX join_failures_recent ON join_failures (nurse_id, failed_at);
