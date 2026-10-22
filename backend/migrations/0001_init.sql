-- PaperTrail initial schema.
-- Money is stored as NUMERIC and handled with rust_decimal in the application.

CREATE TABLE users (
    id UUID PRIMARY KEY,
    email TEXT NOT NULL,
    password_hash TEXT NOT NULL,
    display_name TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT users_email_lowercase CHECK (email = lower(email)),
    CONSTRAINT users_display_name_len CHECK (char_length(display_name) BETWEEN 1 AND 120)
);
CREATE UNIQUE INDEX users_email_unique ON users (email);

CREATE TABLE sessions (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL UNIQUE,
    user_agent TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_seen_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX sessions_user_idx ON sessions (user_id);
CREATE INDEX sessions_expires_idx ON sessions (expires_at);

CREATE TABLE password_reset_tokens (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ
);
CREATE INDEX password_reset_user_idx ON password_reset_tokens (user_id);

CREATE TABLE workspaces (
    id UUID PRIMARY KEY,
    name TEXT NOT NULL,
    owner_id UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    is_demo BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT workspaces_name_len CHECK (char_length(name) BETWEEN 1 AND 120)
);

CREATE TABLE workspace_members (
    workspace_id UUID NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role TEXT NOT NULL CHECK (role IN ('owner', 'admin', 'member', 'reviewer')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (workspace_id, user_id)
);
CREATE INDEX workspace_members_user_idx ON workspace_members (user_id);

CREATE TABLE workspace_settings (
    workspace_id UUID PRIMARY KEY REFERENCES workspaces(id) ON DELETE CASCADE,
    default_currency TEXT NOT NULL DEFAULT 'USD',
    locale TEXT NOT NULL DEFAULT 'en-US',
    review_confidence_threshold NUMERIC(4,3) NOT NULL DEFAULT 0.650
        CHECK (review_confidence_threshold >= 0 AND review_confidence_threshold <= 1),
    rounding_tolerance NUMERIC(10,4) NOT NULL DEFAULT 0.0200
        CHECK (rounding_tolerance >= 0 AND rounding_tolerance <= 100),
    suspicious_future_days INTEGER NOT NULL DEFAULT 7
        CHECK (suspicious_future_days BETWEEN 0 AND 3650),
    enabled_document_types TEXT[] NOT NULL DEFAULT ARRAY[
        'supplier_invoice', 'sales_invoice', 'receipt', 'purchase_order',
        'credit_note', 'other', 'unknown'
    ],
    duplicate_detection_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    duplicate_min_score INTEGER NOT NULL DEFAULT 50
        CHECK (duplicate_min_score BETWEEN 1 AND 100),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT workspace_settings_currency CHECK (default_currency ~ '^[A-Z]{3}$')
);

CREATE TABLE documents (
    id UUID PRIMARY KEY,
    workspace_id UUID NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    uploaded_by UUID REFERENCES users(id) ON DELETE SET NULL,
    original_filename TEXT NOT NULL,
    storage_path TEXT NOT NULL,
    mime_type TEXT NOT NULL,
    file_size_bytes BIGINT NOT NULL CHECK (file_size_bytes > 0),
    sha256 TEXT NOT NULL,
    document_type TEXT NOT NULL DEFAULT 'unknown'
        CHECK (document_type IN ('supplier_invoice', 'sales_invoice', 'receipt', 'purchase_order', 'credit_note', 'other', 'unknown')),
    vendor_name TEXT,
    document_number TEXT,
    document_date DATE,
    due_date DATE,
    currency TEXT,
    subtotal NUMERIC(18,4),
    tax_amount NUMERIC(18,4),
    total_amount NUMERIC(18,4),
    purchase_order_number TEXT,
    payment_terms TEXT,
    processing_status TEXT NOT NULL DEFAULT 'uploaded'
        CHECK (processing_status IN ('uploaded', 'queued', 'extracting', 'validating', 'review_required', 'completed', 'failed')),
    review_status TEXT NOT NULL DEFAULT 'not_reviewed'
        CHECK (review_status IN ('not_reviewed', 'in_review', 'approved', 'rejected')),
    validation_status TEXT NOT NULL DEFAULT 'not_validated'
        CHECK (validation_status IN ('not_validated', 'valid', 'warnings', 'invalid')),
    extracted_data JSONB,
    schema_version INTEGER NOT NULL DEFAULT 1,
    provider TEXT,
    provider_model TEXT,
    processing_error TEXT,
    approved_by UUID REFERENCES users(id) ON DELETE SET NULL,
    approved_at TIMESTAMPTZ,
    rejection_reason TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    processed_at TIMESTAMPTZ
);
CREATE INDEX documents_workspace_created_idx ON documents (workspace_id, created_at DESC, id DESC);
CREATE INDEX documents_workspace_processing_idx ON documents (workspace_id, processing_status);
CREATE INDEX documents_workspace_review_idx ON documents (workspace_id, review_status);
CREATE INDEX documents_workspace_sha_idx ON documents (workspace_id, sha256);
CREATE INDEX documents_workspace_vendor_idx ON documents (workspace_id, lower(vendor_name));
CREATE INDEX documents_workspace_number_idx ON documents (workspace_id, lower(document_number));
CREATE INDEX documents_workspace_date_idx ON documents (workspace_id, document_date DESC);

CREATE TABLE document_line_items (
    id UUID PRIMARY KEY,
    document_id UUID NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    description TEXT NOT NULL,
    quantity NUMERIC(18,4),
    unit_price NUMERIC(18,4),
    tax_rate NUMERIC(9,4),
    line_total NUMERIC(18,4),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (document_id, position)
);

CREATE TABLE extraction_runs (
    id UUID PRIMARY KEY,
    document_id UUID NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    provider TEXT NOT NULL,
    model_name TEXT,
    status TEXT NOT NULL CHECK (status IN ('running', 'succeeded', 'failed')),
    attempt_number INTEGER NOT NULL,
    started_at TIMESTAMPTZ NOT NULL,
    completed_at TIMESTAMPTZ,
    processing_duration_ms BIGINT,
    safe_error_message TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX extraction_runs_document_idx ON extraction_runs (document_id, started_at DESC);

CREATE TABLE document_fields (
    id UUID PRIMARY KEY,
    document_id UUID NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    field_key TEXT NOT NULL,
    original_value TEXT,
    current_value TEXT,
    confidence DOUBLE PRECISION,
    confidence_basis TEXT NOT NULL DEFAULT 'unavailable'
        CHECK (confidence_basis IN ('provider_reported', 'heuristic', 'unavailable')),
    source_page INTEGER,
    evidence TEXT,
    validation_status TEXT NOT NULL DEFAULT 'pending'
        CHECK (validation_status IN ('pending', 'valid', 'warning', 'error', 'critical')),
    validation_messages JSONB NOT NULL DEFAULT '[]'::jsonb,
    human_modified BOOLEAN NOT NULL DEFAULT FALSE,
    modified_by UUID REFERENCES users(id) ON DELETE SET NULL,
    modified_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (document_id, field_key)
);
CREATE INDEX document_fields_document_idx ON document_fields (document_id);

CREATE TABLE validation_results (
    id UUID PRIMARY KEY,
    document_id UUID NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    rule_id TEXT NOT NULL,
    field_key TEXT,
    severity TEXT NOT NULL CHECK (severity IN ('info', 'warning', 'error', 'critical')),
    status TEXT NOT NULL CHECK (status IN ('passed', 'failed', 'waived')),
    message TEXT NOT NULL,
    expected_value TEXT,
    actual_value TEXT,
    suggestion TEXT,
    rule_version TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX validation_results_document_idx ON validation_results (document_id, severity);

CREATE TABLE duplicate_candidates (
    id UUID PRIMARY KEY,
    workspace_id UUID NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    document_id UUID NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    candidate_document_id UUID NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    match_score INTEGER NOT NULL CHECK (match_score BETWEEN 0 AND 100),
    match_reasons JSONB NOT NULL DEFAULT '[]'::jsonb,
    status TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'confirmed', 'not_duplicate', 'deferred')),
    resolved_by UUID REFERENCES users(id) ON DELETE SET NULL,
    resolved_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT duplicate_distinct_documents CHECK (document_id <> candidate_document_id),
    UNIQUE (document_id, candidate_document_id)
);
CREATE INDEX duplicate_candidates_workspace_idx ON duplicate_candidates (workspace_id, status);

CREATE TABLE exports (
    id UUID PRIMARY KEY,
    workspace_id UUID NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    requested_by UUID REFERENCES users(id) ON DELETE SET NULL,
    format TEXT NOT NULL DEFAULT 'csv' CHECK (format IN ('csv')),
    filter_metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
    status TEXT NOT NULL DEFAULT 'queued'
        CHECK (status IN ('queued', 'processing', 'completed', 'failed')),
    row_count INTEGER,
    storage_path TEXT,
    error_message TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    completed_at TIMESTAMPTZ
);
CREATE INDEX exports_workspace_idx ON exports (workspace_id, created_at DESC);

CREATE TABLE processing_jobs (
    id UUID PRIMARY KEY,
    workspace_id UUID NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    document_id UUID REFERENCES documents(id) ON DELETE CASCADE,
    export_id UUID REFERENCES exports(id) ON DELETE CASCADE,
    job_type TEXT NOT NULL CHECK (job_type IN ('process_document', 'generate_export')),
    status TEXT NOT NULL DEFAULT 'queued'
        CHECK (status IN ('queued', 'running', 'succeeded', 'failed')),
    attempt_count INTEGER NOT NULL DEFAULT 0,
    max_attempts INTEGER NOT NULL DEFAULT 3,
    available_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    locked_at TIMESTAMPTZ,
    locked_by TEXT,
    lease_expires_at TIMESTAMPTZ,
    last_error TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    completed_at TIMESTAMPTZ,
    CONSTRAINT job_target_present CHECK (
        (job_type = 'process_document' AND document_id IS NOT NULL AND export_id IS NULL)
        OR (job_type = 'generate_export' AND export_id IS NOT NULL AND document_id IS NULL)
    )
);
CREATE INDEX processing_jobs_claim_idx ON processing_jobs (status, available_at);
CREATE INDEX processing_jobs_workspace_idx ON processing_jobs (workspace_id, created_at DESC);
CREATE INDEX processing_jobs_document_idx ON processing_jobs (document_id);
CREATE UNIQUE INDEX processing_jobs_one_active_process
    ON processing_jobs (document_id)
    WHERE status IN ('queued', 'running') AND job_type = 'process_document';
CREATE UNIQUE INDEX processing_jobs_one_active_export
    ON processing_jobs (export_id)
    WHERE status IN ('queued', 'running') AND job_type = 'generate_export';

CREATE TABLE audit_events (
    id UUID PRIMARY KEY,
    workspace_id UUID NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    actor_id UUID REFERENCES users(id) ON DELETE SET NULL,
    entity_type TEXT NOT NULL,
    entity_id UUID,
    action TEXT NOT NULL,
    metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX audit_events_workspace_created_idx ON audit_events (workspace_id, created_at DESC);
CREATE INDEX audit_events_entity_idx ON audit_events (entity_type, entity_id);

-- Audit records are append-only at the database level.
CREATE OR REPLACE FUNCTION reject_audit_mutation() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'audit_events are append-only';
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER audit_events_immutable
    BEFORE UPDATE OR DELETE ON audit_events
    FOR EACH ROW EXECUTE FUNCTION reject_audit_mutation();
