import * as React from "react";
import { cn } from "@/lib/utils";
import { initials, initialsColor } from "@/lib/utils";

export function Avatar({
  name,
  size = "md",
  className,
}: {
  name: string | null | undefined;
  size?: "xs" | "sm" | "md" | "lg";
  className?: string;
}) {
  const sizes = {
    xs: "size-6 text-[9px]",
    sm: "size-7 text-[10px]",
    md: "size-9 text-[11px]",
    lg: "size-11 text-sm",
  };
  return (
    <span
      className={cn(
        "inline-flex shrink-0 items-center justify-center rounded-full font-semibold tracking-wide ring-1 ring-inset ring-black/[0.04]",
        sizes[size],
        initialsColor(name ?? "?"),
        className,
      )}
      aria-hidden
    >
      {initials(name)}
    </span>
  );
}

export function Kbd({ children }: { children: React.ReactNode }) {
  return (
    <kbd className="inline-flex h-5 min-w-5 items-center justify-center rounded border border-line-strong bg-surface px-1 font-mono text-[10px] font-medium text-muted shadow-[0_1px_0_rgba(27,42,36,0.08)]">
      {children}
    </kbd>
  );
}

export function Skeleton({ className }: { className?: string }) {
  return <div className={cn("skeleton rounded-md", className)} aria-hidden />;
}

export function EmptyState({
  icon,
  title,
  description,
  action,
  className,
}: {
  icon?: React.ReactNode;
  title: string;
  description?: string;
  action?: React.ReactNode;
  className?: string;
}) {
  return (
    <div
      className={cn(
        "flex flex-col items-center justify-center rounded-xl border border-dashed border-line-strong bg-surface-muted/60 px-6 py-14 text-center",
        className,
      )}
    >
      {icon ? (
        <div className="mb-4 flex size-12 items-center justify-center rounded-full border border-line bg-surface text-pine shadow-sm [&_svg]:size-5">
          {icon}
        </div>
      ) : null}
      <h3 className="font-display text-lg font-semibold text-ink">{title}</h3>
      {description ? (
        <p className="mt-1.5 max-w-sm text-[13px] leading-relaxed text-muted">{description}</p>
      ) : null}
      {action ? <div className="mt-5">{action}</div> : null}
    </div>
  );
}

export function Alert({
  tone = "info",
  title,
  children,
  action,
  className,
  icon,
}: {
  tone?: "info" | "warning" | "danger" | "success" | "neutral";
  title?: React.ReactNode;
  children?: React.ReactNode;
  action?: React.ReactNode;
  className?: string;
  icon?: React.ReactNode;
}) {
  const tones = {
    info: "border-info/20 bg-info-soft/70 text-info",
    warning: "border-warning/25 bg-warning-soft/70 text-warning",
    danger: "border-danger/20 bg-danger-soft/70 text-danger",
    success: "border-success/20 bg-success-soft/70 text-success",
    neutral: "border-line bg-paper-deep/40 text-ink-soft",
  };
  return (
    <div
      className={cn("flex items-start gap-3 rounded-lg border px-4 py-3 text-[13px]", tones[tone], className)}
      role={tone === "danger" ? "alert" : "status"}
    >
      {icon ? <div className="mt-0.5 shrink-0 [&_svg]:size-4">{icon}</div> : null}
      <div className="min-w-0 flex-1">
        {title ? <p className="font-medium text-ink">{title}</p> : null}
        {children ? <div className="text-ink-soft [&_p]:leading-relaxed">{children}</div> : null}
      </div>
      {action ? <div className="shrink-0">{action}</div> : null}
    </div>
  );
}

export function Spinner({ className }: { className?: string }) {
  return (
    <span
      className={cn(
        "inline-block size-4 animate-spin rounded-full border-2 border-current border-r-transparent align-[-2px]",
        className,
      )}
      aria-label="Loading"
    />
  );
}
