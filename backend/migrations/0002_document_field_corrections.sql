-- Correction history. Every accepted human correction writes one row per
-- field so a later extraction run cannot erase what changed or why.
--
-- Rows are append-only from the application's point of view: the trigger below
-- rejects UPDATE. They are removed only by the document's own ON DELETE
-- CASCADE when the document itself is deleted.

CREATE TABLE document_field_corrections (
    id UUID PRIMARY KEY,
    document_id UUID NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    field_key TEXT NOT NULL,
    previous_value TEXT,
    new_value TEXT,
    note TEXT NOT NULL,
    actor_id UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT document_field_corrections_note_present CHECK (btrim(note) <> '')
);

CREATE INDEX document_field_corrections_document_idx
    ON document_field_corrections (document_id, created_at DESC);

CREATE OR REPLACE FUNCTION reject_field_correction_update() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'document_field_corrections rows are append-only';
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER document_field_corrections_immutable
    BEFORE UPDATE ON document_field_corrections
    FOR EACH ROW EXECUTE FUNCTION reject_field_correction_update();
