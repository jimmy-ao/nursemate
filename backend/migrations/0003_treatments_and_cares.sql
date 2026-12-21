-- Treatments a patient receives, and the cares that carry them out.

-- Treatments are dated in the practice's own time zone.
ALTER TABLE practice_groups ADD COLUMN time_zone text NOT NULL DEFAULT 'Europe/Paris';

CREATE TABLE treatments (
    id                uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    patient_id        uuid NOT NULL REFERENCES patients (id),
    type              text NOT NULL
        CHECK (type IN ('injection', 'dressing', 'medication', 'vitals_check', 'other')),
    action            text NOT NULL CHECK (length(trim(action)) BETWEEN 1 AND 2000),
    duration_minutes  integer NOT NULL CHECK (duration_minutes BETWEEN 1 AND 1440),
    start_date        date NOT NULL,
    end_date          date,
    -- How often care happens, used by the app to propose cares:
    -- {"times": ["08:00", "19:00"], "every_days": 1}
    recurrence        jsonb CHECK (recurrence IS NULL OR jsonb_typeof(recurrence) = 'object'),
    version           integer NOT NULL DEFAULT 1,
    created_at        timestamptz NOT NULL DEFAULT now(),
    updated_at        timestamptz NOT NULL DEFAULT now(),
    created_by        uuid NOT NULL REFERENCES nurses (id),
    updated_by        uuid NOT NULL REFERENCES nurses (id),
    CHECK (end_date IS NULL OR end_date >= start_date)
);
CREATE INDEX treatments_patient ON treatments (patient_id, start_date);

CREATE TABLE cares (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    treatment_id   uuid NOT NULL REFERENCES treatments (id),
    -- Copied from the treatment, so calendars and access checks need no join.
    patient_id     uuid NOT NULL REFERENCES patients (id),
    nurse_id       uuid NOT NULL REFERENCES nurses (id),
    starts_at      timestamptz NOT NULL,
    ends_at        timestamptz NOT NULL,
    status         text NOT NULL DEFAULT 'planned'
        CHECK (status IN ('planned', 'done', 'missed', 'cancelled')),
    done_at        timestamptz,
    note           text CHECK (note IS NULL OR length(note) <= 5000),
    version        integer NOT NULL DEFAULT 1,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    created_by     uuid NOT NULL REFERENCES nurses (id),
    updated_by     uuid NOT NULL REFERENCES nurses (id),
    CHECK (ends_at > starts_at),
    CHECK (ends_at - starts_at <= interval '31 days'),
    CHECK ((status = 'done') = (done_at IS NOT NULL))
);
CREATE INDEX cares_nurse_time ON cares (nurse_id, starts_at);
CREATE INDEX cares_patient_time ON cares (patient_id, starts_at);
CREATE INDEX cares_treatment ON cares (treatment_id, starts_at);

-- A care must belong to its treatment's patient, fall within the treatment's
-- dates and be given by a nurse of the patient's group, whoever writes it.
CREATE FUNCTION check_care() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    treatment  treatments%ROWTYPE;
    zone       text;
    care_group uuid;
BEGIN
    SELECT * INTO treatment FROM treatments WHERE id = NEW.treatment_id;
    SELECT p.group_id, g.time_zone INTO care_group, zone
    FROM patients p JOIN practice_groups g ON g.id = p.group_id
    WHERE p.id = treatment.patient_id;
    IF NEW.patient_id <> treatment.patient_id THEN
        RAISE EXCEPTION 'care and treatment are for different patients'
            USING ERRCODE = 'check_violation', CONSTRAINT = 'care_patient';
    END IF;
    IF (NEW.starts_at AT TIME ZONE zone)::date < treatment.start_date
       OR (NEW.ends_at AT TIME ZONE zone)::date > COALESCE(treatment.end_date, 'infinity'::date) THEN
        RAISE EXCEPTION 'care outside its treatment dates'
            USING ERRCODE = 'check_violation', CONSTRAINT = 'care_within_treatment';
    END IF;
    IF NOT EXISTS (SELECT 1 FROM group_members m
                   WHERE m.group_id = care_group AND m.nurse_id = NEW.nurse_id) THEN
        RAISE EXCEPTION 'nurse is not in the patient''s group'
            USING ERRCODE = 'check_violation', CONSTRAINT = 'care_nurse_in_group';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER cares_check BEFORE INSERT OR UPDATE ON cares
    FOR EACH ROW EXECUTE FUNCTION check_care();

CREATE TRIGGER treatments_history AFTER UPDATE OR DELETE ON treatments
    FOR EACH ROW EXECUTE FUNCTION keep_previous_version();
CREATE TRIGGER cares_history AFTER UPDATE OR DELETE ON cares
    FOR EACH ROW EXECUTE FUNCTION keep_previous_version();
