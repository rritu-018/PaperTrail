import Link from "next/link";
import { ArrowUpRight } from "lucide-react";
import { Logo } from "@/components/brand";
import { Button } from "@/components/ui/button";

export function SiteHeader({ signedIn = false }: { signedIn?: boolean }) {
  return (
    <header className="sticky top-0 z-40 border-b border-line/70 bg-paper/85 backdrop-blur-md">
      <div className="mx-auto flex h-16 w-full max-w-[1180px] items-center justify-between pl-5 pr-16 sm:pl-8 sm:pr-16">
        <Logo showTag />
        <nav className="hidden items-center gap-7 text-[13px] font-medium text-ink-soft md:flex" aria-label="Main">
          <Link href="/#product" className="nav-link transition-colors hover:text-ink">
            Product
          </Link>
          <Link href="/#workflow" className="nav-link transition-colors hover:text-ink">
            Workflow
          </Link>
          <Link href="/#limits" className="nav-link transition-colors hover:text-ink">
            Scope &amp; limits
          </Link>
          <Link href="/privacy" className="nav-link transition-colors hover:text-ink">
            Privacy
          </Link>
        </nav>
        <div className="flex items-center gap-2">
          {signedIn ? (
            <Button asChild size="sm">
              <Link href="/app">
                Open workspace
                <ArrowUpRight />
              </Link>
            </Button>
          ) : (
            <>
              <Button asChild variant="ghost" size="sm" className="hidden sm:inline-flex">
                <Link href="/login">Sign in</Link>
              </Button>
              <Button asChild size="sm">
                <Link href="/signup">Start free</Link>
              </Button>
            </>
          )}
        </div>
      </div>
    </header>
  );
}

const footerGroups = [
  {
    title: "Product",
    links: [
      { label: "Overview", href: "/#product" },
      { label: "Workflow", href: "/#workflow" },
      { label: "Sign in", href: "/login" },
      { label: "Create account", href: "/signup" },
    ],
  },
  {
    title: "Trust",
    links: [
      { label: "Privacy notice", href: "/privacy" },
      { label: "Terms of service", href: "/terms" },
      { label: "Security model", href: "/privacy#security" },
      { label: "Data handling", href: "/privacy#data" },
    ],
  },
  {
    title: "For teams",
    links: [
      { label: "Workspace settings", href: "/app/settings" },
      { label: "Members", href: "/app/settings/members" },
      { label: "Exports", href: "/app/exports" },
      { label: "Activity log", href: "/app/activity" },
    ],
  },
];

export function SiteFooter() {
  return (
    <footer className="border-t border-line bg-[#f7f4ec]">
      <div className="mx-auto grid w-full max-w-[1180px] gap-10 px-5 py-14 sm:px-8 md:grid-cols-[1.4fr_2fr]">
        <div>
          <Logo />
          <p className="mt-4 max-w-sm text-[13px] leading-relaxed text-muted">
            A review-first document desk for invoices, receipts and credit notes. Extracted values stay
            traceable, human corrections stay put, and exports are approved-only by default (an
            explicit toggle can include unapproved records).
          </p>
          <p className="mt-6 text-[11px] uppercase tracking-[0.16em] text-muted/80">
            Built as a self-hostable reference implementation
          </p>
        </div>
        <div className="grid grid-cols-2 gap-8 sm:grid-cols-3">
          {footerGroups.map((group) => (
            <div key={group.title}>
              <h3 className="text-[11px] font-semibold uppercase tracking-[0.14em] text-ink-soft">
                {group.title}
              </h3>
              <ul className="mt-3 space-y-2.5">
                {group.links.map((link) => (
                  <li key={link.label}>
                    <Link
                      href={link.href}
                      className="text-[13px] text-muted transition-colors hover:text-ink"
                    >
                      {link.label}
                    </Link>
                  </li>
                ))}
              </ul>
            </div>
          ))}
        </div>
      </div>
      <div className="border-t border-line/80">
        <div className="mx-auto flex w-full max-w-[1180px] flex-col gap-2 px-5 py-5 text-[11.5px] text-muted sm:flex-row sm:items-center sm:justify-between sm:px-8">
          <p>© {new Date().getFullYear()} PaperTrail. Demo data is fictional.</p>
          <p>
            No SOC 2, ISO or GDPR certification is claimed.{" "}
            <Link href="/privacy#compliance" className="underline decoration-line-strong underline-offset-2 hover:text-ink">
              Read the honest version
            </Link>
          </p>
        </div>
      </div>
    </footer>
  );
}
