import Link from "next/link";
import { cn } from "@/lib/utils";

export function LogoMark({ className }: { className?: string }) {
  return (
    <span
      className={cn(
        "relative inline-flex size-8 items-center justify-center rounded-[9px] bg-[#efeadd] text-[#f4eddc] shadow-[0_1px_0_rgba(255,255,255,0.16)_inset]",
        className,
      )}
      aria-hidden
    >
      <svg viewBox="0 0 24 24" className="size-5" fill="none" stroke="currentColor" strokeWidth="1.6">
        <path d="M7 4.75h7.2L18 8.6v10.65H7z" strokeLinejoin="round" />
        <path d="M14.2 4.75V8.6H18" strokeLinejoin="round" />
        <path d="M9.6 12.2h5.6M9.6 15h4" strokeLinecap="round" opacity="0.7" />
        <path d="M5 7.2v12h9.2" strokeLinecap="round" opacity="0.45" />
      </svg>
    </span>
  );
}

export function Logo({
  href = "/",
  className,
  tone = "ink",
  showTag = false,
}: {
  href?: string;
  className?: string;
  tone?: "ink" | "light";
  showTag?: boolean;
}) {
  return (
    <Link href={href} className={cn("group inline-flex items-center gap-2.5", className)}>
      <LogoMark />
      <span
        className={cn(
          "font-display text-[20px] font-semibold leading-none tracking-[-0.035em]",
          tone === "light" ? "text-[#f4eddc]" : "text-ink",
        )}
      >
        PaperTrail
      </span>
      {showTag ? (
        <span
          className={cn(
            "ml-1 hidden rounded-full border px-2 py-0.5 text-[10px] font-medium uppercase tracking-[0.14em] sm:inline",
            tone === "light"
              ? "border-white/20 text-[#394a42]"
              : "border-line-strong text-muted",
          )}
        >
          Document ops
        </span>
      ) : null}
    </Link>
  );
}
