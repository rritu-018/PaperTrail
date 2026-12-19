import {
  AlertTriangle,
  Check,
  CheckCircle2,
  ChevronRight,
  FileText,
  History,
  MoreHorizontal,
  ShieldCheck,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { cn } from "@/lib/utils";

export function ProductPreview({ className }: { className?: string }) {
  return (
    <div className={cn("relative", className)}>
      <div className="absolute -inset-6 rounded-[2rem] bg-[radial-gradient(ellipse_at_top_right,rgba(122,162,247,0.14),transparent_60%)] blur-xl" />
      <div className="relative overflow-hidden rounded-2xl border border-line-strong/80 bg-surface shadow-lift">
        <div className="flex h-11 items-center justify-between border-b border-line bg-[#f7f4ec] px-3.5">
          <div className="flex items-center gap-1.5">
            <span className="size-2.5 rounded-full bg-[#ae463a]" />
            <span className="size-2.5 rounded-full bg-[#b96a2f]" />
            <span className="size-2.5 rounded-full bg-[#2f6f50]" />
          </div>
          <div className="flex items-center gap-1.5 rounded-md border border-line bg-surface px-2.5 py-1 text-[9.5px] text-muted">
            <ShieldCheck className="size-2.5 text-pine" />
            app.papertrail.local / review
          </div>
          <div className="w-10" />
        </div>

        <div className="grid grid-cols-[132px_1fr] sm:grid-cols-[148px_1fr]">
          <div className="hidden border-r border-line bg-[#f2eee3] px-3 py-4 text-[#6f6b61] sm:block">
            <div className="flex items-center gap-1.5 px-1.5">
              <span className="flex size-5 items-center justify-center rounded bg-white/10 text-[9px] font-semibold text-[#1b2a24]">
                HP
              </span>
              <div className="min-w-0">
                <p className="truncate text-[9px] font-medium text-[#1b2a24]">Harbor &amp; Pine</p>
                <p className="text-[8px] text-[#6c7a72]">Demo workspace</p>
              </div>
            </div>
            <div className="mt-5 space-y-0.5">
              {[
                { label: "Overview", active: false },
                { label: "Documents", active: false },
                { label: "Review", active: true, count: "3" },
                { label: "Duplicates", active: false, count: "1" },
                { label: "Exports", active: false },
                { label: "Activity", active: false },
              ].map((item) => (
                <div
                  key={item.label}
                  className={cn(
                    "flex items-center justify-between rounded px-1.5 py-1.5 text-[9.5px]",
                    item.active ? "bg-white/10 text-[#1b2a24]" : "text-[#6c7a72]",
                  )}
                >
                  <span>{item.label}</span>
                  {item.count ? (
                    <span className="rounded-full bg-[#c99a4b]/20 px-1.5 text-[8px] text-[#c99a4b]">
                      {item.count}
                    </span>
                  ) : null}
                </div>
              ))}
            </div>
            <div className="mt-6 border-t border-white/10 pt-3">
              <div className="flex items-center gap-1.5 text-[9px] text-[#6c7a72]">
                <span className="size-1.5 animate-pulse-soft rounded-full bg-[#2f6f50]" />
                Worker online
              </div>
              <p className="mt-1.5 text-[8px] leading-relaxed text-[#6c7a72]">
                Deterministic rules extractor
              </p>
            </div>
          </div>

          <div className="min-w-0 bg-[#f7f4ec]">
            <div className="flex items-center justify-between border-b border-line bg-surface px-4 py-2.5">
              <div className="flex items-center gap-2">
                <span className="text-[10.5px] font-medium text-ink">Review queue</span>
                <Badge variant="warning" className="px-1.5 py-0 text-[8.5px]">
                  3 waiting
                </Badge>
              </div>
              <div className="flex items-center gap-1.5 text-[9px] text-muted">
                <span className="rounded border border-line bg-surface px-1.5 py-0.5">Skip</span>
                <span className="rounded bg-[#f2eee3] px-1.5 py-0.5 text-[#6f6b61]">Approve</span>
              </div>
            </div>

            <div className="grid gap-0 lg:grid-cols-[1.02fr_1fr]">
              <div className="border-b border-line p-3.5 lg:border-b-0 lg:border-r">
                <div className="mx-auto max-w-[230px] rounded-md border border-[#e2dccd] bg-[#fffdf8] p-3 shadow-[0_10px_30px_-20px_rgba(0,0,0,0.5)]">
                  <div className="flex items-start justify-between">
                    <div>
                      <p className="font-display text-[11px] font-semibold leading-tight text-[#1b2a24]">
                        Meridian Freight Ltd.
                      </p>
                      <p className="text-[7.5px] uppercase tracking-[0.12em] text-[#6c7a72]">
                        Supplier invoice
                      </p>
                    </div>
                    <span className="rounded-[2px] border border-[#ae463a]/30 bg-[#f8e3df] px-1.5 py-0.5 text-[7px] font-semibold uppercase tracking-wide text-[#ae463a]">
                      Review
                    </span>
                  </div>
                  <div className="mt-3 space-y-1 border-y border-[#e2dccd] py-2 text-[7.5px] text-[#6f6b61]">
                    <div className="flex justify-between">
                      <span>Invoice no.</span>
                      <span className="font-medium text-[#1b2a24]">INV-77120</span>
                    </div>
                    <div className="flex justify-between">
                      <span>Issued</span>
                      <span className="font-medium text-[#1b2a24]">10 Oct 2026</span>
                    </div>
                    <div className="flex justify-between">
                      <span>Due</span>
                      <span className="font-medium text-[#1b2a24]">24 Oct 2026</span>
                    </div>
                  </div>
                  <div className="mt-2 space-y-1.5 text-[7.5px]">
                    <div className="flex justify-between border-b border-dashed border-[#e2dccd] pb-1">
                      <span className="text-[#6f6b61]">LTL freight, 3 pallets</span>
                      <span className="font-medium text-[#1b2a24]">1,200.00</span>
                    </div>
                    <div className="flex justify-between text-[#6f6b61]">
                      <span>Subtotal</span>
                      <span>1,200.00</span>
                    </div>
                    <div className="flex justify-between text-[#6f6b61]">
                      <span>Tax</span>
                      <span>96.00</span>
                    </div>
                    <div className="flex justify-between border-t border-[#e2dccd] pt-1 text-[9px] font-semibold text-[#1b2a24]">
                      <span>Total due</span>
                      <span>1,350.00</span>
                    </div>
                  </div>
                  <div className="mt-3 flex items-center gap-1 text-[6.5px] text-[#6c7a72]">
                    <FileText className="size-2" /> 1 of 1 page · PDF
                  </div>
                </div>
              </div>

              <div className="p-3.5">
                <div className="flex items-center justify-between">
                  <span className="text-[9px] font-semibold uppercase tracking-[0.14em] text-muted">
                    Extracted fields
                  </span>
                  <MoreHorizontal className="size-3 text-muted" />
                </div>
                <div className="mt-2 space-y-1">
                  {[
                    { label: "Vendor", value: "Meridian Freight Ltd.", confidence: "96%", tone: "ok" },
                    { label: "Invoice no.", value: "INV-77120", confidence: "94%", tone: "ok" },
                    { label: "Issued", value: "2026-10-10", confidence: "91%", tone: "ok" },
                    { label: "Subtotal", value: "1,200.00", confidence: "95%", tone: "ok" },
                    { label: "Tax", value: "96.00", confidence: "93%", tone: "ok" },
                    {
                      label: "Total",
                      value: "1,296.00",
                      confidence: "corrected",
                      tone: "edited",
                    },
                  ].map((field) => (
                    <div
                      key={field.label}
                      className="group flex items-center justify-between gap-2 rounded border border-transparent px-1.5 py-1 hover:border-line hover:bg-surface"
                    >
                      <div className="min-w-0">
                        <p className="text-[7.5px] text-muted">{field.label}</p>
                        <p className="truncate text-[9px] font-medium text-ink">{field.value}</p>
                      </div>
                      <span
                        className={cn(
                          "shrink-0 rounded-full px-1.5 py-0.5 text-[6.5px] font-medium",
                          field.tone === "edited"
                            ? "bg-[#f7ecce] text-[#b96a2f]"
                            : "bg-[#e3efe7] text-[#2f6f50]",
                        )}
                      >
                        {field.tone === "edited" ? "human edit" : field.confidence}
                      </span>
                    </div>
                  ))}
                </div>
                <div className="mt-2.5 rounded border border-[#b96a2f]/30 bg-[#f7ecce] px-2 py-1.5">
                  <div className="flex items-start gap-1.5">
                    <AlertTriangle className="mt-0.5 size-2.5 shrink-0 text-[#b96a2f]" />
                    <div>
                      <p className="text-[7px] font-medium text-[#b96a2f]">Total was overridden</p>
                      <p className="mt-0.5 text-[6.5px] leading-relaxed text-[#6f6b61]">
                        Subtotal + tax = 1,296.00. Reason recorded in the audit log.
                      </p>
                    </div>
                  </div>
                </div>
              </div>
            </div>
          </div>
        </div>

        <div className="flex items-center justify-between border-t border-line bg-surface px-4 py-2">
          <div className="flex items-center gap-2 text-[8.5px] text-muted">
            <History className="size-2.5" />
            12 audit events on this document
          </div>
          <div className="flex items-center gap-1 text-[8.5px] font-medium text-pine">
            Next in queue <ChevronRight className="size-2.5" />
          </div>
        </div>
      </div>

      <div className="absolute -right-4 -top-4 hidden rotate-[2deg] items-center gap-1.5 rounded-lg border border-line bg-surface px-3 py-2 text-[10px] font-medium text-ink shadow-soft sm:flex">
        <CheckCircle2 className="size-3.5 text-pine" />
        Corrections never overwritten
      </div>
      <div className="absolute -bottom-5 left-6 hidden -rotate-[1.5deg] items-center gap-2 rounded-lg border border-line bg-[#fffdf8] px-3 py-2 shadow-soft sm:flex">
        <span className="flex size-6 items-center justify-center rounded-full bg-[#1f2a3a]">
          <Check className="size-3 text-pine" />
        </span>
        <div>
          <p className="text-[9px] font-medium text-ink">Approved by Avery Chen</p>
          <p className="text-[7.5px] text-muted">with a documented override</p>
        </div>
      </div>
    </div>
  );
}
