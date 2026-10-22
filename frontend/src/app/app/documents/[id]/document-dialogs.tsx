"use client";

import { type FormEvent, useMemo, useState } from "react";
import { toast } from "sonner";
import { api, ApiError, errorMessage } from "@/lib/api/client";
import type { DocumentDetail, FieldRecord } from "@/lib/api/types";
import { fieldLabel, dateFields, amountFields, documentTypeOptions } from "@/lib/document-fields";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { FieldError, Input, Label, Textarea } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Alert } from "@/components/ui/primitives";

export function FieldEditorDialog({
  documentId,
  field,
  open,
  onOpenChange,
  onSaved,
}: {
  documentId: string;
  field: FieldRecord | null;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onSaved: () => void;
}) {
  const [value, setValue] = useState(field?.current_value ?? "");
  const [note, setNote] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [fieldError, setFieldError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  // Reset local editor state whenever a different field is opened.
  const fieldKey = field?.id ?? "";
  const [activeKey, setActiveKey] = useState(fieldKey);
  if (activeKey !== fieldKey) {
    setActiveKey(fieldKey);
    setValue(field?.current_value ?? "");
    setNote("");
    setError(null);
    setFieldError(null);
  }

  const isDate = field ? dateFields.has(field.field_key) : false;
  const isAmount = field ? amountFields.has(field.field_key) : false;

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!field) return;
    setError(null);
    setFieldError(null);
    if (note.trim().length < 3) {
      setError("Add a short note explaining the correction. It becomes part of the audit history.");
      return;
    }
    setSaving(true);
    try {
      await api.patch(`/api/v1/documents/${documentId}/fields`, {
        corrections: [{ field_key: field.field_key, value: value.trim() === "" ? null : value.trim() }],
        note: note.trim(),
      });
      toast.success("Correction saved", {
        description: `${fieldLabel(field.field_key)} was updated and validation was re-run.`,
      });
      onOpenChange(false);
      onSaved();
    } catch (caught) {
      if (caught instanceof ApiError) {
        setFieldError(caught.fieldErrors[field.field_key] ?? caught.fieldErrors.value ?? null);
      }
      setError(errorMessage(caught, "Could not save the correction."));
    } finally {
      setSaving(false);
    }
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Correct {field ? fieldLabel(field.field_key) : "field"}</DialogTitle>
          <DialogDescription>
            The extracted value is preserved as the original. Your correction becomes the current
            value and a later extraction run will not overwrite it.
          </DialogDescription>
        </DialogHeader>

        {field?.human_modified ? (
          <Alert tone="info" title="Already corrected by a person">
            The current value was entered manually{field.modified_at ? ` on ${new Date(field.modified_at).toLocaleString()}` : ""}.
            Correcting it again keeps the original provider value intact.
          </Alert>
        ) : null}

        {error ? (
          <Alert tone="danger" title="Correction not saved">
            {error}
          </Alert>
        ) : null}

        <form onSubmit={submit} className="space-y-4">
          <div>
            <Label htmlFor="correction-value">Corrected value</Label>
            {field?.field_key === "document_type" ? (
              <Select value={value || "unknown"} onValueChange={setValue}>
                <SelectTrigger id="correction-value">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {documentTypeOptions.map((option) => (
                    <SelectItem key={option.value} value={option.value}>
                      {option.label}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            ) : (
              <Input
                id="correction-value"
                value={value}
                onChange={(event) => setValue(event.target.value)}
                type={isDate ? "date" : "text"}
                inputMode={isAmount ? "decimal" : undefined}
                placeholder={isAmount ? "e.g. 1,296.00" : isDate ? "YYYY-MM-DD" : "Leave blank to clear"}
                autoFocus
                maxLength={500}
                aria-invalid={Boolean(fieldError)}
              />
            )}
            {fieldError ? <FieldError>{fieldError}</FieldError> : null}
            <p className="mt-1.5 text-[10.5px] text-muted">
              Original value:{" "}
              <span className="font-mono text-ink-soft">{field?.original_value || "not extracted"}</span>
              {isAmount ? " · amounts accept currency symbols and grouped separators" : ""}
            </p>
          </div>

          <div>
            <Label htmlFor="correction-note">Why is this changing?</Label>
            <Textarea
              id="correction-note"
              value={note}
              onChange={(event) => setNote(event.target.value)}
              placeholder="e.g. Tax was calculated on the pre-discount amount; corrected from the signed PDF."
              maxLength={500}
              rows={3}
            />
            <p className="mt-1.5 text-[10.5px] text-muted">
              Required. Stored with your user ID in the append-only audit log. {note.length}/500
            </p>
          </div>

          <DialogFooter>
            <Button type="button" variant="ghost" onClick={() => onOpenChange(false)}>
              Cancel
            </Button>
            <Button type="submit" loading={saving}>
              Save correction
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

export function ApproveDialog({
  detail,
  open,
  onOpenChange,
  onApproved,
}: {
  detail: DocumentDetail;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onApproved: () => void;
}) {
  const hasBlockers = detail.approval_blockers.length > 0;
  const [reason, setReason] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setError(null);
    if (hasBlockers && reason.trim().length < 10) {
      setError("Explain the override in at least 10 characters.");
      return;
    }
    if (hasBlockers && !detail.can_override) {
      setError("Only workspace owners and admins can override critical validation failures.");
      return;
    }
    setSaving(true);
    try {
      await api.post(`/api/v1/documents/${detail.document.id}/approve`, {
        override_reason: hasBlockers ? reason.trim() : undefined,
      });
      toast.success(hasBlockers ? "Approved with a documented override" : "Document approved");
      onOpenChange(false);
      onApproved();
    } catch (caught) {
      setError(errorMessage(caught, "Could not approve this document."));
    } finally {
      setSaving(false);
    }
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{hasBlockers ? "Override and approve" : "Approve this document?"}</DialogTitle>
          <DialogDescription>
            {hasBlockers
              ? "Critical validation failures are still open. Approving requires an owner or admin override and a written reason."
              : "Approval marks the document as reviewed and makes it available to exports when the approved-only filter is used."}
          </DialogDescription>
        </DialogHeader>

        {hasBlockers ? (
          <div className="space-y-3">
            <Alert tone="warning" title={`${detail.approval_blockers.length} critical issue${detail.approval_blockers.length === 1 ? "" : "s"} will be waived`}>
              <ul className="mt-1 space-y-1">
                {detail.approval_blockers.map((blocker) => (
                  <li key={blocker} className="font-mono text-[10.5px] leading-relaxed">
                    {blocker}
                  </li>
                ))}
              </ul>
            </Alert>
            {!detail.can_override ? (
              <Alert tone="danger" title="Your role cannot override">
                Ask a workspace owner or admin to review and approve this exception.
              </Alert>
            ) : (
              <div>
                <Label htmlFor="override-reason">Override reason</Label>
                <Textarea
                  id="override-reason"
                  value={reason}
                  onChange={(event) => setReason(event.target.value)}
                  placeholder="e.g. Verified against the signed PDF: the printed total is correct and the tax line is misprinted."
                  rows={4}
                  maxLength={500}
                />
                <p className="mt-1.5 text-[10.5px] text-muted">
                  At least 10 characters. Recorded with your user ID. {reason.length}/500
                </p>
              </div>
            )}
          </div>
        ) : null}

        {error ? (
          <Alert tone="danger" title="Approval blocked">
            {error}
          </Alert>
        ) : null}

        <form onSubmit={submit}>
          <DialogFooter>
            <Button type="button" variant="ghost" onClick={() => onOpenChange(false)}>
              Cancel
            </Button>
            <Button
              type="submit"
              loading={saving}
              disabled={hasBlockers && !detail.can_override}
              variant={hasBlockers ? "danger" : "primary"}
            >
              {hasBlockers ? "Override and approve" : "Approve document"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

export function RejectDialog({
  documentId,
  open,
  onOpenChange,
  onRejected,
}: {
  documentId: string;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onRejected: () => void;
}) {
  const [reason, setReason] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setError(null);
    if (reason.trim().length < 3) {
      setError("Provide a reason between 3 and 500 characters.");
      return;
    }
    setSaving(true);
    try {
      await api.post(`/api/v1/documents/${documentId}/reject`, { reason: reason.trim() });
      toast.success("Document rejected", { description: "The reason is visible in the document history." });
      onOpenChange(false);
      onRejected();
    } catch (caught) {
      setError(errorMessage(caught, "Could not reject this document."));
    } finally {
      setSaving(false);
    }
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Reject this document?</DialogTitle>
          <DialogDescription>
            Rejection keeps the document and its extraction, but marks it as not acceptable for this
            workspace. The reason is required and audited.
          </DialogDescription>
        </DialogHeader>
        {error ? (
          <Alert tone="danger" title="Rejection not saved">
            {error}
          </Alert>
        ) : null}
        <form onSubmit={submit} className="space-y-4">
          <div>
            <Label htmlFor="rejection-reason">Reason for rejection</Label>
            <Textarea
              id="rejection-reason"
              value={reason}
              onChange={(event) => setReason(event.target.value)}
              placeholder="e.g. Duplicate of INV-2026-0142 already recorded; this copy should not be paid."
              rows={4}
              maxLength={500}
            />
            <p className="mt-1.5 text-[10.5px] text-muted">{reason.length}/500</p>
          </div>
          <DialogFooter>
            <Button type="button" variant="ghost" onClick={() => onOpenChange(false)}>
              Cancel
            </Button>
            <Button type="submit" variant="danger" loading={saving}>
              Reject document
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

export function useFieldGroups(detail: DocumentDetail) {
  return useMemo(() => {
    return {
      editable: detail.fields.filter((field) => field.field_key !== "line_items"),
      lineItemsField: detail.fields.find((field) => field.field_key === "line_items") ?? null,
    };
  }, [detail.fields]);
}
