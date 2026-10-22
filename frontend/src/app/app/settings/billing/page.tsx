import Link from "next/link";
import type { ReactNode } from "react";
import {
  ArrowRight,
  BadgeCheck,
  Check,
  CreditCard,
  FileStack,
  HardDrive,
  Info,
  Minus,
  ShieldCheck,
  Sparkles,
} from "lucide-react";
import { PageHeader, SectionHeading } from "@/components/app/page-header";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Alert } from "@/components/ui/primitives";
import { requireSession, serverApi } from "@/lib/api/server";
import type { DashboardResponse, WorkspaceSettings } from "@/lib/api/types";

export const dynamic = "force-dynamic";

export const metadata = { title: "Plan & billing" };

const included = [
  "Private upload with server-side magic-byte verification",
  "OCR pipeline (pdftotext, pdftoppm, tesseract) plus deterministic rules extraction",
  "Arithmetic, date, currency and confidence validation",
  "Human review with a correction history and reasoned critical overrides",
  "Duplicate detection desk with confirm, dismiss and defer",
  "Worker-generated CSV exports with formula-injection guards",
  "Append-only audit log for every decision",
  "Workspace roles with API-enforced permissions",
];

const notIncluded = [
  ["Payment processing", "No processor is connected and no card is ever collected."],
  ["Invoices and receipts", "This build does not issue billing documents."],
  ["Seat enforcement", "Membership is managed manually; nothing meters seats."],
  ["Uptime or support SLA", "No availability target or support commitment is offered."],
  ["Compliance certifications", "No SOC 2, ISO 27001 or GDPR certification is claimed."],
  ["Metered usage billing", "Document and export volumes are not priced here."],
];

