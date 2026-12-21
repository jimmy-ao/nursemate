-- Notes nurses of a practice leave each other on a patient. Part of the care
-- record: never edited or deleted. A correction is a new note that names the
-- note it corrects.
CREATE TABLE handover_notes (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    patient_id       uuid NOT NULL REFERENCES patients (id),
    care_id          uuid REFERENCES cares (id),
    corrects_id      uuid UNIQUE REFERENCES handover_notes (id),
    author_nurse_id  uuid NOT NULL REFERENCES nurses (id),
    written_at       timestamptz NOT NULL DEFAULT now(),
    done             text NOT NULL CHECK (length(trim(done)) BETWEEN 1 AND 5000),
    to_watch         text CHECK (to_watch IS NULL OR length(trim(to_watch)) BETWEEN 1 AND 5000),
    priority         text NOT NULL DEFAULT 'normal' CHECK (priority IN ('normal', 'important'))
);
CREATE INDEX handover_notes_patient ON handover_notes (patient_id, written_at DESC);

-- Who has read which note. A read is recorded once and never removed.
CREATE TABLE handover_reads (
    note_id   uuid NOT NULL REFERENCES handover_notes (id),
    nurse_id  uuid NOT NULL REFERENCES nurses (id),
    read_at   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (note_id, nurse_id)
);
CREATE INDEX handover_reads_nurse ON handover_reads (nurse_id);

-- A note's care and the note it corrects must be about the same patient.
CREATE FUNCTION check_handover_note() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.care_id IS NOT NULL AND NOT EXISTS (
        SELECT 1 FROM cares WHERE id = NEW.care_id AND patient_id = NEW.patient_id) THEN
        RAISE EXCEPTION 'care is for another patient'
            USING ERRCODE = 'check_violation', CONSTRAINT = 'handover_care_patient';
    END IF;
    IF NEW.corrects_id IS NOT NULL AND NOT EXISTS (
        SELECT 1 FROM handover_notes WHERE id = NEW.corrects_id AND patient_id = NEW.patient_id) THEN
        RAISE EXCEPTION 'corrected note is for another patient'
            USING ERRCODE = 'check_violation', CONSTRAINT = 'handover_corrects_patient';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER handover_notes_check BEFORE INSERT ON handover_notes
    FOR EACH ROW EXECUTE FUNCTION check_handover_note();

CREATE FUNCTION reject_handover_change() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION '% is append-only', TG_TABLE_NAME;
END;
$$;

CREATE TRIGGER handover_notes_append_only BEFORE UPDATE OR DELETE ON handover_notes
    FOR EACH ROW EXECUTE FUNCTION reject_handover_change();
CREATE TRIGGER handover_reads_append_only BEFORE UPDATE OR DELETE ON handover_reads
    FOR EACH ROW EXECUTE FUNCTION reject_handover_change();
