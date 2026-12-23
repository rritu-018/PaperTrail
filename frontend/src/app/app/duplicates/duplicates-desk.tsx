"use client";

import { useMemo, useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import {
  ArrowRight,
  CheckCircle2,
  CopyCheck,
  ExternalLink,
  GitCompareArrows,
  Loader2,
  ShieldQuestion,
  XCircle,
} from "lucide-react";
import { toast } from "sonner";
import { api, errorMessage } from "@/lib/api/client";
import type { DuplicateCandidate, DuplicateSide } from "@/lib/api/types";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { EmptyState } from "@/components/ui/primitives";
import { formatDate, formatMoney, relativeTime } from "@/lib/utils";

type Filter = "pending" | "confirmed" | "not_duplicate" | "deferred" | "all";
type Resolution = "confirmed" | "not_duplicate" | "deferred";

const statusLabels: Record<string, string> = {
  pending: "Pending",
  confirmed: "Confirmed duplicate",
  not_duplicate: "Not a duplicate",
  deferred: "Deferred",
};

function statusVariant(status: string) {
  if (status === "confirmed") return "danger" as const;
  if (status === "not_duplicate") return "success" as const;
  if (status === "deferred") return "info" as const;
  return "warning" as const;
}

export function DuplicatesDesk({ candidates }: { candidates: DuplicateCandidate[] }) {
  const router = useRouter();
  const [filter, setFilter] = useState<Filter>("pending");
  const [confirmation, setConfirmation] = useState<{
    candidate: DuplicateCandidate;
    resolution: "confirmed" | "not_duplicate";
  } | null>(null);
  const [resolvingId, setResolvingId] = useState<string | null>(null);

  const counts = useMemo(() => {
    const base = { pending: 0, confirmed: 0, not_duplicate: 0, deferred: 0, all: candidates.length };
    for (const candidate of candidates) {
      if (candidate.status === "pending") base.pending += 1;
      else if (candidate.status === "confirmed") base.confirmed += 1;
      else if (candidate.status === "not_duplicate") base.not_duplicate += 1;
      else if (candidate.status === "deferred") base.deferred += 1;
    }
    return base;
  }, [candidates]);

  const visible = useMemo(
    () => (filter === "all" ? candidates : candidates.filter((candidate) => candidate.status === filter)),
    [candidates, filter],
  );

  async function resolve(candidate: DuplicateCandidate, resolution: Resolution) {
    setResolvingId(candidate.id);
    try {
      await api.post(`/api/v1/duplicates/${candidate.id}/resolve`, { resolution });
      const message =
        resolution === "confirmed"
          ? "Duplicate confirmed and recorded"
          : resolution === "not_duplicate"
            ? "Dismissed as not a duplicate"
            : "Candidate deferred";
      toast.success(message, {
        description: "Both documents remain in the library. The decision is in the audit log.",
      });
      setConfirmation(null);
      router.refresh();
    } catch (caught) {
      toast.error("Could not record the decision", { description: errorMessage(caught) });
    } finally {
      setResolvingId(null);
    }
  }

  const tabs: { value: Filter; label: string }[] = [
    { value: "pending", label: `Pending · ${counts.pending}` },
    { value: "confirmed", label: `Confirmed · ${counts.confirmed}` },
    { value: "not_duplicate", label: `Dismissed · ${counts.not_duplicate}` },
    { value: "deferred", label: `Deferred · ${counts.deferred}` },
    { value: "all", label: `All · ${counts.all}` },
  ];

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center gap-1.5 rounded-xl border border-line bg-surface p-1.5">
        {tabs.map((tab) => (
          <button
            key={tab.value}
            type="button"
            onClick={() => setFilter(tab.value)}
            className={`focus-ring rounded-lg px-3 py-1.5 text-[11.5px] font-medium transition-colors ${
              filter === tab.value
                ? "bg-paper-deep text-ink-soft shadow-sm"
                : "text-muted hover:bg-paper-deep hover:text-ink"
            }`}
          >
            {tab.label}
          </button>
        ))}
      </div>

      <div className="rounded-lg border border-line bg-surface-muted/70 px-4 py-3">
        <p className="text-[11px] leading-relaxed text-muted">
          <span className="font-medium text-ink-soft">A score is a heuristic, not a probability.</span>{" "}
          It is computed from vendor, document number, date, amount and file fingerprint. Confirming a
          pair does not delete, merge or lock either document.
        </p>
      </div>

      {visible.length === 0 ? (
        <EmptyState
          icon={filter === "pending" ? <CheckCircle2 /> : <CopyCheck />}
          title={filter === "pending" ? "No duplicate candidates are waiting" : `No ${statusLabels[filter]?.toLowerCase() ?? filter} candidates`}
          description={
            filter === "pending"
              ? "New uploads are checked against the workspace's existing documents. Matches that pass the score threshold appear here."
              : "Choose another tab to see the rest of the duplicate history."
          }
        />
      ) : (
        <div className="space-y-3">
          {visible.map((candidate) => {
            const busy = resolvingId === candidate.id;
            const isPending = candidate.status === "pending";
            return (
              <div
                key={candidate.id}
                className="overflow-hidden rounded-xl border border-line bg-surface shadow-[0_1px_0_rgba(255,255,255,0.7)_inset]"
              >
                <div className="flex flex-wrap items-center justify-between gap-2 border-b border-line bg-paper-deep/25 px-4 py-2.5">
                  <div className="flex flex-wrap items-center gap-2">
                    <Badge variant={statusVariant(candidate.status)} dot>
                      {statusLabels[candidate.status] ?? candidate.status}
                    </Badge>
                    <span className="text-[10.5px] text-muted">
                      flagged {relativeTime(candidate.created_at)}
                      {candidate.resolved_at ? ` · resolved ${relativeTime(candidate.resolved_at)}` : ""}
                    </span>
                  </div>
                  <div className="flex items-center gap-2">
                    <span className="text-[9.5px] uppercase tracking-[0.1em] text-muted">match score</span>
                    <span className="rounded-full border border-line-strong bg-surface px-2 py-0.5 text-[11px] font-semibold tabular-nums text-ink-soft">
                      {candidate.match_score}
                    </span>
                  </div>
                </div>

                <div className="grid gap-px bg-line md:grid-cols-[1fr_auto_1fr]">
                  <DuplicateSidePanel side={candidate.document} label="This document" />
                  <div className="flex items-center justify-center bg-surface px-3 py-2 text-muted">
                    <GitCompareArrows className="size-4" aria-hidden />
                    <span className="sr-only">compared with</span>
                  </div>
                  <DuplicateSidePanel side={candidate.candidate} label="Candidate" />
                </div>

                <div className="flex flex-col gap-3 border-t border-line px-4 py-3 lg:flex-row lg:items-center lg:justify-between">
                  <div className="min-w-0">
                    <p className="text-[9.5px] font-semibold uppercase tracking-[0.12em] text-muted">
                      Why the server flagged it
                    </p>
                    <div className="mt-1.5 flex flex-wrap gap-1.5">
                      {candidate.match_reasons.length > 0 ? (
                        candidate.match_reasons.map((reason) => (
                          <span
                            key={reason}
                            className="rounded-full border border-line bg-paper-deep/40 px-2 py-0.5 text-[10px] text-ink-soft"
                          >
                            {reason}
                          </span>
                        ))
                      ) : (
                        <span className="text-[10.5px] text-muted">No reasons were recorded.</span>
                      )}
                    </div>
                  </div>

                  {isPending ? (
                    <div className="flex flex-wrap items-center gap-2">
                      <Button
                        variant="secondary"
                        size="sm"
                        onClick={() => resolve(candidate, "deferred")}
                        disabled={busy}
                      >
                        {busy ? <Loader2 className="animate-spin" /> : <ShieldQuestion />} Defer
                      </Button>
                      <Button
                        variant="danger-soft"
                        size="sm"
                        onClick={() => setConfirmation({ candidate, resolution: "not_duplicate" })}
                        disabled={busy}
                      >
                        <XCircle /> Not a duplicate
                      </Button>
                      <Button
                        size="sm"
                        onClick={() => setConfirmation({ candidate, resolution: "confirmed" })}
                        disabled={busy}
                      >
                        <CopyCheck /> Confirm duplicate
                      </Button>
                    </div>
                  ) : (
                    <p className="text-[10.5px] text-muted">
                      Decision recorded. A new upload can still create a fresh candidate.
                    </p>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      )}

      <Dialog
        open={Boolean(confirmation)}
        onOpenChange={(open) => {
          if (!open) setConfirmation(null);
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>
              {confirmation?.resolution === "confirmed" ? "Confirm this duplicate?" : "Dismiss this candidate?"}
            </DialogTitle>
            <DialogDescription>
              {confirmation?.resolution === "confirmed"
                ? "Both documents stay in the library with their own extracted fields and review state. The pair is marked confirmed in the append-only audit history."
                : "The pair is marked as not a duplicate. The documents are untouched and remain searchable."}
            </DialogDescription>
          </DialogHeader>
          {confirmation ? (
            <div className="space-y-1.5 rounded-lg border border-line bg-paper-deep/35 px-3 py-2.5 text-[11px] text-ink-soft">
              <p className="truncate">
                <span className="text-muted">A · </span>
                {confirmation.candidate.document.vendor_name ?? confirmation.candidate.document.filename}
                {confirmation.candidate.document.document_number
                  ? ` · ${confirmation.candidate.document.document_number}`
                  : ""}
              </p>
              <p className="truncate">
                <span className="text-muted">B · </span>
                {confirmation.candidate.candidate.vendor_name ?? confirmation.candidate.candidate.filename}
                {confirmation.candidate.candidate.document_number
                  ? ` · ${confirmation.candidate.candidate.document_number}`
                  : ""}
              </p>
            </div>
          ) : null}
          <DialogFooter>
            <Button variant="ghost" onClick={() => setConfirmation(null)}>
              Cancel
            </Button>
            <Button
              variant={confirmation?.resolution === "confirmed" ? "primary" : "danger"}
              loading={Boolean(resolvingId)}
              onClick={() => {
                if (confirmation) resolve(confirmation.candidate, confirmation.resolution);
              }}
            >
              {confirmation?.resolution === "confirmed" ? "Confirm duplicate" : "Mark as not duplicate"}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}

function DuplicateSidePanel({ side, label }: { side: DuplicateSide; label: string }) {
  return (
    <div className="min-w-0 bg-surface p-4">
      <div className="flex items-center justify-between gap-2">
        <p className="text-[9.5px] font-semibold uppercase tracking-[0.12em] text-muted">{label}</p>
        <Link
          href={`/app/documents/${side.id}`}
          className="inline-flex items-center gap-1 text-[10px] text-pine hover:underline"
        >
          Open <ExternalLink className="size-2.5" />
        </Link>
      </div>
      <Link
        href={`/app/documents/${side.id}`}
        className="mt-2 block truncate text-[12.5px] font-medium text-ink hover:text-pine"
      >
        {side.vendor_name ?? side.filename}
      </Link>
      <p className="mt-0.5 truncate font-mono text-[10px] text-muted">
        {side.document_number ?? side.filename}
      </p>
      <div className="mt-3 flex flex-wrap items-end justify-between gap-2">
        <div>
          <p className="text-[15px] font-medium numeric text-ink">
            {formatMoney(side.total_amount, side.currency)}
          </p>
          <p className="mt-0.5 text-[10px] text-muted">{formatDate(side.document_date)}</p>
        </div>
        <div className="flex flex-wrap justify-end gap-1">
          <Badge variant="outline" className="py-0 text-[9px] capitalize">
            {side.processing_status.replace(/_/g, " ")}
          </Badge>
          <Badge variant="outline" className="py-0 text-[9px] capitalize">
            {side.review_status.replace(/_/g, " ")}
          </Badge>
        </div>
      </div>
      <Link
        href={`/app/documents/${side.id}`}
        className="mt-3 inline-flex items-center gap-1 text-[10px] text-muted hover:text-ink"
      >
        Inspect record <ArrowRight className="size-2.5" />
      </Link>
    </div>
  );
}
