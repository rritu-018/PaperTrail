import Link from "next/link";
import type { ReactNode } from "react";
import {
  AlertTriangle,
  ArrowLeft,
  ArrowRight,
  BadgeCheck,
  Building2,
  CopyCheck,
  Download,
  History,
  LogIn,
  LogOut,
  Pencil,
  RefreshCw,
  ScanLine,
  Settings,
  ShieldAlert,
  Trash2,
  UploadCloud,
  Users,
  XCircle,
} from "lucide-react";
import { PageHeader, SectionHeading, Stat } from "@/components/app/page-header";
import { ReviewBadge } from "@/components/app/status-badges";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader } from "@/components/ui/card";
import { Alert, EmptyState } from "@/components/ui/primitives";
import { serverApi } from "@/lib/api/server";
import type { ActivityResponse, AuditEvent } from "@/lib/api/types";
import { formatDateTime, humanizeAction, relativeTime } from "@/lib/utils";

export const dynamic = "force-dynamic";

export const metadata = { title: "Activity" };

const PAGE_SIZE = 50;

type SearchParams = Promise<Record<string, string | string[] | undefined>>;

function first(value: string | string[] | undefined) {
  return Array.isArray(value) ? value[0] : value;
}

export default async function ActivityPage({ searchParams }: { searchParams: SearchParams }) {
  const params = await searchParams;
  const page = Math.max(1, Number.parseInt(first(params.page) ?? "1", 10) || 1);
  const offset = (page - 1) * PAGE_SIZE;

  let activity: ActivityResponse | null = null;
  let error: string | null = null;
  try {
    activity = await serverApi<ActivityResponse>(
      `/api/v1/activity?limit=${PAGE_SIZE}&offset=${offset}`,
    );
  } catch (caught) {
    error = caught instanceof Error ? caught.message : "Could not load the activity log.";
  }

  const events = activity?.items ?? [];
  const actors = new Set(events.map((event) => event.actor_name ?? "System")).size;
  const entityTypes = new Set(events.map((event) => event.entity_type)).size;
  const hasMore = events.length === PAGE_SIZE;
  const groups = groupByDay(events);

  return (
    <div className="space-y-5">
      <PageHeader
        eyebrow={
          <>
            <History className="size-3" /> Append-only history
          </>
        }
        title="Activity"
        description="Every sign-in, upload, correction, approval, export and membership change is recorded. Events cannot be edited or deleted."
      />

      {error ? (
        <Alert tone="danger" title="Could not load the activity log">
          {error}
        </Alert>
      ) : null}

      {activity ? (
        <>
          <div className="grid gap-3 sm:grid-cols-3">
            <Stat label="Events on this page" value={events.length} hint={`Page ${page} · ${PAGE_SIZE} per page`} icon={<History />} />
            <Stat label="People involved" value={actors} hint="Distinct actors in this window" icon={<Users />} />
            <Stat label="Record types" value={entityTypes} hint="Distinct entity kinds touched" icon={<Building2 />} />
          </div>

          <Alert tone="neutral" title="Audit integrity">
            Audit rows are written inside the same database transaction as the change they describe,
            and a database trigger rejects updates and deletes. Metadata such as override reasons and
            waived counts is preserved with the acting user.
          </Alert>

          {events.length === 0 ? (
            <EmptyState
              icon={<History />}
              title={page > 1 ? "No further activity" : "No activity recorded yet"}
              description={
                page > 1
                  ? "This page is past the end of the log."
                  : "Sign in, upload a document, or make a review decision and it will appear here."
              }
              action={
                page > 1 ? (
                  <Button asChild variant="secondary">
                    <Link href="/app/activity">First page</Link>
                  </Button>
                ) : (
                  <Button asChild>
                    <Link href="/app/documents/upload">
                      <UploadCloud /> Upload a document
                    </Link>
                  </Button>
                )
              }
            />
          ) : (
            <Card className="overflow-hidden">
              <CardHeader className="border-b border-line pb-3">
                <SectionHeading
                  title="Event stream"
                  description="Newest first. Times are shown in your local timezone."
                />
              </CardHeader>
              <CardContent className="space-y-6 p-0">
                {groups.map((group) => (
                  <div key={group.day} className="px-5 pt-5 first:pt-4">
                    <div className="sticky top-16 z-10 -mx-5 mb-3 flex items-center gap-2 bg-surface/95 px-5 py-1.5 backdrop-blur">
                      <span className="text-[10px] font-semibold uppercase tracking-[0.14em] text-muted">
                        {group.label}
                      </span>
                      <span className="h-px flex-1 bg-line" />
                      <span className="text-[10px] text-muted">{group.events.length} event{group.events.length === 1 ? "" : "s"}</span>
                    </div>
                    <ol className="relative space-y-0">
                      {group.events.map((event, index) => (
                        <ActivityRow
                          key={event.id}
                          event={event}
                          isLast={index === group.events.length - 1}
                        />
                      ))}
                    </ol>
                  </div>
                ))}
              </CardContent>
            </Card>
          )}

          {events.length > 0 ? (
            <div className="flex items-center justify-between">
              <p className="text-[10.5px] text-muted">
                Showing events {offset + 1}–{offset + events.length}
              </p>
              <nav className="flex items-center gap-2" aria-label="Activity pagination">
                <Button asChild variant="secondary" size="sm" disabled={page <= 1}>
                  {page <= 1 ? (
                    <span aria-hidden>
                      <ArrowLeft /> Newer
                    </span>
                  ) : (
                    <Link href={`/app/activity?page=${page - 1}`}>
                      <ArrowLeft /> Newer
                    </Link>
                  )}
                </Button>
                <Button asChild variant="secondary" size="sm" disabled={!hasMore}>
                  {hasMore ? (
                    <Link href={`/app/activity?page=${page + 1}`}>
                      Older <ArrowRight />
                    </Link>
                  ) : (
                    <span aria-hidden>
                      Older <ArrowRight />
                    </span>
                  )}
                </Button>
              </nav>
            </div>
          ) : null}
        </>
      ) : null}
    </div>
  );
}

