export type WorkspaceRole = "owner" | "admin" | "member" | "reviewer";

export interface User {
  id: string;
  email: string;
  display_name: string;
}

export interface Membership {
  workspace_id: string;
  workspace_name: string;
  role: WorkspaceRole;
  is_demo: boolean;
}

export interface MeResponse {
  user: User;
  memberships: Membership[];
  active_workspace_id: string | null;
}

export interface DocumentListItem {
  id: string;
  filename: string;
  document_type: string;
  document_type_label: string;
  vendor_name: string | null;
  document_number: string | null;
  document_date: string | null;
  due_date: string | null;
  currency: string | null;
  total_amount: string | null;
  processing_status: string;
  processing_status_label: string;
  review_status: string;
  review_status_label: string;
  validation_status: string;
  validation_status_label: string;
  created_at: string;
  approved_at: string | null;
  issue_count: number;
  critical_count: number;
  duplicate_count: number;
  uploaded_by_name: string | null;
}

export interface DocumentRecord {
  id: string;
  workspace_id: string;
  filename: string;
  mime_type: string;
  file_size_bytes: number;
  sha256: string;
  document_type: string;
  document_type_label: string;
  vendor_name: string | null;
  document_number: string | null;
  document_date: string | null;
  due_date: string | null;
  currency: string | null;
  subtotal: string | null;
  tax_amount: string | null;
  total_amount: string | null;
  purchase_order_number: string | null;
  payment_terms: string | null;
  processing_status: string;
  processing_status_label: string;
  review_status: string;
  review_status_label: string;
  validation_status: string;
  validation_status_label: string;
  provider: string | null;
  provider_model: string | null;
  processing_error: string | null;
  approved_at: string | null;
  rejection_reason: string | null;
  created_at: string;
  updated_at: string;
  processed_at: string | null;
}

export interface FieldRecord {
  id: string;
  field_key: string;
  original_value: string | null;
  current_value: string | null;
  confidence: number | null;
  confidence_basis: string;
  source_page: number | null;
  evidence: string | null;
  validation_status: string;
  validation_messages: string[];
  human_modified: boolean;
  modified_at: string | null;
}

export interface LineItem {
  id: string;
  position: number;
  description: string;
  quantity: string | null;
  unit_price: string | null;
  tax_rate: string | null;
  line_total: string | null;
}

export interface ValidationRecord {
  id: string;
  rule_id: string;
  field_key: string | null;
  severity: "critical" | "error" | "warning" | "info";
  severity_label: string;
  status: "passed" | "failed" | "waived";
  message: string;
  expected_value: string | null;
  actual_value: string | null;
  suggestion: string | null;
  rule_version: string;
  created_at: string;
}

export interface ExtractionRun {
  id: string;
  provider: string;
  model_name: string | null;
  status: string;
  attempt_number: number;
  started_at: string;
  completed_at: string | null;
  processing_duration_ms: number | null;
  safe_error_message: string | null;
}

export interface DuplicateLink {
  id: string;
  other_document_id: string;
  other_filename: string;
  other_vendor: string | null;
  other_number: string | null;
  other_total: string | null;
  other_currency: string | null;
  other_date: string | null;
  score: number;
  reasons: string[];
  status: string;
  created_at: string;
}

export interface AuditEvent {
  id: string;
  actor_id: string | null;
  actor_name: string | null;
  entity_type: string;
  entity_id: string | null;
  action: string;
  metadata: Record<string, unknown>;
  created_at: string;
}

export interface DocumentDetail {
  document: DocumentRecord;
  fields: FieldRecord[];
  line_items: LineItem[];
  validations: ValidationRecord[];
  extraction_runs: ExtractionRun[];
  duplicates: DuplicateLink[];
  activity: AuditEvent[];
  file_url: string;
  file_url_expires_at: string;
  approval_blockers: string[];
  can_approve: boolean;
  can_override: boolean;
  next_review_id: string | null;
}

export interface PaginatedDocuments {
  items: DocumentListItem[];
  total: number;
  page: number;
  page_size: number;
  total_pages: number;
}

export interface ReviewQueue {
  items: DocumentListItem[];
  total: number;
  pending: number;
  in_review: number;
  failed: number;
}

export interface DuplicateSide {
  id: string;
  filename: string;
  vendor_name: string | null;
  document_number: string | null;
  total_amount: string | null;
  currency: string | null;
  document_date: string | null;
  processing_status: string;
  review_status: string;
}

export interface DuplicateCandidate {
  id: string;
  document: DuplicateSide;
  candidate: DuplicateSide;
  match_score: number;
  match_reasons: string[];
  status: "pending" | "confirmed" | "not_duplicate" | "deferred";
  resolved_at: string | null;
  created_at: string;
}

export interface ExportRecord {
  id: string;
  format: string;
  filter_metadata: {
    approved_only?: boolean;
    document_ids?: string[];
    document_type?: string | null;
    from?: string | null;
    processing?: string[] | null;
    review?: string[] | null;
    search?: string | null;
    to?: string | null;
    validation?: string | null;
  };
  status: "queued" | "processing" | "completed" | "failed";
  row_count: number | null;
  error_message: string | null;
  created_at: string;
  completed_at: string | null;
  requested_by_name: string | null;
}

export interface ActivityResponse {
  items: AuditEvent[];
  limit: number;
  offset: number;
}

export interface DashboardMetrics {
  total_documents: number;
  processed_documents: number;
  pending_review: number;
  failed_processing: number;
  approved_documents: number;
  active_processing: number;
  pending_duplicates: number;
  avg_processing_ms: number | null;
}

export interface TrendPoint {
  date: string;
  uploaded: number;
  approved: number;
}

export interface StatusCount {
  status: string;
  label: string;
  count: number;
}

export interface DashboardResponse {
  is_demo: boolean;
  days: number;
  metrics: DashboardMetrics;
  trend: TrendPoint[];
  status_distribution: StatusCount[];
  recent_documents: DocumentListItem[];
  recent_activity: AuditEvent[];
  generated_at: string;
}

export interface ProviderStatus {
  configured: boolean;
  label: string;
  model: string | null;
  mode: "deterministic" | "ai" | string;
  note: string;
}

export interface WorkspaceSettings {
  workspace_id: string;
  workspace_name: string;
  is_demo: boolean;
  role: WorkspaceRole;
  default_currency: string;
  locale: string;
  review_confidence_threshold: number;
  rounding_tolerance: string;
  suspicious_future_days: number;
  enabled_document_types: string[];
  duplicate_detection_enabled: boolean;
  duplicate_min_score: number;
  provider: ProviderStatus;
  storage_backend: string;
  document_types: { value: string; label: string }[];
}

export interface Member {
  user_id: string;
  email: string;
  display_name: string;
  role: WorkspaceRole;
  joined_at: string;
  documents_uploaded: number;
}

export interface UploadResult {
  filename: string;
  document_id: string | null;
  status: string;
  error: string | null;
}

export interface UploadResponse {
  results: UploadResult[];
}

export interface ApiErrorBody {
  error?: {
    code?: string;
    message?: string;
    details?: { field: string; message: string }[];
  };
}
