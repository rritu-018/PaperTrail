import Link from "next/link";
import {
  AlertTriangle,
  ArrowRight,
  CheckCircle2,
  ChevronRight,
  CopyCheck,
  FileStack,
  Search,
  ShieldCheck,
  Upload,
} from "lucide-react";
import { PageHeader, SectionHeading, Stat } from "@/components/app/page-header";
import { ProcessingBadge, ReviewBadge, ValidationBadge } from "@/components/app/status-badges";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardHeader } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Alert, EmptyState } from "@/components/ui/primitives";
import { serverApi } from "@/lib/api/server";
import type { ReviewQueue } from "@/lib/api/types";
import { formatDate, formatMoney, relativeTime, shortId } from "@/lib/utils";

export const dynamic = "force-dynamic";

export const metadata = { title: "Review queue" };

type SearchParams = Promise<Record<string, string | string[] | undefined>>;

function first(value: string | string[] | undefined) {
  return Array.isArray(value) ? value[0] : value;
}

export default async function ReviewPage({ searchParams }: { searchParams: SearchParams }) {
  const params = await searchParams;
  const search = first(params.search)?.trim() ?? "";
  const query = new URLSearchParams({ page_size: "50" });
  if (search) query.set("search", search);

  let queue: ReviewQueue | null = null;
  let error: string | null = null;
  try {
    queue = await serverApi<ReviewQueue>(`/api/v1/review?${query.toString()}`);
  } catch (caught) {
    error = caught instanceof Error ? caught.message : "Could not load the review queue.";
  }

  const focus = queue?.items[0] ?? null;
  const remaining = queue?.items.slice(1) ?? [];

  return (
    <div className="space-y-5">
      <PageHeader
        eyebrow={
          <>
            <ShieldCheck className="size-3" /> Human review
          </>
        }
        title="Review queue"
        description="Documents whose extracted values need a person. Open a case to read the evidence, correct fields, and approve or reject."
        actions={
          <>
            <Button asChild variant="secondary">
              <Link href="/app/documents?processing=failed">
                <AlertTriangle /> Failed runs
              </Link>
            </Button>
            <Button asChild>
              <Link href="/app/documents/upload">
                <Upload /> Upload
              </Link>
            </Button>
          </>
        }
      />

      <form action="/app/review" method="get" className="flex items-center gap-2">
        <div className="relative min-w-0 flex-1">
          <Search className="pointer-events-none absolute left-3 top-1/2 size-3.5 -translate-y-1/2 text-muted/70" />
          <Input
            name="search"
            defaultValue={search}
            placeholder="Filter this queue by vendor, number or filename…"
            className="h-9 pl-9 text-[12.5px]"
            aria-label="Search the review queue"
          />
        </div>
        <Button type="submit" size="sm" variant="secondary">
          Search
        </Button>
        {search ? (
          <Button asChild size="sm" variant="ghost">
            <Link href="/app/review">Clear</Link>
          </Button>
        ) : null}
      </form>

      {error ? (
        <Alert tone="danger" title="Could not load the queue">
          {error}
        </Alert>
      ) : null}

      {queue ? (
        <>
          <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
            <Stat
              label="Awaiting review"
              value={queue.pending}
              hint="Review required and not yet decided"
              icon={<ShieldCheck />}
              tone={queue.pending > 0 ? "warn" : "good"}
            />
            <Stat
              label="In review"
              value={queue.in_review}
              hint="A correction has started the review"
              icon={<ChevronRight />}
            />
            <Stat
              label="Failed processing"
              value={queue.failed}
              hint="Retry from the document view"
              icon={<AlertTriangle />}
              tone={queue.failed > 0 ? "bad" : "default"}
            />
            <Stat
              label="In this queue"
              value={queue.total}
              hint={search ? "Matching the current search" : "All open review cases"}
              icon={<FileStack />}
            />
          </div>

          {focus ? (
            <Card className="overflow-hidden border-line-strong/80">
              <div className="flex flex-col gap-5 p-5 sm:flex-row sm:items-start sm:justify-between">
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <Badge variant="accent" dot>
                      Next case
                    </Badge>
                    <ProcessingBadge
                      status={focus.processing_status}
                      label={focus.processing_status_label}
                    />
                    <ReviewBadge status={focus.review_status} label={focus.review_status_label} />
                    <ValidationBadge
                      status={focus.validation_status}
                      label={focus.validation_status_label}
                    />
                  </div>
                  <h2 className="mt-3 max-w-2xl truncate font-display text-2xl font-semibold tracking-[-0.025em] text-ink">
                    {focus.vendor_name ?? focus.filename}
                  </h2>
                  <p className="mt-1.5 text-[12px] text-muted">
                    {focus.document_type_label}
                    {focus.document_number ? ` · ${focus.document_number}` : ""}
                    {focus.document_date ? ` · ${formatDate(focus.document_date)}` : ""}
                  </p>
                  <p className="mt-3 text-[22px] font-medium numeric tracking-[-0.02em] text-ink">
                    {formatMoney(focus.total_amount, focus.currency)}
                  </p>
                  <p className="mt-1 max-w-lg text-[10.5px] leading-relaxed text-muted">
                    Received {relativeTime(focus.created_at)}
                    {focus.uploaded_by_name ? ` from ${focus.uploaded_by_name}` : ""} · ref{" "}
                    <span className="font-mono">{shortId(focus.id)}</span>
                  </p>
                </div>
                <div className="flex shrink-0 flex-col items-stretch gap-2 sm:items-end">
                  <Button asChild>
                    <Link href={`/app/documents/${focus.id}`}>
                      Open review <ArrowRight />
                    </Link>
                  </Button>
                  {focus.duplicate_count > 0 ? (
                    <span className="inline-flex items-center justify-center gap-1 text-[10.5px] text-amber">
                      <CopyCheck className="size-3" /> {focus.duplicate_count} duplicate candidate
                      {focus.duplicate_count === 1 ? "" : "s"}
                    </span>
                  ) : null}
                </div>
              </div>
              <div className="grid gap-px border-t border-line bg-line sm:grid-cols-3">
                <QueueFact
                  label="Validation issues"
                  value={focus.issue_count === 0 ? "None open" : String(focus.issue_count)}
                  danger={focus.critical_count > 0}
                  hint={
                    focus.critical_count > 0
                      ? `${focus.critical_count} critical · blocks approval`
                      : "Correct fields and re-run validation"
                  }
                />
                <QueueFact
                  label="Duplicates"
                  value={focus.duplicate_count === 0 ? "None" : String(focus.duplicate_count)}
                  hint="Resolve on the duplicates desk"
                />
                <QueueFact
                  label="Processing"
                  value={focus.processing_status_label}
                  hint={`Updated ${relativeTime(focus.created_at)}`}
                />
              </div>
            </Card>
          ) : (
            <EmptyState
              icon={search ? <Search /> : <CheckCircle2 />}
              title={search ? "No cases match this search" : "The queue is clear"}
              description={
                search
                  ? "Try a different vendor, document number or filename. Search is applied by the API."
                  : "Every processed document has a decision, or nothing needs review right now. New uploads land here automatically."
              }
              action={
                search ? (
                  <Button asChild variant="secondary">
                    <Link href="/app/review">Clear search</Link>
                  </Button>
                ) : (
                  <Button asChild>
                    <Link href="/app/documents">
                      <FileStack /> Browse the library
                    </Link>
                  </Button>
                )
              }
            />
          )}

          {remaining.length > 0 ? (
            <Card className="overflow-hidden">
              <CardHeader className="pb-3">
                <SectionHeading
                  title="Also waiting"
                  description={`${remaining.length} more case${remaining.length === 1 ? "" : "s"} in this view`}
                  action={
                    <Button asChild variant="ghost" size="sm">
                      <Link href="/app/documents?needs_review=true">
                        Full library <ArrowRight />
                      </Link>
                    </Button>
                  }
                />
              </CardHeader>
              <div className="overflow-x-auto">
                <table className="w-full min-w-[760px] border-collapse text-left">
                  <thead>
                    <tr className="border-y border-line bg-paper-deep/30 text-[9.5px] uppercase tracking-[0.12em] text-muted">
                      <th className="px-4 py-2.5 font-semibold">Document</th>
                      <th className="px-3 py-2.5 font-semibold">Type</th>
                      <th className="px-3 py-2.5 text-right font-semibold">Total</th>
                      <th className="px-3 py-2.5 font-semibold">Issues</th>
                      <th className="px-3 py-2.5 font-semibold">State</th>
                      <th className="px-4 py-2.5 text-right font-semibold">Received</th>
                      <th className="w-10 px-3 py-2.5" />
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-line/80">
                    {remaining.map((item) => (
                      <tr key={item.id} className="group transition-colors hover:bg-paper-deep/25">
                        <td className="px-4 py-3">
                          <Link
                            href={`/app/documents/${item.id}`}
                            className="block max-w-[260px] truncate text-[12px] font-medium text-ink group-hover:text-pine"
                          >
                            {item.vendor_name ?? item.filename}
                          </Link>
                          <p className="mt-0.5 max-w-[260px] truncate text-[10px] text-muted">
                            {item.document_number ?? item.filename}
                          </p>
                        </td>
                        <td className="px-3 py-3 text-[11px] text-muted">{item.document_type_label}</td>
                        <td className="px-3 py-3 text-right text-[11.5px] font-medium numeric text-ink-soft">
                          {formatMoney(item.total_amount, item.currency)}
                        </td>
                        <td className="px-3 py-3">
                          {item.issue_count > 0 ? (
                            <span
                              className={`inline-flex items-center gap-1 text-[10.5px] ${item.critical_count > 0 ? "text-danger" : "text-warning"}`}
                            >
                              {item.critical_count > 0 ? <AlertTriangle className="size-3" /> : null}
                              {item.issue_count}
                              {item.critical_count > 0 ? ` · ${item.critical_count} critical` : ""}
                            </span>
                          ) : (
                            <span className="text-[10.5px] text-muted">None</span>
                          )}
                        </td>
                        <td className="px-3 py-3">
                          <ReviewBadge status={item.review_status} label={item.review_status_label} />
                        </td>
                        <td className="px-4 py-3 text-right text-[10.5px] text-muted">
                          {relativeTime(item.created_at)}
                        </td>
                        <td className="px-3 py-3">
                          <Link
                            href={`/app/documents/${item.id}`}
                            className="focus-ring inline-flex size-7 items-center justify-center rounded-md text-muted transition-colors hover:bg-paper-deep hover:text-ink"
                            aria-label={`Review ${item.filename}`}
                          >
                            <ChevronRight className="size-3.5" />
                          </Link>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </Card>
          ) : null}

          {queue.failed > 0 ? (
            <Alert
              tone="warning"
              icon={<AlertTriangle />}
              title="Failed runs are not in this queue"
              action={
                <Button asChild size="sm" variant="secondary">
                  <Link href="/app/documents?processing=failed">
                    Open failures <ArrowRight />
                  </Link>
                </Button>
              }
            >
              A failed extraction has no fields to review. It keeps its safe error message and can be
              retried from the document view; retrying creates a new attempt and preserves the failed
              run in history.
            </Alert>
          ) : null}
        </>
      ) : null}
    </div>
  );
}

function QueueFact({
  label,
  value,
  hint,
  danger = false,
}: {
  label: string;
  value: string;
  hint: string;
  danger?: boolean;
}) {
  return (
    <div className="bg-surface px-5 py-3.5">
      <p className="text-[9.5px] font-semibold uppercase tracking-[0.12em] text-muted">{label}</p>
      <p className={`mt-1.5 text-[13px] font-medium ${danger ? "text-danger" : "text-ink"}`}>
        {value}
      </p>
      <p className="mt-0.5 text-[10px] leading-relaxed text-muted">{hint}</p>
    </div>
  );
}
