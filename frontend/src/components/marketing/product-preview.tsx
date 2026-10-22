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
      <div className="absolute -inset-6 rounded-[2rem] bg-[radial-gradient(ellipse_at_top_right,rgba(47,97,72,0.14),transparent_60%)] blur-xl" />
      <div className="relative overflow-hidden rounded-2xl border border-line-strong/80 bg-surface shadow-lift">
        <div className="flex h-11 items-center justify-between border-b border-line bg-[#faf7ef] px-3.5">
          <div className="flex items-center gap-1.5">
            <span className="size-2.5 rounded-full bg-[#d8b6a6]" />
            <span className="size-2.5 rounded-full bg-[#ddca9d]" />
            <span className="size-2.5 rounded-full bg-[#b8cdb8]" />
          </div>
          <div className="flex items-center gap-1.5 rounded-md border border-line bg-surface px-2.5 py-1 text-[9.5px] text-muted">
            <ShieldCheck className="size-2.5 text-pine" />
            app.papertrail.local / review
          </div>
          <div className="w-10" />
        </div>

        <div className="grid grid-cols-[132px_1fr] sm:grid-cols-[148px_1fr]">
          <div className="hidden border-r border-line bg-forest px-3 py-4 text-[#d8d1c2] sm:block">
            <div className="flex items-center gap-1.5 px-1.5">
              <span className="flex size-5 items-center justify-center rounded bg-white/10 text-[9px] font-semibold text-[#f3ecdb]">
                HP
              </span>
              <div className="min-w-0">
                <p className="truncate text-[9px] font-medium text-[#f1eadb]">Harbor &amp; Pine</p>
                <p className="text-[8px] text-[#9fae9f]">Demo workspace</p>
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
                    item.active ? "bg-white/10 text-[#fbf6e9]" : "text-[#a9b6aa]",
                  )}
                >
                  <span>{item.label}</span>
                  {item.count ? (
                    <span className="rounded-full bg-[#c99a4b]/20 px-1.5 text-[8px] text-[#e5c58c]">
                      {item.count}
                    </span>
                  ) : null}
                </div>
              ))}
            </div>
            <div className="mt-6 border-t border-white/10 pt-3">
              <div className="flex items-center gap-1.5 text-[9px] text-[#a9b6aa]">
                <span className="size-1.5 animate-pulse-soft rounded-full bg-[#7fb392]" />
                Worker online
              </div>
              <p className="mt-1.5 text-[8px] leading-relaxed text-[#7f8f82]">
                Deterministic rules extractor
              </p>
            </div>
          </div>

          <div className="min-w-0 bg-[#fbf9f3]">
            <div className="flex items-center justify-between border-b border-line bg-surface px-4 py-2.5">
              <div className="flex items-center gap-2">
                <span className="text-[10.5px] font-medium text-ink">Review queue</span>
                <Badge variant="warning" className="px-1.5 py-0 text-[8.5px]">
                  3 waiting
                </Badge>
              </div>
              <div className="flex items-center gap-1.5 text-[9px] text-muted">
                <span className="rounded border border-line bg-surface px-1.5 py-0.5">Skip</span>
                <span className="rounded bg-forest px-1.5 py-0.5 text-[#f6f0e2]">Approve</span>
              </div>
            </div>

            <div className="grid gap-0 lg:grid-cols-[1.02fr_1fr]">
              <div className="border-b border-line p-3.5 lg:border-b-0 lg:border-r">
                <div className="mx-auto max-w-[230px] rounded-md border border-[#e4ddcf] bg-[#fffefa] p-3 shadow-[0_10px_30px_-20px_rgba(27,42,36,0.3)]">
                  <div className="flex items-start justify-between">
                    <div>
                      <p className="font-display text-[11px] font-semibold leading-tight text-[#28352d]">
                        Meridian Freight Ltd.
                      </p>
                      <p className="text-[7.5px] uppercase tracking-[0.12em] text-[#8d8577]">
                        Supplier invoice
                      </p>
                    </div>
                    <span className="rounded-[2px] border border-[#b4553f]/30 bg-[#f8e7df] px-1.5 py-0.5 text-[7px] font-semibold uppercase tracking-wide text-[#9c4837]">
                      Review
                    </span>
                  </div>
                  <div className="mt-3 space-y-1 border-y border-[#eee7da] py-2 text-[7.5px] text-[#6f6b61]">
                    <div className="flex justify-between">
                      <span>Invoice no.</span>
                      <span className="font-medium text-[#303a33]">INV-77120</span>
                    </div>
                    <div className="flex justify-between">
                      <span>Issued</span>
                      <span className="font-medium text-[#303a33]">10 Oct 2026</span>
                    </div>
                    <div className="flex justify-between">
                      <span>Due</span>
                      <span className="font-medium text-[#303a33]">24 Oct 2026</span>
                    </div>
                  </div>
                  <div className="mt-2 space-y-1.5 text-[7.5px]">
                    <div className="flex justify-between border-b border-dashed border-[#eee7da] pb-1">
                      <span className="text-[#6f6b61]">LTL freight, 3 pallets</span>
                      <span className="font-medium text-[#303a33]">1,200.00</span>
                    </div>
                    <div className="flex justify-between text-[#6f6b61]">
                      <span>Subtotal</span>
                      <span>1,200.00</span>
                    </div>
                    <div className="flex justify-between text-[#6f6b61]">
                      <span>Tax</span>
                      <span>96.00</span>
                    </div>
                    <div className="flex justify-between border-t border-[#e6ded0] pt-1 text-[9px] font-semibold text-[#28352d]">
                      <span>Total due</span>
                      <span>1,350.00</span>
                    </div>
                  </div>
                  <div className="mt-3 flex items-center gap-1 text-[6.5px] text-[#9a9283]">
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
                            ? "bg-[#f3e7d5] text-[#8a5725]"
                            : "bg-[#eaf1e9] text-[#3f6f52]",
                        )}
                      >
                        {field.tone === "edited" ? "human edit" : field.confidence}
                      </span>
                    </div>
                  ))}
                </div>
                <div className="mt-2.5 rounded border border-[#e8d3b4] bg-[#fbf1df] px-2 py-1.5">
                  <div className="flex items-start gap-1.5">
                    <AlertTriangle className="mt-0.5 size-2.5 shrink-0 text-[#a86f25]" />
                    <div>
                      <p className="text-[7px] font-medium text-[#7a5720]">Total was overridden</p>
                      <p className="mt-0.5 text-[6.5px] leading-relaxed text-[#927445]">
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
        <span className="flex size-6 items-center justify-center rounded-full bg-[#e5efe6]">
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
