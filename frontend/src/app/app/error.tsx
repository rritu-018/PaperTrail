"use client";

import { useEffect } from "react";
import Link from "next/link";
import { RotateCcw } from "lucide-react";
import { Button } from "@/components/ui/button";

export default function AppError({
  error,
  reset,
}: {
  error: Error & { digest?: string };
  reset: () => void;
}) {
  useEffect(() => {
    console.error(error);
  }, [error]);

  return (
    <div className="mx-auto max-w-xl py-20 text-center">
      <span className="font-mono text-[11px] uppercase tracking-[0.16em] text-amber">Unexpected error</span>
      <h1 className="mt-3 font-display text-3xl font-semibold text-ink">This view could not load.</h1>
      <p className="mt-3 text-[13px] leading-relaxed text-muted">
        {error.message || "The request failed before the page could be rendered."}
      </p>
      <div className="mt-6 flex justify-center gap-2">
        <Button onClick={reset}>
          <RotateCcw /> Try again
        </Button>
        <Button asChild variant="secondary">
          <Link href="/app">Back to overview</Link>
        </Button>
      </div>
    </div>
  );
}
