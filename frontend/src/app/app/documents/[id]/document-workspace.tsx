"use client";

import { useEffect, useMemo, useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import {
  AlertCircle,
  AlertTriangle,
  ArrowLeft,
  ArrowRight,
  BadgeCheck,
  Check,
  CheckCircle2,
  CircleSlash,
  Clock3,
  CopyCheck,
  Download,
  ExternalLink,
  FileText,
  History,
  Info,
  MoreHorizontal,
  Pencil,
  RefreshCw,
  RotateCcw,
  ShieldAlert,
  Trash2,
  UserRound,
  Wand2,
} from "lucide-react";
import { toast } from "sonner";
import { api, errorMessage } from "@/lib/api/client";
import type { AuditEvent, DocumentDetail, FieldRecord } from "@/lib/api/types";
import { fieldLabel, editableFields } from "@/lib/document-fields";
import {
  formatDate,
  formatDateTime,
  formatMoney,
  humanizeAction,
  relativeTime,
  shortId,
} from "@/lib/utils";
import { useSession } from "@/components/app/session-provider";
import {
  FileTypeIcon,
  ProcessingBadge,
  ReviewBadge,
  SeverityBadge,
  ValidationBadge,
} from "@/components/app/status-badges";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Alert, EmptyState } from "@/components/ui/primitives";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { cn } from "@/lib/utils";
import { ApproveDialog, FieldEditorDialog, RejectDialog } from "./document-dialogs";

