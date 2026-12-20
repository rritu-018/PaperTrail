import Link from "next/link";
import { redirect } from "next/navigation";
import { Check, ShieldCheck } from "lucide-react";
import { Logo } from "@/components/brand";
import { getSession } from "@/lib/api/server";

export const dynamic = "force-dynamic";

const notes = [
  "Corrections are recorded in a history and never overwritten by a later extraction.",
  "Critical validation failures require an owner or admin reason.",
  "Every approval, rejection and export lands in an append-only log.",
];

export default async function AuthLayout({ children }: { children: React.ReactNode }) {
  let session = null;
  try {
    session = await getSession();
  } catch {
    session = null;
  }
  if (session) redirect("/app");

  return (
    <div className="grid min-h-screen bg-paper lg:grid-cols-[1.05fr_1fr]">
      <aside className="grain relative hidden overflow-hidden bg-[#efeadd] px-10 py-9 text-[#394a42] lg:flex lg:flex-col">
        <div className="absolute inset-0 hairline-grid opacity-[0.07]" />
        <div className="relative flex items-center justify-between">
          <Logo href="/" tone="light" />
          <Link
            href="/"
            className="text-[11px] uppercase tracking-[0.16em] text-[#6c7a72] transition-colors hover:text-[#1b2a24]"
          >
            Back to site
          </Link>
        </div>

        <div className="relative my-auto max-w-[470px] py-14" data-reveal>
          <p className="text-[11px] font-semibold uppercase tracking-[0.2em] text-[#c99a4b]">
            The review desk
          </p>
          <h1 className="mt-5 font-display text-[clamp(2.2rem,3.2vw,3.1rem)] font-medium leading-[1.06] text-[#1b2a24]">
            Clear the queue.
            <br />
            Keep the evidence.
          </h1>
          <p className="mt-5 text-[14px] leading-[1.8] text-[#394a42]">
            PaperTrail is for the invoices that don&apos;t fit neatly in a spreadsheet: the
            mismatched total, the duplicate upload, the field a person had to fix.
          </p>

          <div className="mt-9 space-y-4">
            {notes.map((note) => (
              <div key={note} className="flex items-start gap-3">
                <span className="mt-0.5 flex size-5 shrink-0 items-center justify-center rounded-full border border-white/15 bg-white/[0.06]">
                  <Check className="size-2.5 text-[#c99a4b]" strokeWidth={3} />
                </span>
                <p className="text-[12.5px] leading-relaxed text-[#394a42]">{note}</p>
              </div>
            ))}
          </div>

          <div
            className="spotlight-shadow relative mt-10 rounded-xl border border-white/12 bg-white/[0.035] p-4"
          >
            <div className="flex items-center justify-between">
              <span className="text-[10px] uppercase tracking-[0.16em] text-[#6c7a72]">Sample approval</span>
              <span className="rounded-full border border-[#2f6f50]/25 bg-[#2f6f50]/10 px-2 py-0.5 text-[9px] text-[#2f6f50]">
                Recorded
              </span>
            </div>
            <div className="mt-3 flex items-center gap-3">
              <span className="flex size-8 items-center justify-center rounded-full bg-[#c99a4b]/15 font-display text-[12px] font-semibold text-[#c99a4b]">
                AC
              </span>
              <div>
                <p className="text-[11.5px] text-[#1b2a24]">Avery Chen approved INV-77120</p>
                <p className="mt-0.5 text-[10px] text-[#6c7a72]">
                  Critical total mismatch · override reason attached
                </p>
              </div>
            </div>
          </div>
        </div>

        <div className="relative flex items-center gap-2 text-[10.5px] text-[#6c7a72]">
          <ShieldCheck className="size-3.5" />
          Private storage · server-side access checks · demo data is fictional
        </div>
      </aside>

      <main className="flex min-h-screen flex-col">
        <div className="flex items-center justify-between border-b border-line py-4 pl-5 pr-16 lg:hidden">
          <Logo href="/" />
          <Link href="/" className="text-[11px] uppercase tracking-[0.14em] text-muted">
            Back
          </Link>
        </div>
        <div className="flex flex-1 items-center justify-center px-5 py-10 sm:px-10">
          <div className="page-enter w-full max-w-[400px]" data-reveal>
            {children}
          </div>
        </div>
        <div className="flex items-center justify-between px-5 py-4 text-[10.5px] text-muted sm:px-10">
          <span>© {new Date().getFullYear()} PaperTrail</span>
          <div className="flex gap-4">
            <Link href="/privacy" className="hover:text-ink">
              Privacy
            </Link>
            <Link href="/terms" className="hover:text-ink">
              Terms
            </Link>
          </div>
        </div>
      </main>
    </div>
  );
}
