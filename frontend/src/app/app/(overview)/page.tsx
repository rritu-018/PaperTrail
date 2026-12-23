import Link from "next/link";
import {
  AlertTriangle,
  ArrowRight,
  ArrowUpRight,
  CheckCircle2,
  Clock3,
  CopyCheck,
  Download,
  FileStack,
  FileText,
  ListChecks,
  Plus,
  ScanLine,
  Timer,
  Upload,
} from "lucide-react";
import { PageHeader, SectionHeading, Stat } from "@/components/app/page-header";
import { ProcessingBadge } from "@/components/app/status-badges";
import { TrendChart } from "@/components/app/trend-chart";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Alert, EmptyState } from "@/components/ui/primitives";
import { serverApi } from "@/lib/api/server";
import type { DashboardResponse } from "@/lib/api/types";
import { formatMoney, humanizeAction, percent, relativeTime } from "@/lib/utils";

export const metadata = { title: "Overview" };

export default async function DashboardPage() {
  let dashboard: DashboardResponse | null = null;
  let error: string | null = null;
  try {
    dashboard = await serverApi<DashboardResponse>("/api/v1/dashboard?days=30");
  } catch (caught) {
    error = caught instanceof Error ? caught.message : "Could not load the dashboard.";
  }

  if (!dashboard) {
    return (
      <div className="space-y-6">
        <PageHeader title="Overview" description="Workspace metrics, recent documents and the review queue." />
        <Alert tone="danger" title="Dashboard unavailable">
          {error}
        </Alert>
      </div>
    );
  }

  const { metrics, trend, status_distribution, recent_documents, recent_activity, days } = dashboard;
  const totalStatusCount = status_distribution.reduce((sum, item) => sum + item.count, 0);
  const processingSeconds =
    metrics.avg_processing_ms && metrics.avg_processing_ms > 0
      ? `${(metrics.avg_processing_ms / 1000).toFixed(1)}s`
      : "—";
  const openItems = metrics.pending_review + metrics.failed_processing;
  const needsAttention = metrics.pending_review + metrics.pending_duplicates + metrics.failed_processing;

  return (
    <div className="space-y-6">
      <PageHeader
        eyebrow={
          <>
            <span className="size-1.5 animate-pulse-soft rounded-full bg-pine" /> Live workspace
          </>
        }
        title="Review desk"
        description={`A ${days}-day view of intake, decisions and the exceptions that still need a person.`}
        actions={
          <>
            <Button asChild variant="secondary">
              <Link href="/app/documents">
                <FileStack /> Documents
              </Link>
            </Button>
            <Button asChild>
              <Link href="/app/documents/upload">
                <Plus /> Upload
              </Link>
            </Button>
          </>
        }
      />

      {metrics.total_documents === 0 ? (
        <EmptyState
          icon={<ScanLine />}
          title="No documents yet"
          description="Upload a supplier invoice, receipt or credit note. Processing starts automatically and the result lands in the review queue."
          action={
            <Button asChild>
              <Link href="/app/documents/upload">
                <Upload /> Upload your first document
              </Link>
            </Button>
          }
        />
      ) : (
        <>
          {needsAttention > 0 ? (
            <div className="relative flex flex-col gap-3 overflow-hidden rounded-xl border border-warning/25 bg-gradient-to-r from-warning-soft/80 via-surface to-surface px-4 py-3.5 shadow-soft sm:flex-row sm:items-center sm:justify-between">
              <div className="flex items-start gap-3 sm:items-center">
                <span className="flex size-9 shrink-0 items-center justify-center rounded-lg border border-warning/25 bg-warning-soft text-warning">
                  <ListChecks className="size-4" />
                </span>
                <div>
                  <p className="text-[12.5px] font-semibold text-ink">
                    {needsAttention} item{needsAttention === 1 ? "" : "s"} need attention
                  </p>
                  <p className="mt-0.5 text-[11.5px] text-muted">
                    {metrics.pending_review} awaiting review · {metrics.pending_duplicates} duplicate
                    {metrics.pending_duplicates === 1 ? "" : "s"} open · {metrics.failed_processing} failed
                  </p>
                </div>
              </div>
              <div className="flex shrink-0 items-center gap-2 pl-12 sm:pl-0">
                <Button asChild variant="secondary" size="sm">
                  <Link href="/app/duplicates">Duplicates</Link>
                </Button>
                <Button asChild size="sm">
                  <Link href="/app/review">
                    Open review <ArrowRight />
                  </Link>
                </Button>
              </div>
            </div>
          ) : null}

          <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
            <Stat
              label="Awaiting review"
              value={metrics.pending_review}
              hint={
                metrics.pending_duplicates > 0
                  ? `${metrics.pending_duplicates} duplicate candidate${metrics.pending_duplicates === 1 ? "" : "s"} open`
                  : "No duplicate candidates open"
              }
              icon={<Clock3 />}
              tone={metrics.pending_review > 0 ? "warn" : "good"}
            />
            <Stat
              label="Processed"
              value={metrics.processed_documents}
              hint={`${percent(metrics.processed_documents, metrics.total_documents)}% of ${metrics.total_documents} documents`}
              icon={<CheckCircle2 />}
              tone="good"
            />
            <Stat
              label="Approved"
              value={metrics.approved_documents}
              hint={`${percent(metrics.approved_documents, Math.max(metrics.processed_documents, 1))}% of processed documents`}
              icon={<CheckCircle2 />}
            />
            <Stat
              label="Processing failed"
              value={metrics.failed_processing}
              hint={
                metrics.failed_processing > 0
                  ? "Open a failed document to retry"
                  : "No failed runs in this workspace"
              }
              icon={<AlertTriangle />}
              tone={metrics.failed_processing > 0 ? "bad" : "default"}
            />
          </div>

          <div className="grid gap-4 xl:grid-cols-[1.55fr_1fr]">
            <Card>
              <CardHeader>
                <div>
                  <CardTitle>Intake and approvals</CardTitle>
                  <p className="mt-1 text-[12px] text-muted">
                    Uploaded versus approved documents, last {days} days
                  </p>
                </div>
                <div className="flex items-center gap-2 rounded-full border border-line bg-paper-deep/40 px-2.5 py-1 text-[10.5px] text-muted">
                  <span className="flex items-center gap-1.5">
                    <span className="size-1.5 rounded-full bg-pine" /> Uploaded
                  </span>
                  <span className="h-3 w-px bg-line" />
                  <span className="flex items-center gap-1.5">
                    <span className="size-1.5 rounded-full bg-gold" /> Approved
                  </span>
                </div>
              </CardHeader>
              <CardContent className="pb-3 pt-4">
                <TrendChart data={trend} />
              </CardContent>
              <div className="flex flex-wrap items-center justify-between gap-3 border-t border-line px-5 py-3 text-[11px] text-muted">
                <span className="inline-flex items-center gap-1.5">
                  <Timer className="size-3.5" />
                  Average processing: <span className="font-medium text-ink-soft">{processingSeconds}</span>
                </span>
                <span className="inline-flex items-center gap-1.5">
                  <ScanLine className="size-3.5" />
                  Active runs: <span className="font-medium text-ink-soft">{metrics.active_processing}</span>
                </span>
              </div>
            </Card>

            <Card>
              <CardHeader>
                <div>
                  <CardTitle>Status composition</CardTitle>
                  <p className="mt-1 text-[12px] text-muted">Where every document currently sits</p>
                </div>
                <Badge variant="outline">{totalStatusCount} total</Badge>
              </CardHeader>
              <CardContent className="space-y-4">
                <div
                  className="flex h-2.5 w-full overflow-hidden rounded-full bg-paper-deep shadow-[inset_0_1px_2px_rgb(27_42_36/0.08)]"
                  role="img"
                  aria-label="Document status distribution"
                >
                  {status_distribution.map((status) => {
                    const width = totalStatusCount ? (status.count / totalStatusCount) * 100 : 0;
                    const tone =
                      status.status === "approved"
                        ? "bg-pine"
                        : status.status === "review_required" || status.status === "in_review"
                          ? "bg-gold"
                          : status.status === "failed" || status.status === "rejected"
                            ? "bg-danger"
                            : "bg-muted";
                    if (width <= 0) return null;
                    return (
                      <span
                        key={status.status}
                        title={`${status.label}: ${status.count}`}
                        className={`h-full ${tone} border-r border-surface/60 last:border-r-0`}
                        style={{ width: `${width}%` }}
                      />
                    );
                  })}
                </div>
                <div className="space-y-1">
                  {status_distribution.map((status) => {
                    const tone =
                      status.status === "approved"
                        ? "bg-pine"
                        : status.status === "review_required" || status.status === "in_review"
                          ? "bg-gold"
                          : status.status === "failed" || status.status === "rejected"
                            ? "bg-danger"
                            : "bg-muted";
                    return (
                      <div
                        key={status.status}
                        className="-mx-1.5 flex items-center gap-2 rounded-lg px-1.5 py-1.5 text-[11.5px] transition-colors hover:bg-paper-deep/40"
                      >
                        <span className={`size-2 shrink-0 rounded-full ${tone}`} />
                        <span className="flex-1 text-ink-soft">{status.label}</span>
                        <span className="numeric font-semibold text-ink">{status.count}</span>
                        <span className="numeric w-9 text-right text-[10.5px] text-muted">
                          {percent(status.count, totalStatusCount)}%
                        </span>
                      </div>
                    );
                  })}
                </div>
                <div
                  className={
                    openItems > 0
                      ? "rounded-lg border border-warning/25 bg-warning-soft/50 p-3"
                      : "rounded-lg border border-line bg-paper-deep/40 p-3"
                  }
                >
                  <div className="flex items-center justify-between">
                    <span className="text-[11px] text-muted">Decision pressure</span>
                    <span className="text-[11px] font-semibold text-ink-soft">
                      {openItems > 0 ? `${openItems} open item${openItems === 1 ? "" : "s"}` : "All clear"}
                    </span>
                  </div>
                  <p className="mt-1.5 text-[10.5px] leading-relaxed text-muted">
                    {openItems > 0
                      ? "Review items and failed runs are the two queues that need a human."
                      : "Nothing is waiting on a person right now."}
                  </p>
                </div>
              </CardContent>
            </Card>
          </div>

          <div className="grid gap-4 xl:grid-cols-[1.55fr_1fr]">
            <Card className="overflow-hidden">
              <CardHeader className="pb-3">
                <SectionHeading
                  title="Recent documents"
                  description="Newest intake across this workspace"
                  action={
                    <Button asChild variant="ghost" size="sm">
                      <Link href="/app/documents">
                        View all <ArrowRight />
                      </Link>
                    </Button>
                  }
                />
              </CardHeader>
              <div className="overflow-x-auto">
                <table className="w-full min-w-[620px] border-collapse text-left">
                  <thead>
                    <tr className="border-y border-line bg-paper-deep/30 text-[9.5px] uppercase tracking-[0.12em] text-muted">
                      <th className="px-5 py-2.5 font-semibold">Document</th>
                      <th className="px-3 py-2.5 font-semibold">Type</th>
                      <th className="px-3 py-2.5 text-right font-semibold">Total</th>
                      <th className="px-3 py-2.5 font-semibold">Status</th>
                      <th className="px-5 py-2.5 text-right font-semibold">Received</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-line/80">
                    {recent_documents.slice(0, 6).map((document) => (
                      <tr key={document.id} className="group transition-colors hover:bg-paper-deep/30">
                        <td className="px-5 py-3">
                          <Link href={`/app/documents/${document.id}`} className="flex min-w-0 items-center gap-3">
                            <span className="flex size-8 shrink-0 items-center justify-center rounded-lg border border-line bg-paper text-muted transition-colors group-hover:border-pine/30 group-hover:bg-success-soft group-hover:text-pine">
                              <FileText className="size-3.5" />
                            </span>
                            <span className="min-w-0">
                              <span className="block max-w-[240px] truncate text-[12px] font-medium text-ink group-hover:text-pine">
                                {document.vendor_name ?? document.filename}
                              </span>
                              <span className="mt-0.5 block max-w-[240px] truncate text-[10.5px] text-muted">
                                {document.document_number ?? document.filename}
                              </span>
                            </span>
                          </Link>
                        </td>
                        <td className="px-3 py-3 text-[11px] text-muted">{document.document_type_label}</td>
                        <td className="px-3 py-3 text-right text-[11.5px] font-medium numeric text-ink-soft">
                          {formatMoney(document.total_amount, document.currency)}
                        </td>
                        <td className="px-3 py-3">
                          <ProcessingBadge
                            status={document.processing_status}
                            label={document.processing_status_label}
                          />
                        </td>
                        <td className="px-5 py-3 text-right text-[10.5px] text-muted">
                          {relativeTime(document.created_at)}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </Card>

            <Card>
              <CardHeader>
                <SectionHeading
                  title="Recent activity"
                  description="Append-only workspace history"
                  action={
                    <Button asChild variant="ghost" size="sm">
                      <Link href="/app/activity">
                        All <ArrowUpRight />
                      </Link>
                    </Button>
                  }
                />
              </CardHeader>
              <CardContent className="pt-2">
                <div className="relative space-y-0">
                  {recent_activity.slice(0, 7).map((event, index) => (
                    <div key={event.id} className="relative flex gap-3 pb-4 last:pb-0">
                      {index < Math.min(recent_activity.length, 7) - 1 ? (
                        <span className="absolute left-[5px] top-4 h-full w-px bg-line" aria-hidden />
                      ) : null}
                      <span className="relative mt-1.5 size-[11px] shrink-0 rounded-full border-2 border-surface bg-line-strong ring-1 ring-line" />
                      <div className="min-w-0 flex-1">
                        <p className="text-[11.5px] leading-snug text-ink-soft">
                          {humanizeAction(event.action)}
                        </p>
                        <p className="mt-0.5 truncate text-[10px] text-muted">
                          {event.actor_name ?? "System"} · {relativeTime(event.created_at)}
                        </p>
                      </div>
                    </div>
                  ))}
                  {recent_activity.length === 0 ? (
                    <p className="py-6 text-center text-[11.5px] text-muted">No activity recorded yet.</p>
                  ) : null}
                </div>
              </CardContent>
            </Card>
          </div>

          <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
            <QuickAction
              href="/app/review"
              icon={<Clock3 />}
              title="Work the review queue"
              description="One document at a time, with fields, evidence and a next item."
              count={metrics.pending_review}
            />
            <QuickAction
              href="/app/duplicates"
              icon={<CopyCheck />}
              title="Resolve duplicate candidates"
              description="Compare the two records and confirm, dismiss or defer."
              count={metrics.pending_duplicates}
            />
            <QuickAction
              href="/app/exports"
              icon={<Download />}
              title="Export approved data"
              description="Build a CSV from the rows currently in this workspace."
            />
          </div>
        </>
      )}
    </div>
  );
}

function QuickAction({
  href,
  icon,
  title,
  description,
  count,
}: {
  href: string;
  icon: React.ReactNode;
  title: string;
  description: string;
  count?: number;
}) {
  return (
    <Link
      href={href}
      data-spotlight
      className="group spotlight spotlight-shadow relative flex items-center gap-4 overflow-hidden rounded-xl border border-line bg-surface p-4 transition-all hover:-translate-y-0.5 hover:border-line-strong hover:shadow-lift"
    >
      <span className="flex size-10 shrink-0 items-center justify-center rounded-lg border border-line bg-paper text-pine transition-colors group-hover:border-pine/30 group-hover:bg-success-soft [&_svg]:size-4">
        {icon}
      </span>
      <span className="min-w-0 flex-1">
        <span className="flex items-center gap-2">
          <span className="text-[12.5px] font-semibold text-ink">{title}</span>
          {count !== undefined && count > 0 ? (
            <span className="rounded-full bg-amber-soft px-1.5 py-0.5 text-[9.5px] font-semibold text-amber">
              {count}
            </span>
          ) : null}
        </span>
        <span className="mt-0.5 block text-[10.5px] leading-relaxed text-muted">{description}</span>
      </span>
      <span className="flex size-8 shrink-0 items-center justify-center rounded-full border border-line bg-paper text-muted transition-all duration-200 group-hover:border-pine group-hover:bg-pine group-hover:text-white">
        <ArrowRight className="size-3.5 transition-transform duration-200 group-hover:translate-x-0.5" />
      </span>
    </Link>
  );
}