export function DocumentWorkspace({ detail }: { detail: DocumentDetail }) {
  const router = useRouter();
  const session = useSession();
  const [tab, setTab] = useState("fields");
  const [editField, setEditField] = useState<FieldRecord | null>(null);
  const [approveOpen, setApproveOpen] = useState(false);
  const [rejectOpen, setRejectOpen] = useState(false);
  const [deleteOpen, setDeleteOpen] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [action, setAction] = useState<string | null>(null);

  const document = detail.document;
  const activeMembership =
    session.memberships.find((membership) => membership.workspace_id === session.active_workspace_id) ??
    session.memberships[0];
  const canManage =
    activeMembership?.role === "owner" ||
    activeMembership?.role === "admin" ||
    activeMembership?.role === "member";

  const fields = useMemo(
    () => detail.fields.filter((field) => field.field_key !== "line_items"),
    [detail.fields],
  );
  const failedValidations = detail.validations.filter((validation) => validation.status === "failed");
  const waivedValidations = detail.validations.filter((validation) => validation.status === "waived");
  const isApproved = document.review_status === "approved";
  const isRejected = document.review_status === "rejected";
  const isProcessing = ["queued", "uploaded", "extracting", "validating"].includes(
    document.processing_status,
  );
  const isFailed = document.processing_status === "failed";
  const canDecide = ["completed", "review_required"].includes(document.processing_status);

  useEffect(() => {
    if (!isProcessing) return;
    const timer = window.setInterval(() => router.refresh(), 5000);
    return () => window.clearInterval(timer);
  }, [isProcessing, router]);

  async function runAction(key: string, task: () => Promise<unknown>, message: string) {
    setAction(key);
    try {
      await task();
      toast.success(message);
      router.refresh();
    } catch (caught) {
      toast.error("Action failed", { description: errorMessage(caught) });
    } finally {
      setAction(null);
    }
  }

  async function deleteDocument() {
    setDeleting(true);
    try {
      await api.delete(`/api/v1/documents/${document.id}`);
      toast.success("Document deleted");
      router.push("/app/documents");
      router.refresh();
    } catch (caught) {
      toast.error("Could not delete document", { description: errorMessage(caught) });
      setDeleting(false);
    }
  }

  const isImage = document.mime_type.startsWith("image/");

  return (
    <div className="space-y-5">
      <div className="flex flex-col gap-4">
        <Link
          href="/app/documents"
          className="inline-flex w-fit items-center gap-1.5 text-[11px] text-muted transition-colors hover:text-ink"
        >
          <ArrowLeft className="size-3" /> Document library
        </Link>

        <div className="flex flex-col gap-4 xl:flex-row xl:items-start xl:justify-between">
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <ProcessBadges detail={detail} />
              <span className="text-[10px] text-muted">Received {relativeTime(document.created_at)}</span>
            </div>
            <div className="mt-2.5 flex items-start gap-3">
              <FileTypeIcon mime={document.mime_type} className="mt-1 size-9" />
              <div className="min-w-0">
                <h1 className="max-w-[720px] truncate font-display text-[clamp(1.5rem,2.6vw,2rem)] font-semibold leading-tight tracking-[-0.03em] text-ink">
                  {document.filename}
                </h1>
                <p className="mt-1 text-[12px] text-muted">
                  {document.vendor_name ?? "Vendor not extracted"}
                  {document.document_number ? ` · ${document.document_number}` : ""}
                  {document.total_amount
                    ? ` · ${formatMoney(document.total_amount, document.currency)}`
                    : ""}
                </p>
              </div>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            {detail.next_review_id ? (
              <Button asChild variant="ghost" size="sm">
                <Link href={`/app/documents/${detail.next_review_id}`}>
                  Next in queue <ArrowRight />
                </Link>
              </Button>
            ) : null}
            {isFailed ? (
              <Button
                variant="secondary"
                size="sm"
                loading={action === "retry"}
                onClick={() =>
                  runAction(
                    "retry",
                    () => api.post(`/api/v1/documents/${document.id}/retry`),
                    "Processing queued for retry",
                  )
                }
              >
                <RotateCcw /> Retry processing
              </Button>
            ) : null}
            {canDecide && !isApproved ? (
              <Button
                variant="secondary"
                size="sm"
                onClick={() => setRejectOpen(true)}
                disabled={!detail.can_approve && document.review_status !== "rejected"}
                title={!detail.can_approve ? "Your role cannot reject documents" : undefined}
              >
                Reject
              </Button>
            ) : null}
            {canDecide ? (
              <Button
                size="sm"
                onClick={() => setApproveOpen(true)}
                disabled={isApproved || !detail.can_approve}
                title={
                  !detail.can_approve
                    ? "Your role cannot approve documents"
                    : isApproved
                      ? "Already approved"
                      : undefined
                }
              >
                <BadgeCheck />
                {isApproved
                  ? "Approved"
                  : detail.approval_blockers.length > 0
                    ? "Override & approve"
                    : "Approve"}
              </Button>
            ) : null}
            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <Button variant="secondary" size="icon" aria-label="More actions">
                  <MoreHorizontal />
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end" className="w-56">
                <DropdownMenuItem asChild>
                  <a href={detail.file_url} target="_blank" rel="noreferrer">
                    <ExternalLink /> Open file in new tab
                  </a>
                </DropdownMenuItem>
                <DropdownMenuItem
                  onSelect={() =>
                    runAction(
                      "validate",
                      () => api.post(`/api/v1/documents/${document.id}/validate`),
                      "Validation re-run",
                    )
                  }
                  disabled={isProcessing || action === "validate"}
                >
                  <RefreshCw /> Re-run validation
                </DropdownMenuItem>
                <DropdownMenuItem
                  onSelect={() =>
                    runAction(
                      "retry",
                      () => api.post(`/api/v1/documents/${document.id}/retry`),
                      "Processing queued for retry",
                    )
                  }
                  disabled={!isFailed}
                >
                  <RotateCcw /> Retry processing
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuItem
                  onSelect={() => setDeleteOpen(true)}
                  className="text-danger"
                  disabled={!canManage}
                >
                  <Trash2 /> Delete document
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          </div>
        </div>
      </div>

      {isProcessing ? (
        <Alert tone="info" icon={<Clock3 />} title="Processing is still running">
          This page refreshes every five seconds. Extracted values appear when the worker completes.
        </Alert>
      ) : null}

      {isFailed ? (
        <Alert tone="danger" icon={<AlertCircle />} title="Processing failed">
          <p>{document.processing_error ?? "The worker did not produce a usable extraction."}</p>
          <p className="mt-1 text-[11px]">
            The stored file is intact. Retrying creates a new attempt and keeps the failed run in the
            history.
          </p>
        </Alert>
      ) : null}

      {isRejected && document.rejection_reason ? (
        <Alert tone="danger" icon={<CircleSlash />} title="Document rejected">
          {document.rejection_reason}
        </Alert>
      ) : null}

      {isApproved ? (
        <Alert tone="success" icon={<CheckCircle2 />} title="Approved">
          Approved {document.approved_at ? formatDateTime(document.approved_at) : ""}. The document is
          available to approved-only exports.
        </Alert>
      ) : null}

      {!isApproved && detail.approval_blockers.length > 0 ? (
        <Alert tone="warning" icon={<ShieldAlert />} title="Critical validation blocks approval">
          <ul className="mt-1 space-y-1">
            {detail.approval_blockers.map((blocker) => (
              <li key={blocker} className="font-mono text-[10.5px]">
                {blocker}
              </li>
            ))}
          </ul>
          <p className="mt-1.5 text-[11px]">
            Correct the field, or use an owner/admin override with a written reason.
          </p>
        </Alert>
      ) : null}

      <div className="grid gap-5 xl:grid-cols-[minmax(0,1.1fr)_minmax(380px,0.9fr)] xl:items-start">
        <div className="space-y-4 xl:sticky xl:top-20">
          <div className="overflow-hidden rounded-xl border border-line bg-[#fffdf8] shadow-soft">
            <div className="flex items-center justify-between border-b border-line/80 bg-surface px-3 py-2">
              <div className="flex items-center gap-2 text-[10.5px] text-muted">
                <FileText className="size-3.5" />
                <span className="max-w-[260px] truncate">{document.filename}</span>
              </div>
              <div className="flex items-center gap-1">
                <span className="mr-1 hidden text-[9.5px] text-muted sm:inline">
                  {(document.file_size_bytes / 1024).toFixed(0)} KB
                </span>
                <Button asChild variant="ghost" size="icon-sm" aria-label="Open file in a new tab">
                  <a href={detail.file_url} target="_blank" rel="noreferrer">
                    <ExternalLink className="size-3.5" />
                  </a>
                </Button>
              </div>
            </div>
            <div className="h-[54vh] min-h-[360px] p-2 sm:h-[62vh] xl:h-[calc(100vh-16rem)] xl:min-h-[520px]">
              {isImage ? (
                // eslint-disable-next-line @next/next/no-img-element
                <img
                  src={detail.file_url}
                  alt={`Scanned document ${document.filename}`}
                  className="mx-auto h-full max-w-full rounded-sm bg-white object-contain shadow-sm"
                />
              ) : (
                <iframe
                  src={detail.file_url}
                  title={`Preview of ${document.filename}`}
                  className="h-full w-full rounded-sm border-0 bg-white shadow-sm"
                />
              )}
            </div>
            <div className="flex items-center justify-between border-t border-line/80 bg-surface px-3 py-2 text-[9.5px] text-muted">
              <span>Private preview · signed link expires in minutes</span>
              <a href={detail.file_url} target="_blank" rel="noreferrer" className="inline-flex items-center gap-1 text-pine hover:underline">
                <Download className="size-3" /> Open original
              </a>
            </div>
          </div>

          <DocumentFacts detail={detail} />
        </div>

        <Card className="overflow-hidden">
          <div className="flex items-center justify-between border-b border-line px-4 py-2.5">
            <div className="flex items-center gap-2">
              <Tabs value={tab} onValueChange={setTab}>
                <TabsList>
                  <TabsTrigger value="fields">Fields</TabsTrigger>
                  <TabsTrigger value="checks">
                    Checks
                    {failedValidations.length > 0 ? (
                      <span className="ml-1.5 rounded-full bg-danger/10 px-1.5 text-[9px] text-danger">
                        {failedValidations.length}
                      </span>
                    ) : null}
                  </TabsTrigger>
                  <TabsTrigger value="details">Details</TabsTrigger>
                  <TabsTrigger value="history">History</TabsTrigger>
                </TabsList>
              </Tabs>
            </div>
          </div>

          <Tabs value={tab} onValueChange={setTab}>
            <TabsContent value="fields" className="mt-0">
              <div className="flex items-center justify-between border-b border-line bg-paper-deep/25 px-4 py-2">
                <p className="text-[10px] uppercase tracking-[0.12em] text-muted">
                  {fields.length} canonical fields
                </p>
                <span className="inline-flex items-center gap-1 text-[9.5px] text-muted">
                  <Pencil className="size-2.5" /> click to correct
                </span>
              </div>
              <div className="divide-y divide-line/70">
                {fields.map((field) => (
                  <FieldRow
                    key={field.id}
                    field={field}
                    onEdit={() => setEditField(field)}
                    editable={editableFields.has(field.field_key)}
                    currency={document.currency}
                  />
                ))}
              </div>
              {fields.length === 0 ? (
                <EmptyState
                  icon={<Wand2 />}
                  title="No extracted fields"
                  description={
                    isFailed
                      ? "Processing failed before fields could be persisted. Retry to create a new attempt."
                      : "The worker has not written field values yet."
                  }
                  className="border-0 bg-transparent"
                />
              ) : null}
              <div className="border-t border-line bg-paper-deep/25 px-4 py-3">
                <p className="text-[10px] leading-relaxed text-muted">
                  Confidence is a provider signal, not a probability. Corrected values are stored
                  separately from the original extraction and are never overwritten by later runs.
                </p>
              </div>
            </TabsContent>

            <TabsContent value="checks" className="mt-0">
              <div className="flex items-center justify-between border-b border-line bg-paper-deep/25 px-4 py-2">
                <div className="flex items-center gap-2">
                  <p className="text-[10px] uppercase tracking-[0.12em] text-muted">
                    {detail.validations.length} rule result{detail.validations.length === 1 ? "" : "s"}
                  </p>
                  {waivedValidations.length > 0 ? (
                    <Badge variant="info" className="py-0 text-[9px]">
                      {waivedValidations.length} waived
                    </Badge>
                  ) : null}
                </div>
                <Button
                  variant="ghost"
                  size="sm"
                  loading={action === "validate"}
                  onClick={() =>
                    runAction(
                      "validate",
                      () => api.post(`/api/v1/documents/${document.id}/validate`),
                      "Validation re-run",
                    )
                  }
                  disabled={isProcessing}
                >
                  <RefreshCw /> Re-run
                </Button>
              </div>
              {detail.validations.length === 0 ? (
                <EmptyState
                  icon={<CheckCircle2 />}
                  title="No validation results"
                  description="Validation runs after extraction. Re-run it once the worker has completed."
                  className="border-0 bg-transparent"
                />
              ) : (
                <ul className="divide-y divide-line/70">
                  {[...detail.validations]
                    .sort((a, b) => {
                      const rank = { critical: 0, error: 1, warning: 2, info: 3 };
                      return (
                        (rank[a.severity] ?? 4) - (rank[b.severity] ?? 4) ||
                        a.rule_id.localeCompare(b.rule_id)
                      );
                    })
                    .map((validation) => {
                      const field = detail.fields.find((item) => item.field_key === validation.field_key);
                      return (
                        <li key={validation.id} className="px-4 py-3">
                          <div className="flex items-start gap-2.5">
                            <span
                              className={cn(
                                "mt-0.5 flex size-5 shrink-0 items-center justify-center rounded-full",
                                validation.status === "waived"
                                  ? "bg-info-soft text-info"
                                  : validation.status === "passed"
                                    ? "bg-success-soft text-success"
                                    : validation.severity === "critical"
                                      ? "bg-danger-soft text-danger"
                                      : "bg-warning-soft text-warning",
                              )}
                            >
                              {validation.status === "passed" ? (
                                <Check className="size-2.5" strokeWidth={3} />
                              ) : validation.status === "waived" ? (
                                <Info className="size-2.5" />
                              ) : (
                                <AlertTriangle className="size-2.5" />
                              )}
                            </span>
                            <div className="min-w-0 flex-1">
                              <div className="flex flex-wrap items-center gap-1.5">
                                <SeverityBadge severity={validation.severity} />
                                <span className="font-mono text-[9px] text-muted">{validation.rule_id}</span>
                                {validation.status === "waived" ? (
                                  <Badge variant="info" className="py-0 text-[9px]">
                                    Waived
                                  </Badge>
                                ) : null}
                              </div>
                              <p className="mt-1.5 text-[11.5px] leading-relaxed text-ink-soft">
                                {validation.message}
                              </p>
                              {validation.expected_value || validation.actual_value ? (
                                <p className="mt-1 font-mono text-[9.5px] text-muted">
                                  expected {validation.expected_value ?? "—"} · actual{" "}
                                  {validation.actual_value ?? "—"}
                                </p>
                              ) : null}
                              {validation.field_key ? (
                                <button
                                  type="button"
                                  onClick={() => {
                                    if (field && editableFields.has(field.field_key)) setEditField(field);
                                    else setTab("fields");
                                  }}
                                  className="mt-1.5 inline-flex items-center gap-1 text-[10px] text-pine hover:underline"
                                >
                                  {fieldLabel(validation.field_key)} <ArrowRight className="size-2.5" />
                                </button>
                              ) : null}
                            </div>
                          </div>
                        </li>
                      );
                    })}
                </ul>
              )}
            </TabsContent>

            <TabsContent value="details" className="mt-0">
              <DocumentDetails detail={detail} />
            </TabsContent>

            <TabsContent value="history" className="mt-0">
              <HistoryList events={detail.activity} />
            </TabsContent>
          </Tabs>
        </Card>
      </div>

      <FieldEditorDialog
        key={editField?.id ?? "none"}
        documentId={document.id}
        field={editField}
        open={Boolean(editField)}
        onOpenChange={(open) => {
          if (!open) setEditField(null);
        }}
        onSaved={() => router.refresh()}
      />
      <ApproveDialog
        detail={detail}
        open={approveOpen}
        onOpenChange={setApproveOpen}
        onApproved={() => router.refresh()}
      />
      <RejectDialog
        documentId={document.id}
        open={rejectOpen}
        onOpenChange={setRejectOpen}
        onRejected={() => router.refresh()}
      />

      <Dialog open={deleteOpen} onOpenChange={setDeleteOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Delete this document?</DialogTitle>
            <DialogDescription>
              The record, extracted fields, validation results, duplicate links and private file will
              be removed. Audit events are retained and cannot be deleted.
            </DialogDescription>
          </DialogHeader>
          <Alert tone="danger" title="This cannot be undone">
            If the document was approved, deleting it does not recreate the export that may already
            reference it.
          </Alert>
          <DialogFooter>
            <Button variant="ghost" onClick={() => setDeleteOpen(false)}>
              Cancel
            </Button>
            <Button variant="danger" loading={deleting} onClick={deleteDocument}>
              <Trash2 /> Delete permanently
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}

function ProcessBadges({ detail }: { detail: DocumentDetail }) {
  const document = detail.document;
  return (
    <div className="flex flex-wrap items-center gap-1.5">
      <ProcessingBadge status={document.processing_status} label={document.processing_status_label} />
      <ReviewBadge status={document.review_status} label={document.review_status_label} />
      <ValidationBadge status={document.validation_status} label={document.validation_status_label} />
      {detail.duplicates.some((duplicate) => duplicate.status === "pending") ? (
        <Badge variant="accent">
          <CopyCheck className="size-2.5" /> possible duplicate
        </Badge>
      ) : null}
    </div>
  );
}

function FieldRow({
  field,
  onEdit,
  editable,
  currency,
}: {
  field: FieldRecord;
  onEdit: () => void;
  editable: boolean;
  currency: string | null;
}) {
  const confidence = field.confidence;
  const lowConfidence = confidence !== null && confidence < 0.65;
  const isAmount = ["subtotal", "tax_amount", "total_amount"].includes(field.field_key);
  const displayValue = isAmount && field.current_value
    ? formatMoney(field.current_value, currency)
    : field.current_value;

  return (
    <div className="group grid grid-cols-[minmax(0,1fr)_auto] items-start gap-3 px-4 py-2.5 transition-colors hover:bg-paper-deep/20">
      <div className="min-w-0">
        <div className="flex flex-wrap items-center gap-1.5">
          <p className="text-[9.5px] font-medium uppercase tracking-[0.09em] text-muted">
            {fieldLabel(field.field_key)}
          </p>
          {field.human_modified ? (
            <span className="rounded-full bg-[#f7ecce] px-1.5 py-px text-[8.5px] font-medium text-[#b96a2f]">
              human edit
            </span>
          ) : null}
          {field.validation_status === "invalid" ? (
            <span className="text-[8.5px] text-danger">invalid</span>
          ) : null}
        </div>
        <p
          className={cn(
            "mt-1 break-words text-[12.5px] leading-snug",
            field.current_value ? "font-medium text-ink" : "italic text-muted/70",
          )}
        >
          {displayValue || "Not extracted"}
        </p>
        {field.evidence ? (
          <p className="mt-1 line-clamp-2 text-[9.5px] leading-relaxed text-muted/80">
            Source: {field.evidence}
          </p>
        ) : field.source_page ? (
          <p className="mt-1 text-[9px] text-muted/70">Source page {field.source_page}</p>
        ) : null}
      </div>
      <div className="flex shrink-0 flex-col items-end gap-1">
        {confidence !== null ? (
          <span
            className={cn(
              "rounded-full px-1.5 py-0.5 text-[8.5px] font-medium tabular-nums",
              lowConfidence ? "bg-warning-soft text-warning" : "bg-success-soft/70 text-success",
            )}
            title={`${field.confidence_basis} confidence`}
          >
            {Math.round(confidence * 100)}%
          </span>
        ) : (
          <span className="text-[8.5px] text-muted/60">no score</span>
        )}
        {editable ? (
          <button
            type="button"
            onClick={onEdit}
            className="rounded p-1 text-muted opacity-0 transition-opacity hover:bg-paper-deep hover:text-ink group-hover:opacity-100 focus:opacity-100"
            aria-label={`Correct ${fieldLabel(field.field_key)}`}
          >
            <Pencil className="size-3" />
          </button>
        ) : null}
      </div>
    </div>
  );
}

function DocumentFacts({ detail }: { detail: DocumentDetail }) {
  const document = detail.document;
  const facts = [
    ["Type", document.document_type_label],
    ["Number", document.document_number ?? "—"],
    ["Vendor", document.vendor_name ?? "—"],
    ["Document date", formatDate(document.document_date)],
    ["Due date", formatDate(document.due_date)],
    ["Currency", document.currency ?? "—"],
    ["Payment terms", document.payment_terms ?? "—"],
    ["Purchase order", document.purchase_order_number ?? "—"],
  ];
  return (
    <div className="rounded-xl border border-line bg-surface p-4">
      <div className="flex items-center justify-between">
        <h2 className="text-[10px] font-semibold uppercase tracking-[0.14em] text-muted">Document facts</h2>
        <span className="font-mono text-[9px] text-muted/60" title={document.sha256}>
          sha256 {shortId(document.sha256, 10)}
        </span>
      </div>
      <dl className="mt-3 grid grid-cols-2 gap-x-4 gap-y-2.5">
        {facts.map(([label, value]) => (
          <div key={label} className="min-w-0">
            <dt className="text-[9px] uppercase tracking-[0.08em] text-muted">{label}</dt>
            <dd className="mt-0.5 truncate text-[11px] text-ink-soft" title={String(value)}>
              {value}
            </dd>
          </div>
        ))}
      </dl>
      <div className="mt-3 flex items-center justify-between border-t border-line pt-2.5">
        <div className="flex items-center gap-1.5 text-[9.5px] text-muted">
          <UserRound className="size-3" /> Uploaded by {detail.activity.find((a) => a.action === "document.uploaded")?.actor_name ?? "workspace member"}
        </div>
        <span className="text-[9px] text-muted">{formatDate(document.created_at)}</span>
      </div>
    </div>
  );
}

function DocumentDetails({ detail }: { detail: DocumentDetail }) {
  const document = detail.document;
  const rows = [
    ["Document type", document.document_type_label],
    ["Vendor", document.vendor_name ?? "—"],
    ["Document number", document.document_number ?? "—"],
    ["Document date", formatDate(document.document_date)],
    ["Due date", formatDate(document.due_date)],
    ["Currency", document.currency ?? "—"],
    ["Subtotal", formatMoney(document.subtotal, document.currency)],
    ["Tax", formatMoney(document.tax_amount, document.currency)],
    ["Total", formatMoney(document.total_amount, document.currency)],
    ["Purchase order", document.purchase_order_number ?? "—"],
    ["Payment terms", document.payment_terms ?? "—"],
    ["MIME type", document.mime_type],
    ["File size", `${(document.file_size_bytes / 1024).toFixed(1)} KB`],
    ["Provider", document.provider ?? "—"],
    ["Provider model", document.provider_model ?? "—"],
    ["Processed", document.processed_at ? formatDateTime(document.processed_at) : "—"],
  ];

  return (
    <div className="space-y-5 p-4">
      <section>
        <h3 className="text-[10px] font-semibold uppercase tracking-[0.14em] text-muted">Canonical record</h3>
        <dl className="mt-2 grid grid-cols-2 gap-x-4 gap-y-2">
          {rows.map(([label, value]) => (
            <div key={label} className="min-w-0 border-b border-line/50 py-1.5">
              <dt className="text-[9px] uppercase tracking-[0.07em] text-muted">{label}</dt>
              <dd className="mt-0.5 break-words text-[11px] text-ink-soft">{value}</dd>
            </div>
          ))}
        </dl>
      </section>

      <section>
        <div className="flex items-center justify-between">
          <h3 className="text-[10px] font-semibold uppercase tracking-[0.14em] text-muted">Line items</h3>
          <span className="text-[9px] text-muted">{detail.line_items.length} row{detail.line_items.length === 1 ? "" : "s"}</span>
        </div>
        {detail.line_items.length ? (
          <div className="mt-2 overflow-x-auto rounded-lg border border-line">
            <table className="w-full min-w-[330px] text-left">
              <thead className="bg-paper-deep/40 text-[8.5px] uppercase tracking-[0.1em] text-muted">
                <tr>
                  <th className="px-2.5 py-1.5 font-semibold">Description</th>
                  <th className="px-2 py-1.5 text-right font-semibold">Qty</th>
                  <th className="px-2 py-1.5 text-right font-semibold">Unit</th>
                  <th className="px-2.5 py-1.5 text-right font-semibold">Total</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-line/70 text-[10.5px]">
                {detail.line_items.map((item) => (
                  <tr key={item.id}>
                    <td className="max-w-[180px] truncate px-2.5 py-1.5 text-ink-soft">{item.description}</td>
                    <td className="px-2 py-1.5 text-right numeric text-muted">{item.quantity ?? "—"}</td>
                    <td className="px-2 py-1.5 text-right numeric text-muted">{item.unit_price ?? "—"}</td>
                    <td className="px-2.5 py-1.5 text-right numeric text-ink">{item.line_total ?? "—"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <p className="mt-2 text-[10.5px] text-muted">No line items were extracted.</p>
        )}
      </section>

      <section>
        <h3 className="text-[10px] font-semibold uppercase tracking-[0.14em] text-muted">Extraction runs</h3>
        <ul className="mt-2 space-y-1.5">
          {detail.extraction_runs.map((run) => (
            <li key={run.id} className="rounded-lg border border-line px-2.5 py-2">
              <div className="flex items-center justify-between gap-2">
                <span className="font-mono text-[9.5px] text-ink-soft">{run.provider}</span>
                <Badge variant={run.status === "succeeded" ? "success" : "danger"} className="py-0 text-[8.5px]">
                  {run.status}
                </Badge>
              </div>
              <p className="mt-1 text-[9px] text-muted">
                Attempt {run.attempt_number}
                {run.processing_duration_ms ? ` · ${(run.processing_duration_ms / 1000).toFixed(2)}s` : ""}
                {run.completed_at ? ` · ${relativeTime(run.completed_at)}` : ""}
              </p>
              {run.safe_error_message ? (
                <p className="mt-1 text-[9px] text-danger">{run.safe_error_message}</p>
              ) : null}
            </li>
          ))}
          {detail.extraction_runs.length === 0 ? (
            <li className="text-[10.5px] text-muted">No extraction runs recorded.</li>
          ) : null}
        </ul>
      </section>

      <section>
        <h3 className="text-[10px] font-semibold uppercase tracking-[0.14em] text-muted">Duplicate candidates</h3>
        {detail.duplicates.length ? (
          <ul className="mt-2 space-y-2">
            {detail.duplicates.map((duplicate) => (
              <li key={duplicate.id} className="rounded-lg border border-line p-2.5">
                <div className="flex items-center justify-between gap-2">
                  <Link
                    href={`/app/documents/${duplicate.other_document_id}`}
                    className="truncate text-[11px] font-medium text-pine hover:underline"
                  >
                    {duplicate.other_filename}
                  </Link>
                  <Badge variant={duplicate.status === "pending" ? "warning" : "neutral"} className="py-0 text-[8.5px]">
                    {duplicate.status}
                  </Badge>
                </div>
                <p className="mt-1 text-[9.5px] text-muted">
                  Score {duplicate.score} · {duplicate.reasons.join(" · ")}
                </p>
              </li>
            ))}
          </ul>
        ) : (
          <p className="mt-2 text-[10.5px] text-muted">No duplicate candidates for this document.</p>
        )}
        <Link href="/app/duplicates" className="mt-2 inline-flex items-center gap-1 text-[10px] text-pine hover:underline">
          Open duplicates desk <ArrowRight className="size-2.5" />
        </Link>
      </section>

      <section>
        <h3 className="text-[10px] font-semibold uppercase tracking-[0.14em] text-muted">File fingerprint</h3>
        <p className="mt-1.5 break-all rounded-md bg-paper-deep/50 px-2 py-1.5 font-mono text-[9px] text-muted">
          {document.sha256}
        </p>
      </section>
    </div>
  );
}

function HistoryList({ events }: { events: AuditEvent[] }) {
  return (
    <div className="p-4">
      <ol className="relative space-y-0">
        {events.map((event, index) => {
          const reason =
            typeof event.metadata?.reason === "string"
              ? event.metadata.reason
              : typeof event.metadata?.override_reason === "string"
                ? event.metadata.override_reason
                : null;
          return (
            <li key={event.id} className="relative flex gap-3 pb-4 last:pb-0">
              {index < events.length - 1 ? (
                <span className="absolute left-[9px] top-7 h-full w-px bg-line" aria-hidden />
              ) : null}
              <span className="relative z-10 mt-0.5 flex size-[19px] shrink-0 items-center justify-center rounded-full border border-line bg-paper text-muted">
                <History className="size-2.5" />
              </span>
              <div className="min-w-0 flex-1">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <p className="text-[11.5px] font-medium text-ink-soft">{humanizeAction(event.action)}</p>
                  <span className="text-[9px] text-muted">{relativeTime(event.created_at)}</span>
                </div>
                <p className="mt-0.5 text-[9.5px] text-muted">
                  {event.actor_name ?? "System"} · {formatDateTime(event.created_at)}
                </p>
                {reason ? (
                  <p className="mt-1.5 rounded border border-line bg-paper-deep/40 px-2 py-1.5 text-[9.5px] italic leading-relaxed text-ink-soft">
                    “{reason}”
                  </p>
                ) : null}
                {typeof event.metadata?.waived_count === "number" && event.metadata.waived_count > 0 ? (
                  <p className="mt-1 text-[9px] text-warning">
                    {event.metadata.waived_count} critical issue
                    {event.metadata.waived_count === 1 ? "" : "s"} waived
                  </p>
                ) : null}
              </div>
            </li>
          );
        })}
      </ol>
      {events.length === 0 ? (
        <p className="py-6 text-center text-[11px] text-muted">No audit events for this document.</p>
      ) : null}
    </div>
  );
}
