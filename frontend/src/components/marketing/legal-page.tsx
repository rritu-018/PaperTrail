import Link from "next/link";
import type { ReactNode } from "react";
import { FileText, Scale } from "lucide-react";
import { SiteFooter, SiteHeader } from "@/components/site-chrome";
import { Alert } from "@/components/ui/primitives";

export interface LegalSection {
  id: string;
  title: string;
  content: ReactNode;
}

export function LegalPage({
  eyebrow,
  title,
  summary,
  updated,
  notice,
  sections,
}: {
  eyebrow: string;
  title: string;
  summary: string;
  updated: string;
  notice: ReactNode;
  sections: LegalSection[];
}) {
  return (
    <div className="min-h-screen bg-paper">
      <SiteHeader />
      <main className="mx-auto w-full max-w-[1180px] px-5 py-12 sm:px-8 sm:py-16">
        <div className="max-w-3xl">
          <p className="text-[11px] font-semibold uppercase tracking-[0.18em] text-amber">{eyebrow}</p>
          <h1 className="mt-4 font-display text-[clamp(2.1rem,4vw,3.1rem)] font-semibold leading-[1.05] tracking-[-0.03em] text-ink">
            {title}
          </h1>
          <p className="mt-4 text-[14px] leading-relaxed text-muted">{summary}</p>
          <p className="mt-3 font-mono text-[10.5px] uppercase tracking-[0.12em] text-muted/80">
            Last updated {updated}
          </p>
        </div>

        <div className="mt-10 grid gap-10 lg:grid-cols-[minmax(0,240px)_minmax(0,1fr)] lg:items-start">
          <nav
            aria-label="On this page"
            className="rounded-xl border border-line bg-surface p-4 lg:sticky lg:top-24"
          >
            <p className="flex items-center gap-1.5 text-[10px] font-semibold uppercase tracking-[0.14em] text-muted">
              <FileText className="size-3" /> On this page
            </p>
            <ul className="mt-3 space-y-1.5">
              {sections.map((section) => (
                <li key={section.id}>
                  <a
                    href={`#${section.id}`}
                    className="block rounded-md px-2 py-1.5 text-[12px] text-muted transition-colors hover:bg-paper-deep hover:text-ink"
                  >
                    {section.title}
                  </a>
                </li>
              ))}
            </ul>
            <div className="mt-4 border-t border-line pt-3">
              <Link
                href="/privacy#security"
                className="inline-flex items-center gap-1.5 text-[11px] text-pine hover:underline"
              >
                <Scale className="size-3" /> Security model
              </Link>
            </div>
          </nav>

          <div className="min-w-0">
            <Alert tone="warning" title="Not legal advice" className="mb-8">
              {notice}
            </Alert>
            <div className="space-y-10">
              {sections.map((section) => (
                <section key={section.id} id={section.id} className="scroll-mt-24">
                  <h2 className="font-display text-[1.5rem] font-semibold tracking-[-0.02em] text-ink">
                    {section.title}
                  </h2>
                  <div className="mt-3 space-y-3 text-[13.5px] leading-[1.75] text-ink-soft [&_a]:text-pine [&_a:hover]:underline [&_li]:leading-[1.7] [&_strong]:font-semibold [&_strong]:text-ink [&_ul]:list-disc [&_ul]:space-y-2 [&_ul]:pl-5">
                    {section.content}
                  </div>
                </section>
              ))}
            </div>
          </div>
        </div>
      </main>
      <SiteFooter />
    </div>
  );
}
