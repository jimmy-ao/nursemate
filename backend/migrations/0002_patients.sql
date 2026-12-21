-- Patients, their health information, and the history of every change to them.

CREATE TABLE patients (
    id                    uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    group_id              uuid NOT NULL REFERENCES practice_groups (id),
    first_name            text NOT NULL CHECK (length(trim(first_name)) BETWEEN 1 AND 100),
    last_name             text NOT NULL CHECK (length(trim(last_name)) BETWEEN 1 AND 100),
    birth_date            date NOT NULL,
    street                text NOT NULL,
    postal_code           text NOT NULL,
    city                  text NOT NULL,
    country               text NOT NULL,
    access_notes          text,
    general_practitioner  jsonb,
    emergency_contact     jsonb,
    health_notes          text,
    archived_at           timestamptz,
    -- Raised on each change, so two nurses cannot overwrite each other unnoticed.
    version               integer NOT NULL DEFAULT 1,
    created_at            timestamptz NOT NULL DEFAULT now(),
    updated_at            timestamptz NOT NULL DEFAULT now(),
    created_by            uuid NOT NULL REFERENCES nurses (id),
    updated_by            uuid NOT NULL REFERENCES nurses (id)
);
CREATE INDEX patients_group ON patients (group_id, last_name, first_name);

-- One allergy, condition or medication. The API checks the shape of `details`.
CREATE TABLE health_items (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    patient_id  uuid NOT NULL REFERENCES patients (id) ON DELETE CASCADE,
    kind        text NOT NULL CHECK (kind IN ('allergy', 'condition', 'medication')),
    details     jsonb NOT NULL CHECK (jsonb_typeof(details) = 'object'),
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    created_by  uuid NOT NULL REFERENCES nurses (id),
    updated_by  uuid NOT NULL REFERENCES nurses (id)
);
CREATE INDEX health_items_patient ON health_items (patient_id, kind, created_at);

-- The care record must stay complete, so each change keeps the earlier version.
-- Filled by triggers: no code path can change a record without leaving a trace.
CREATE TABLE record_history (
    id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    replaced_at  timestamptz NOT NULL DEFAULT now(),
    table_name   text NOT NULL,
    record_id    uuid NOT NULL,
    patient_id   uuid NOT NULL,
    operation    text NOT NULL,
    previous     jsonb NOT NULL
);
CREATE INDEX record_history_patient ON record_history (patient_id, replaced_at);

CREATE FUNCTION keep_previous_version() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    previous jsonb := to_jsonb(OLD);
BEGIN
    INSERT INTO record_history (table_name, record_id, patient_id, operation, previous)
    VALUES (TG_TABLE_NAME, OLD.id, COALESCE(previous ->> 'patient_id', previous ->> 'id')::uuid,
            TG_OP, previous);
    RETURN NULL;
END;
$$;

CREATE TRIGGER patients_history AFTER UPDATE OR DELETE ON patients
    FOR EACH ROW EXECUTE FUNCTION keep_previous_version();
CREATE TRIGGER health_items_history AFTER UPDATE OR DELETE ON health_items
    FOR EACH ROW EXECUTE FUNCTION keep_previous_version();

-- Answers "who opened or changed this patient's record?" with one lookup.
ALTER TABLE audit_log ADD COLUMN patient_id uuid;
CREATE INDEX audit_log_patient ON audit_log (patient_id, occurred_at);

CREATE FUNCTION reject_history_change() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'record_history is append-only';
END;
$$;

CREATE TRIGGER record_history_append_only
    BEFORE UPDATE OR DELETE OR TRUNCATE ON record_history
    FOR EACH STATEMENT EXECUTE FUNCTION reject_history_change();