function ActivityRow({ event, isLast }: { event: AuditEvent; isLast: boolean }) {
  const href = entityHref(event);
  const reason =
    typeof event.metadata?.reason === "string"
      ? event.metadata.reason
      : typeof event.metadata?.override_reason === "string"
        ? event.metadata.override_reason
        : null;
  const detail = detailLine(event);

  return (
    <li className="group relative flex gap-3 rounded-lg pb-5 transition-colors last:pb-0 hover:bg-paper-deep/20">
      {!isLast ? <span className="absolute left-[13px] top-8 h-full w-px bg-line" aria-hidden /> : null}
      <span className="relative z-10 mt-0.5 flex size-[27px] shrink-0 items-center justify-center rounded-full border border-line bg-paper text-muted [&_svg]:size-3">
        {actionIcon(event.action)}
      </span>
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <p className="text-[12.5px] font-medium text-ink-soft">{humanizeAction(event.action)}</p>
          <span className="text-[10px] text-muted" title={formatDateTime(event.created_at)}>
            {relativeTime(event.created_at)}
          </span>
        </div>
        <p className="mt-0.5 text-[10.5px] text-muted">
          {event.actor_name ?? "System"} · <span className="font-mono text-[10px]">{event.action}</span>
          <span className="text-line-strong"> · </span>
          <span className="capitalize">{event.entity_type}</span>
        </p>
        {detail ? (
          <p className="mt-1.5 flex flex-wrap items-center gap-1.5 text-[10.5px] text-ink-soft">
            {detail}
          </p>
        ) : null}
        {reason ? (
          <p className="mt-1.5 rounded border border-line bg-paper-deep/40 px-2 py-1.5 text-[10.5px] italic leading-relaxed text-ink-soft">
            “{reason}”
          </p>
        ) : null}
        {href ? (
          <Link
            href={href}
            className="mt-1.5 inline-flex items-center gap-1 text-[10px] text-pine hover:underline"
          >
            Open record <ArrowRight className="size-2.5" />
          </Link>
        ) : null}
      </div>
    </li>
  );
}

