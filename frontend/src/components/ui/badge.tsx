import * as React from "react";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "@/lib/utils";

const badgeVariants = cva(
  "inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[11px] font-medium leading-5 tracking-[0.01em] whitespace-nowrap",
  {
    variants: {
      variant: {
        neutral: "border-line-strong/70 bg-paper-deep/50 text-ink-soft",
        success: "border-success/20 bg-success-soft text-success",
        warning: "border-warning/25 bg-warning-soft text-warning",
        danger: "border-danger/20 bg-danger-soft text-danger",
        info: "border-info/20 bg-info-soft text-info",
        accent: "border-amber/20 bg-amber-soft text-amber",
        outline: "border-line-strong bg-transparent text-muted",
        dark: "border-forest-soft bg-forest text-[#eee8d9]",
      },
    },
    defaultVariants: { variant: "neutral" },
  },
);

export interface BadgeProps
  extends React.HTMLAttributes<HTMLSpanElement>,
    VariantProps<typeof badgeVariants> {
  dot?: boolean;
}

export function Badge({ className, variant, dot = false, children, ...props }: BadgeProps) {
  return (
    <span className={cn(badgeVariants({ variant }), className)} {...props}>
      {dot ? <span className="size-1.5 rounded-full bg-current opacity-80" aria-hidden /> : null}
      {children}
    </span>
  );
}

type Tone = "neutral" | "success" | "warning" | "danger" | "info" | "accent" | "outline";

export function processingTone(status: string): Tone {
  switch (status) {
    case "completed":
    case "approved":
    case "valid":
      return "success";
    case "review_required":
    case "in_review":
    case "warnings":
      return "warning";
    case "failed":
    case "invalid":
    case "rejected":
      return "danger";
    case "queued":
    case "processing":
    case "uploaded":
    case "extracting":
    case "validating":
      return "info";
    default:
      return "neutral";
  }
}

export function reviewTone(status: string): Tone {
  switch (status) {
    case "approved":
      return "success";
    case "rejected":
      return "danger";
    case "in_review":
      return "info";
    default:
      return "neutral";
  }
}

export function validationTone(status: string): Tone {
  switch (status) {
    case "valid":
      return "success";
    case "warnings":
      return "warning";
    case "invalid":
      return "danger";
    default:
      return "outline";
  }
}

export { badgeVariants };
