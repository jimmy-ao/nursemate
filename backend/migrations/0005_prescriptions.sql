-- Prescriptions: nurses give care on a medical prescription, so a treatment
-- can be traced to the prescription it comes from. Photos of the pages live
-- in the private prescriptions bucket; only their keys are stored here.
CREATE TABLE prescriptions (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    patient_id       uuid NOT NULL REFERENCES patients (id),
    prescriber_name  text NOT NULL CHECK (length(trim(prescriber_name)) BETWEEN 1 AND 200),
    prescribed_on    date NOT NULL,
    valid_until      date,
    notes            text CHECK (notes IS NULL OR length(notes) <= 2000),
    created_at       timestamptz NOT NULL DEFAULT now(),
    created_by       uuid NOT NULL REFERENCES nurses (id),
    CHECK (valid_until IS NULL OR valid_until >= prescribed_on)
);
CREATE INDEX prescriptions_patient ON prescriptions (patient_id, prescribed_on DESC);

CREATE TABLE prescription_pages (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    prescription_id  uuid NOT NULL REFERENCES prescriptions (id),
    -- Copied from the prescription, for access checks and history.
    patient_id       uuid NOT NULL REFERENCES patients (id),
    -- Made of ids only, never of names.
    object_key       text NOT NULL UNIQUE,
    content_type     text NOT NULL CHECK (content_type IN ('image/jpeg', 'image/heic')),
    -- Filled once the API has checked the uploaded photo.
    size_bytes       integer CHECK (size_bytes BETWEEN 1 AND 10485760),
    sha256           text CHECK (sha256 ~ '^[0-9a-f]{64}$'),
    uploaded_at      timestamptz,
    created_at       timestamptz NOT NULL DEFAULT now(),
    created_by       uuid NOT NULL REFERENCES nurses (id),
    CHECK ((uploaded_at IS NULL) = (size_bytes IS NULL) AND (uploaded_at IS NULL) = (sha256 IS NULL))
);
CREATE INDEX prescription_pages_prescription ON prescription_pages (prescription_id, created_at);

ALTER TABLE treatments ADD COLUMN prescription_id uuid REFERENCES prescriptions (id);

-- A page and a treatment must belong to their prescription's patient.
CREATE FUNCTION check_prescription_patient() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.prescription_id IS NOT NULL AND NOT EXISTS (
        SELECT 1 FROM prescriptions WHERE id = NEW.prescription_id AND patient_id = NEW.patient_id) THEN
        RAISE EXCEPTION 'prescription is for another patient'
            USING ERRCODE = 'check_violation', CONSTRAINT = 'prescription_patient';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER prescription_pages_check BEFORE INSERT OR UPDATE ON prescription_pages
    FOR EACH ROW EXECUTE FUNCTION check_prescription_patient();
CREATE TRIGGER treatments_prescription_check BEFORE INSERT OR UPDATE ON treatments
    FOR EACH ROW EXECUTE FUNCTION check_prescription_patient();

CREATE TRIGGER prescriptions_history AFTER UPDATE OR DELETE ON prescriptions
    FOR EACH ROW EXECUTE FUNCTION keep_previous_version();
CREATE TRIGGER prescription_pages_history AFTER UPDATE OR DELETE ON prescription_pages
    FOR EACH ROW EXECUTE FUNCTION keep_previous_version();
