"use client";

import { useEffect, useMemo, useState, type ReactNode } from "react";
import { useRouter } from "next/navigation";
import {
  AlertTriangle,
  CheckCircle2,
  Clock3,
  Download,
  FileSpreadsheet,
  RefreshCw,
  Sparkles,
} from "lucide-react";
import { toast } from "sonner";
import { api, errorMessage } from "@/lib/api/client";
import type { ExportRecord } from "@/lib/api/types";
import { documentTypeOptions } from "@/lib/document-fields";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input, Label } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Switch } from "@/components/ui/toggle";
import { Alert, EmptyState, Spinner } from "@/components/ui/primitives";
import { formatDate, formatDateTime, relativeTime } from "@/lib/utils";

interface FiltersPayload {
  approved_only: boolean;
  document_type: string | null;
  from: string | null;
  to: string | null;
  search: string | null;
}

function summarise(record: ExportRecord) {
  const meta = record.filter_metadata ?? {};
  const parts: string[] = [];
  if (meta.approved_only !== false) parts.push("Approved only");
  else parts.push("All review states (including unapproved)");
  if (meta.document_type) {
    const match = documentTypeOptions.find((option) => option.value === meta.document_type);
    parts.push(match?.label ?? meta.document_type);
  }
  if (meta.search) parts.push(`search “${meta.search}”`);
  if (meta.from || meta.to) {
    parts.push(`${meta.from ? formatDate(meta.from) : "any"} → ${meta.to ? formatDate(meta.to) : "any"}`);
  }
  if (meta.processing) parts.push(`processing ${Array.isArray(meta.processing) ? meta.processing.join(", ") : meta.processing}`);
  if (meta.review) parts.push(`review ${Array.isArray(meta.review) ? meta.review.join(", ") : meta.review}`);
  if (meta.validation) parts.push(`validation ${meta.validation}`);
  if (meta.document_ids && meta.document_ids.length > 0) {
    parts.push(`${meta.document_ids.length} specific document${meta.document_ids.length === 1 ? "" : "s"}`);
  }
  return parts.join(" · ");
}

