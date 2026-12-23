import * as React from "react";
import { cn } from "@/lib/utils";

export function PageHeader({
  eyebrow,
  title,
  description,
  actions,
  className,
}: {
  eyebrow?: React.ReactNode;
  title: React.ReactNode;
  description?: React.ReactNode;
  actions?: React.ReactNode;
  className?: string;
}) {
  return (
    <div className={cn("flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between", className)}>
      <div className="min-w-0">
        {eyebrow ? (
          <div className="mb-2 flex items-center gap-2 text-[10.5px] font-semibold uppercase tracking-[0.16em] text-amber">
            {eyebrow}
          </div>
        ) : null}
        <h1 className="font-display text-[clamp(1.8rem,3vw,2.35rem)] font-semibold leading-[1.08] tracking-[-0.035em] text-ink">
          {title}
        </h1>
        {description ? (
          <p className="mt-2 max-w-2xl text-[13px] leading-relaxed text-muted">{description}</p>
        ) : null}
      </div>
      {actions ? <div className="flex shrink-0 flex-wrap items-center gap-2">{actions}</div> : null}
    </div>
  );
}

export function SectionHeading({
  title,
  description,
  action,
}: {
  title: React.ReactNode;
  description?: React.ReactNode;
  action?: React.ReactNode;
}) {
  return (
    <div className="flex items-start justify-between gap-4">
      <div>
        <h2 className="text-[13.5px] font-semibold tracking-[-0.01em] text-ink">{title}</h2>
        {description ? <p className="mt-1 text-[12px] leading-relaxed text-muted">{description}</p> : null}
      </div>
      {action ? <div className="shrink-0">{action}</div> : null}
    </div>
  );
}

export function Stat({
  label,
  value,
  hint,
  icon,
  tone = "default",
}: {
  label: string;
  value: React.ReactNode;
  hint?: React.ReactNode;
  icon?: React.ReactNode;
  tone?: "default" | "good" | "warn" | "bad";
}) {
  const tones = {
    default: {
      value: "text-ink",
      icon: "border-line bg-paper text-pine",
      bar: "bg-pine",
      glow: "bg-pine/10",
    },
    good: {
      value: "text-success",
      icon: "border-success/20 bg-success-soft text-success",
      bar: "bg-success",
      glow: "bg-success/10",
    },
    warn: {
      value: "text-warning",
      icon: "border-warning/25 bg-warning-soft text-warning",
      bar: "bg-warning",
      glow: "bg-warning/10",
    },
    bad: {
      value: "text-danger",
      icon: "border-danger/20 bg-danger-soft text-danger",
      bar: "bg-danger",
      glow: "bg-danger/10",
    },
  };
  const t = tones[tone];
  return (
    <div
      data-spotlight
      className="group spotlight spotlight-shadow relative overflow-hidden rounded-xl border border-line bg-surface p-4 transition-transform duration-300 hover:-translate-y-0.5"
    >
      <span className={cn("absolute inset-x-0 top-0 h-[2px] opacity-70 transition-opacity group-hover:opacity-100", t.bar)} />
      <span
        aria-hidden
        className={cn(
          "pointer-events-none absolute -right-9 -top-12 size-28 rounded-full opacity-50 blur-2xl transition-opacity duration-300 group-hover:opacity-100",
          t.glow,
        )}
      />
      <div className="relative flex items-start justify-between gap-3">
        <p className="pt-1 text-[10.5px] font-semibold uppercase tracking-[0.12em] text-muted">{label}</p>
        {icon ? (
          <span
            className={cn(
              "flex size-8 shrink-0 items-center justify-center rounded-lg border transition-transform duration-300 group-hover:scale-105 [&_svg]:size-4",
              t.icon,
            )}
          >
            {icon}
          </span>
        ) : null}
      </div>
      <p className={cn("relative mt-3 font-display text-[1.9rem] font-semibold leading-none tracking-[-0.03em] numeric", t.value)}>
        {value}
      </p>
      {hint ? <p className="relative mt-2 text-[11px] leading-snug text-muted">{hint}</p> : null}
    </div>
  );
}
