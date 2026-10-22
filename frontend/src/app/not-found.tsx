import Link from "next/link";
import { Button } from "@/components/ui/button";
import { Logo } from "@/components/brand";

export default function NotFound() {
  return (
    <div className="flex min-h-screen flex-col items-center justify-center bg-paper px-5 text-center">
      <Logo />
      <p className="mt-10 font-mono text-[11px] uppercase tracking-[0.2em] text-amber">404</p>
      <h1 className="mt-3 font-display text-4xl font-semibold text-ink">No such page.</h1>
      <p className="mt-3 max-w-sm text-[13px] leading-relaxed text-muted">
        The link may be stale, or the record may belong to another workspace.
      </p>
      <div className="mt-7 flex gap-2">
        <Button asChild>
          <Link href="/app">Go to workspace</Link>
        </Button>
        <Button asChild variant="secondary">
          <Link href="/">Back to site</Link>
        </Button>
      </div>
    </div>
  );
}