export function ExportWorkspace({ exports }: { exports: ExportRecord[] }) {
  const router = useRouter();
  const [approvedOnly, setApprovedOnly] = useState(true);
  const [documentType, setDocumentType] = useState("all");
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [search, setSearch] = useState("");
  const [creating, setCreating] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);
  const [rerunning, setRerunning] = useState<string | null>(null);

  const hasActive = exports.some((record) => record.status === "queued" || record.status === "processing");

  useEffect(() => {
    if (!hasActive) return;
    const timer = window.setInterval(() => router.refresh(), 4000);
    return () => window.clearInterval(timer);
  }, [hasActive, router]);

  const stats = useMemo(() => {
    return exports.reduce(
      (accumulator, record) => {
        if (record.status === "completed") {
          accumulator.completed += 1;
          accumulator.rows += record.row_count ?? 0;
        } else if (record.status === "failed") {
          accumulator.failed += 1;
        } else {
          accumulator.active += 1;
        }
        return accumulator;
      },
      { completed: 0, failed: 0, active: 0, rows: 0 },
    );
  }, [exports]);

  function currentFilters(): FiltersPayload | null {
    if (from && to && from > to) {
      setFormError("The start date must be on or before the end date.");
      return null;
    }
    return {
      approved_only: approvedOnly,
      document_type: documentType === "all" ? null : documentType,
      from: from || null,
      to: to || null,
      search: search.trim() || null,
    };
  }

  async function createExport() {
    setFormError(null);
    const filters = currentFilters();
    if (!filters) return;
    setCreating(true);
    try {
      await api.post("/api/v1/exports", { filters });
      toast.success("Export queued", {
        description: "The worker will generate the CSV. This page refreshes while it runs.",
      });
      setSearch("");
      router.refresh();
    } catch (caught) {
      const message = errorMessage(caught, "Could not queue the export.");
      setFormError(message);
      toast.error("Export not queued", { description: message });
    } finally {
      setCreating(false);
    }
  }

  async function rerun(record: ExportRecord) {
    setRerunning(record.id);
    try {
      await api.post("/api/v1/exports", { filters: record.filter_metadata ?? {} });
      toast.success("Export queued again with the same filters");
      router.refresh();
    } catch (caught) {
      toast.error("Could not queue the export", { description: errorMessage(caught) });
    } finally {
      setRerunning(null);
    }
  }

  return (
    <div className="space-y-5">
      <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
        <SummaryCard label="Completed" value={stats.completed} icon={<CheckCircle2 />} tone="good" />
        <SummaryCard label="In progress" value={stats.active} icon={<Clock3 />} tone={stats.active > 0 ? "warn" : "default"} />
        <SummaryCard label="Failed" value={stats.failed} icon={<AlertTriangle />} tone={stats.failed > 0 ? "bad" : "default"} />
        <SummaryCard label="Rows exported" value={stats.rows} icon={<FileSpreadsheet />} />
      </div>

      <div className="grid gap-5 xl:grid-cols-[minmax(340px,0.85fr)_minmax(0,1.15fr)] xl:items-start">
        <Card>
          <CardHeader>
            <div>
              <CardTitle>New CSV export</CardTitle>
              <p className="mt-1 text-[12px] text-muted">Choose what to include, then queue the worker.</p>
            </div>
          </CardHeader>
          <CardContent className="space-y-4">
            <div className="flex items-start justify-between gap-4 rounded-lg border border-line bg-paper-deep/30 px-3.5 py-3">
              <div>
                <p className="text-[12px] font-medium text-ink">
                  Approved only{approvedOnly ? "" : " — off"}
                </p>
                <p className="mt-0.5 text-[10.5px] leading-relaxed text-muted">
                  Include only documents with an approved review status. Turning this off includes
                  unapproved, rejected and still-in-review records in the CSV.
                </p>
              </div>
              <Switch
                checked={approvedOnly}
                onCheckedChange={setApprovedOnly}
                aria-label="Export approved documents only"
              />
            </div>

            {approvedOnly ? null : (
              <Alert tone="warning" title="Unapproved records will be exported">
                This CSV will contain documents that no person has approved. Use it for review or
                reconciliation only, not as an approved ledger.
              </Alert>
            )}

            <div className="grid gap-3 sm:grid-cols-2">
              <div className="sm:col-span-2">
                <Label htmlFor="export-type">Document type</Label>
                <Select value={documentType} onValueChange={setDocumentType}>
                  <SelectTrigger id="export-type">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="all">Any document type</SelectItem>
                    {documentTypeOptions.map((option) => (
                      <SelectItem key={option.value} value={option.value}>
                        {option.label}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </div>
              <div>
                <Label htmlFor="export-from">Document date from</Label>
                <Input id="export-from" type="date" value={from} onChange={(event) => setFrom(event.target.value)} />
              </div>
              <div>
                <Label htmlFor="export-to">Document date to</Label>
                <Input id="export-to" type="date" value={to} onChange={(event) => setTo(event.target.value)} />
              </div>
              <div className="sm:col-span-2">
                <Label htmlFor="export-search">Search</Label>
                <Input
                  id="export-search"
                  value={search}
                  onChange={(event) => setSearch(event.target.value)}
                  maxLength={200}
                  placeholder="Vendor, document number or filename"
                />
              </div>
            </div>

            {formError ? (
              <Alert tone="danger" title="Export not queued">
                {formError}
              </Alert>
            ) : null}

            <Button onClick={createExport} loading={creating} className="w-full">
              {creating ? null : <Download />} Queue CSV export
            </Button>
            <p className="text-[10.5px] leading-relaxed text-muted">
              Filters are resolved when the worker runs, so a document approved after you queue this
              export can still be included. Re-queue if you need a later snapshot.
            </p>
          </CardContent>
        </Card>

        <Card className="overflow-hidden">
          <CardHeader className="pb-3">
            <div>
              <CardTitle>Export history</CardTitle>
              <p className="mt-1 text-[12px] text-muted">
                {exports.length === 0
                  ? "No exports yet"
                  : `${exports.length} export${exports.length === 1 ? "" : "s"} · newest first`}
              </p>
            </div>
            {hasActive ? (
              <Badge variant="info" dot>
                worker running
              </Badge>
            ) : null}
          </CardHeader>

          {exports.length === 0 ? (
            <EmptyState
              icon={<Download />}
              title="No exports yet"
              description="Queue a CSV and it will appear here with a download link once the worker finishes."
              className="border-0 bg-transparent"
            />
          ) : (
            <ul className="divide-y divide-line">
              {exports.map((record) => {
                const ready = record.status === "completed";
                const busy = record.status === "queued" || record.status === "processing";
                return (
                  <li
                    key={record.id}
                    className="flex flex-col gap-3 px-5 py-4 transition-colors hover:bg-surface-muted/70 sm:flex-row sm:items-center sm:justify-between"
                  >
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-2">
                        <ExportStatus status={record.status} />
                        <span className="text-[11.5px] text-ink-soft">
                          {record.row_count !== null
                            ? `${record.row_count} row${record.row_count === 1 ? "" : "s"}`
                            : busy
                              ? "counting rows…"
                              : "no rows"}
                        </span>
                      </div>
                      <p className="mt-1.5 max-w-xl text-[10.5px] leading-relaxed text-muted">
                        {summarise(record)}
                      </p>
                      <p className="mt-1 text-[10px] text-muted">
                        {record.requested_by_name ? `${record.requested_by_name} · ` : ""}
                        queued {relativeTime(record.created_at)}
                        {record.completed_at ? ` · finished ${formatDateTime(record.completed_at)}` : ""}
                      </p>
                      {record.error_message ? (
                        <p className="mt-1.5 rounded-md border border-danger/20 bg-danger-soft/60 px-2 py-1 text-[10.5px] text-danger">
                          {record.error_message}
                        </p>
                      ) : null}
                    </div>

                    <div className="flex shrink-0 items-center gap-2">
                      {busy ? (
                        <span className="inline-flex items-center gap-1.5 text-[11px] text-muted">
                          <Spinner className="size-3.5" /> Generating
                        </span>
                      ) : null}
                      {record.status === "failed" ? (
                        <Button
                          variant="secondary"
                          size="sm"
                          loading={rerunning === record.id}
                          onClick={() => rerun(record)}
                        >
                          <RefreshCw /> Run again
                        </Button>
                      ) : null}
                      {ready ? (
                        <Button asChild size="sm">
                          <a href={`/api/v1/exports/${record.id}/download`}>
                            <Download /> Download CSV
                          </a>
                        </Button>
                      ) : null}
                    </div>
                  </li>
                );
              })}
            </ul>
          )}
        </Card>
      </div>

      <Alert tone="neutral" icon={<Sparkles />} title="What lands in the CSV">
        Stored field values are exported as-is, including any human corrections. Alongside each document
        the CSV records status, vendor, dates, amounts, currency and identifiers, so the file can be
        reconciled without opening PaperTrail.
      </Alert>
    </div>
  );
}

function SummaryCard({
  label,
  value,
  icon,
  tone = "default",
}: {
  label: string;
  value: number;
  icon: ReactNode;
  tone?: "default" | "good" | "warn" | "bad";
}) {
  const tones = {
    default: "text-muted",
    good: "text-success",
    warn: "text-warning",
    bad: "text-danger",
  };
  return (
    <div data-spotlight className="spotlight spotlight-shadow rounded-xl border border-line bg-surface p-4">
      <div className="flex items-center justify-between">
        <p className="text-[10.5px] font-semibold uppercase tracking-[0.12em] text-muted">{label}</p>
        <span className={`[&_svg]:size-4 ${tones[tone]}`}>{icon}</span>
      </div>
      <p className="mt-3 font-display text-[1.6rem] font-semibold leading-none numeric text-ink">{value}</p>
    </div>
  );
}

function ExportStatus({ status }: { status: ExportRecord["status"] }) {
  const map: Record<ExportRecord["status"], { label: string; variant: "success" | "warning" | "danger" | "info" }> = {
    completed: { label: "Completed", variant: "success" },
    queued: { label: "Queued", variant: "info" },
    processing: { label: "Processing", variant: "warning" },
    failed: { label: "Failed", variant: "danger" },
  };
  const entry = map[status];
  return (
    <Badge variant={entry.variant} dot>
      {entry.label}
    </Badge>
  );
}