export default async function BillingPage() {
  const session = await requireSession();

  let settings: WorkspaceSettings | null = null;
  let dashboard: DashboardResponse | null = null;
  let error: string | null = null;
  try {
    [settings, dashboard] = await Promise.all([
      serverApi<WorkspaceSettings>("/api/v1/settings"),
      serverApi<DashboardResponse>("/api/v1/dashboard?days=30"),
    ]);
  } catch (caught) {
    error = caught instanceof Error ? caught.message : "Could not load billing information.";
  }

  const activeMembership =
    session.memberships.find((membership) => membership.workspace_id === session.active_workspace_id) ??
    session.memberships[0];

  return (
    <div className="space-y-5">
      <PageHeader
        eyebrow={
          <>
            <CreditCard className="size-3" /> Plan &amp; billing
          </>
        }
        title="Plan & billing"
        description="An honest account of what this deployment includes and what it does not. Nothing on this page charges money."
      />

      {error ? (
        <Alert tone="danger" title="Could not load billing information">
          {error}
        </Alert>
      ) : null}

      {settings && dashboard ? (
        <>
          <Alert tone="warning" icon={<Info />} title="Billing is informational only">
            PaperTrail is running as a self-hosted deployment. There is no payment processor, no
            subscription state and no upgrade flow wired into this build. The panel below reports
            workspace usage so an operator can size a deployment — it is not an invoice.
          </Alert>

          <div className="grid gap-5 xl:grid-cols-[minmax(0,1.2fr)_minmax(300px,0.8fr)] xl:items-start">
            <div className="space-y-5">
              <Card className="overflow-hidden">
                <div className="flex flex-col gap-4 border-b border-line bg-forest/[0.03] p-5 sm:flex-row sm:items-start sm:justify-between">
                  <div>
                    <div className="flex items-center gap-2">
                      <Badge variant="dark">Current deployment</Badge>
                      {activeMembership?.is_demo ? <Badge variant="accent">Demo workspace</Badge> : null}
                    </div>
                    <h2 className="mt-3 font-display text-2xl font-semibold tracking-[-0.02em] text-ink">
                      Self-hosted reference deployment
                    </h2>
                    <p className="mt-1.5 max-w-lg text-[12px] leading-relaxed text-muted">
                      {settings.workspace_name} · {activeMembership?.role ?? settings.role} access.
                      Software is self-operated; there is no vendor account or card on file.
                    </p>
                  </div>
                  <div className="shrink-0 rounded-xl border border-line bg-surface px-4 py-3 text-right">
                    <p className="text-[10px] uppercase tracking-[0.12em] text-muted">Price</p>
                    <p className="mt-1 font-display text-xl font-semibold text-ink">Not priced here</p>
                  </div>
                </div>
                <CardContent className="grid gap-3 sm:grid-cols-3">
                  <UsageStat label="Documents" value={dashboard.metrics.total_documents} icon={<FileStack />} />
                  <UsageStat label="Processed" value={dashboard.metrics.processed_documents} icon={<Sparkles />} />
                  <UsageStat label="Approved" value={dashboard.metrics.approved_documents} icon={<BadgeCheck />} />
                </CardContent>
                <div className="flex flex-wrap items-center gap-2 border-t border-line px-5 py-3">
                  <Button asChild variant="secondary" size="sm">
                    <Link href="/app/settings">
                      Workspace settings <ArrowRight />
                    </Link>
                  </Button>
                  <Button asChild variant="ghost" size="sm">
                    <Link href="/app/activity">
                      Usage audit <ArrowRight />
                    </Link>
                  </Button>
                </div>
              </Card>

              <Card>
                <CardHeader>
                  <SectionHeading
                    title="What this build includes"
                    description="Scope as implemented today, not a roadmap promise."
                  />
                </CardHeader>
                <CardContent className="grid gap-2.5 sm:grid-cols-2">
                  {included.map((item) => (
                    <div key={item} className="flex items-start gap-2.5">
                      <span className="mt-0.5 flex size-4 shrink-0 items-center justify-center rounded-full bg-success-soft text-success">
                        <Check className="size-2.5" strokeWidth={3} />
                      </span>
                      <p className="text-[11.5px] leading-relaxed text-ink-soft">{item}</p>
                    </div>
                  ))}
                </CardContent>
              </Card>

              <Card>
                <CardHeader>
                  <SectionHeading
                    title="What is not included"
                    description="Stated plainly so nothing here implies a capability that does not exist."
                  />
                </CardHeader>
                <CardContent className="divide-y divide-line/70">
                  {notIncluded.map(([label, note]) => (
                    <div key={label} className="flex items-start gap-3 py-2.5 first:pt-0 last:pb-0">
                      <span className="mt-0.5 flex size-4 shrink-0 items-center justify-center rounded-full bg-paper-deep text-muted">
                        <Minus className="size-2.5" strokeWidth={3} />
                      </span>
                      <div>
                        <p className="text-[11.5px] font-medium text-ink-soft">{label}</p>
                        <p className="mt-0.5 text-[10.5px] leading-relaxed text-muted">{note}</p>
                      </div>
                    </div>
                  ))}
                </CardContent>
              </Card>
            </div>

            <div className="space-y-5">
              <Card>
                <CardHeader>
                  <CardTitle className="flex items-center gap-2">
                    <HardDrive className="size-3.5 text-pine" /> Deployment facts
                  </CardTitle>
                </CardHeader>
                <CardContent className="space-y-3">
                  <InfoRow label="Storage backend" value={settings.storage_backend} />
                  <InfoRow
                    label="Extraction"
                    value={settings.provider.mode === "ai" ? `AI · ${settings.provider.model ?? settings.provider.label}` : "Deterministic rules"}
                  />
                  <InfoRow label="Workspace" value={settings.workspace_id} mono />
                </CardContent>
              </Card>

              <Card>
                <CardHeader>
                  <CardTitle className="flex items-center gap-2">
                    <ShieldCheck className="size-3.5 text-pine" /> Operator notes
                  </CardTitle>
                </CardHeader>
                <CardContent className="space-y-2.5 text-[10.5px] leading-relaxed text-muted">
                  <p>
                    Costs depend entirely on where this is hosted: database size, object storage volume
                    and optional AI provider usage. The application does not report or estimate them.
                  </p>
                  <p>
                    Retention, backups and access control are the operator&apos;s responsibility in a
                    self-hosted deployment. See the privacy notice for the data-handling model.
                  </p>
                  <Button asChild variant="link" size="sm" className="h-auto px-0">
                    <Link href="/privacy#compliance">
                      Read the honest compliance statement <ArrowRight />
                    </Link>
                  </Button>
                </CardContent>
              </Card>
            </div>
          </div>
        </>
      ) : null}
    </div>
  );
}

function UsageStat({ label, value, icon }: { label: string; value: number; icon: ReactNode }) {
  return (
    <div className="rounded-lg border border-line bg-paper-deep/25 px-3.5 py-3">
      <div className="flex items-center justify-between">
        <p className="text-[10px] uppercase tracking-[0.12em] text-muted">{label}</p>
        <span className="text-muted [&_svg]:size-3.5">{icon}</span>
      </div>
      <p className="mt-2 font-display text-xl font-semibold numeric text-ink">{value}</p>
    </div>
  );
}

function InfoRow({ label, value, mono = false }: { label: string; value: string; mono?: boolean }) {
  return (
    <div className="flex items-start justify-between gap-3 border-b border-line/60 pb-2.5 last:border-0 last:pb-0">
      <span className="shrink-0 text-[10.5px] uppercase tracking-[0.1em] text-muted">{label}</span>
      <span
        className={`break-all text-right text-[11px] text-ink-soft ${mono ? "font-mono text-[10px]" : "font-medium"}`}
      >
        {value}
      </span>
    </div>
  );
}
