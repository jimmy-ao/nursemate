-- A nurse can delete their account. The care record must stay complete and
-- attributed (dossier de soins), so the row stays with its id, but every
-- personal field is cleared and the nurse can no longer sign in.
ALTER TABLE nurses ADD COLUMN deleted_at timestamptz;

-- A deleted nurse keeps no personal data.
ALTER TABLE nurses ADD CONSTRAINT nurse_deleted_is_anonymous CHECK (
    deleted_at IS NULL
    OR (phone_number IS NULL AND street IS NULL AND postal_code IS NULL
        AND city IS NULL AND country IS NULL AND email LIKE '%@deleted.invalid')
);