function detailLine(event: AuditEvent) {
  const metadata = event.metadata ?? {};
  const pieces: ReactNode[] = [];

  if (typeof metadata.waived_count === "number" && metadata.waived_count > 0) {
    pieces.push(
      <Badge key="waived" variant="warning" className="py-0 text-[9px]">
        {metadata.waived_count} critical waived
      </Badge>,
    );
  }
  if (typeof metadata.from === "string" && typeof metadata.to === "string") {
    pieces.push(
      <span key="role" className="inline-flex items-center gap-1">
        <ReviewBadge status="in_review" label={String(metadata.from)} />
        <ArrowRight className="size-2.5 text-muted" />
        <ReviewBadge status="approved" label={String(metadata.to)} />
      </span>,
    );
  }
  if (typeof metadata.status === "string") {
    pieces.push(
      <Badge key="status" variant="outline" className="py-0 text-[9px] capitalize">
        {metadata.status.replace(/_/g, " ")}
      </Badge>,
    );
  }
  if (typeof metadata.format === "string") {
    pieces.push(
      <Badge key="format" variant="outline" className="py-0 text-[9px] uppercase">
        {metadata.format}
      </Badge>,
    );
  }
  if (typeof metadata.role === "string" && typeof metadata.to !== "string") {
    pieces.push(
      <Badge key="member-role" variant="outline" className="py-0 text-[9px] capitalize">
        {metadata.role}
      </Badge>,
    );
  }
  if (Array.isArray(metadata.changed) && metadata.changed.length > 0) {
    pieces.push(
      <span key="changed" className="text-muted">
        changed: {metadata.changed.map((item) => String(item)).join(", ")}
      </span>,
    );
  }
  if (typeof metadata.field_key === "string") {
    pieces.push(
      <span key="field" className="font-mono text-[10px] text-muted">
        {metadata.field_key}
      </span>,
    );
  }
  if (typeof metadata.override === "boolean" && metadata.override === true) {
    pieces.push(
      <Badge key="override" variant="danger" className="py-0 text-[9px]">
        override
      </Badge>,
    );
  }

  return pieces.length > 0 ? pieces : null;
}

function entityHref(event: AuditEvent) {
  if (!event.entity_id) return null;
  switch (event.entity_type) {
    case "document":
      return `/app/documents/${event.entity_id}`;
    case "duplicate":
      return "/app/duplicates";
    case "export":
      return "/app/exports";
    case "member":
      return "/app/settings/members";
    case "workspace":
      return "/app/settings";
    default:
      return null;
  }
}

function actionIcon(action: string) {
  if (action.startsWith("auth.login")) return <LogIn />;
  if (action.startsWith("auth.logout")) return <LogOut />;
  if (action.startsWith("document.uploaded")) return <UploadCloud />;
  if (action.startsWith("processing.failed")) return <AlertTriangle />;
  if (action.startsWith("processing.")) return <ScanLine />;
  if (action.startsWith("review.approved")) return <BadgeCheck />;
  if (action.startsWith("review.rejected")) return <XCircle />;
  if (action.includes("correction") || action.includes("field")) return <Pencil />;
  if (action.includes("validation_rerun")) return <RefreshCw />;
  if (action.includes("critical_override")) return <ShieldAlert />;
  if (action.startsWith("document.deleted")) return <Trash2 />;
  if (action.startsWith("duplicate.")) return <CopyCheck />;
  if (action.startsWith("export.")) return <Download />;
  if (action.startsWith("settings.")) return <Settings />;
  if (action.startsWith("member.")) return <Users />;
  if (action.startsWith("workspace.")) return <Building2 />;
  return <History />;
}

function groupByDay(events: AuditEvent[]) {
  const groups: { day: string; label: string; events: AuditEvent[] }[] = [];
  for (const event of events) {
    const date = new Date(event.created_at);
    const day = Number.isNaN(date.getTime()) ? event.created_at.slice(0, 10) : toDayKey(date);
    const label = Number.isNaN(date.getTime())
      ? event.created_at.slice(0, 10)
      : date.toLocaleDateString("en-US", { weekday: "long", month: "long", day: "numeric", year: "numeric" });
    const existing = groups[groups.length - 1];
    if (existing && existing.day === day) existing.events.push(event);
    else groups.push({ day, label, events: [event] });
  }
  return groups;
}

function toDayKey(date: Date) {
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}
