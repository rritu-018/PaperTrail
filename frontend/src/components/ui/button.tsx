import * as React from "react";
import { Slot } from "@radix-ui/react-slot";
import { cva, type VariantProps } from "class-variance-authority";
import { Loader2 } from "lucide-react";
import { cn } from "@/lib/utils";

const buttonVariants = cva(
  "focus-ring group/button relative inline-flex select-none items-center justify-center gap-2 whitespace-nowrap rounded-[10px] text-sm font-semibold tracking-[-0.01em] transition-[background-color,border-color,color,box-shadow,transform] duration-300 ease-out disabled:pointer-events-none disabled:opacity-45 disabled:saturate-50 active:translate-y-0 active:scale-[0.97] [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg]:transition-transform [&_svg]:duration-200",
  {
    variants: {
      variant: {
        primary:
          "btn-shine bg-forest text-[#f9f5ea] ring-1 ring-inset ring-white/10 shadow-[inset_0_1px_0_rgb(255_255_255/0.12),0_10px_22px_-12px_rgb(22_40_31/0.7)] hover:-translate-y-1 hover:scale-[1.015] hover:bg-forest-soft hover:shadow-[inset_0_1px_0_rgb(255_255_255/0.18),0_18px_34px_-14px_rgb(22_40_31/0.85)] active:-translate-y-0 active:scale-[0.97]",
        secondary:
          "border border-line-strong bg-[linear-gradient(180deg,var(--surface),var(--surface-muted))] text-ink shadow-[inset_0_1px_0_var(--btn-highlight),0_1px_2px_rgb(27_42_36/0.05)] hover:-translate-y-1 hover:scale-[1.015] hover:border-ink/25 hover:bg-surface hover:shadow-[inset_0_1px_0_var(--btn-highlight),0_16px_30px_-16px_rgb(27_42_36/0.55)] active:-translate-y-0 active:scale-[0.97]",
        subtle:
          "bg-paper-deep/70 text-ink hover:bg-paper-deep hover:shadow-[inset_0_1px_0_var(--btn-highlight)]",
        ghost: "text-ink-soft hover:bg-paper-deep/70 hover:text-ink",
        outline:
          "border border-line-strong bg-transparent text-ink hover:border-ink/30 hover:bg-surface hover:shadow-[inset_0_1px_0_var(--btn-highlight)]",
        danger:
          "btn-shine bg-danger text-white ring-1 ring-inset ring-white/15 shadow-[inset_0_1px_0_rgb(255_255_255/0.18),0_10px_22px_-12px_rgb(174_70_58/0.65)] hover:-translate-y-1 hover:scale-[1.015] hover:bg-[#983b31] hover:shadow-[inset_0_1px_0_rgb(255_255_255/0.22),0_18px_34px_-14px_rgb(174_70_58/0.8)] active:-translate-y-0 active:scale-[0.97]",
        "danger-soft": "bg-danger-soft text-danger hover:bg-danger/15",
        link: "text-pine underline-offset-4 hover:underline",
      },
      size: {
        sm: "h-8 px-3 text-[13px] [&_svg]:size-3.5",
        md: "h-10 px-4 [&_svg]:size-4",
        lg: "h-11 px-5 text-[15px] [&_svg]:size-4",
        icon: "size-9 rounded-[10px] [&_svg]:size-4",
        "icon-sm": "size-8 rounded-lg [&_svg]:size-3.5",
      },
    },
    defaultVariants: {
      variant: "primary",
      size: "md",
    },
  },
);

export interface ButtonProps
  extends React.ButtonHTMLAttributes<HTMLButtonElement>,
    VariantProps<typeof buttonVariants> {
  asChild?: boolean;
  loading?: boolean;
}

export const Button = React.forwardRef<HTMLButtonElement, ButtonProps>(
  ({ className, variant, size, asChild = false, loading = false, children, disabled, ...props }, ref) => {
    const classes = cn(buttonVariants({ variant, size, className }));

    // Slot requires exactly one React element child, so the spinner is only
    // injected for real <button> renders. As-child buttons cannot be disabled
    // by the browser; expose the state through ARIA instead.
    if (asChild) {
      return (
        <Slot
          ref={ref}
          className={classes}
          aria-disabled={disabled || loading || undefined}
          {...props}
        >
          {children}
        </Slot>
      );
    }

    return (
      <button ref={ref} className={classes} disabled={disabled || loading} {...props}>
        {loading ? <Loader2 className="animate-spin" aria-hidden /> : null}
        {children}
      </button>
    );
  },
);
Button.displayName = "Button";

export { buttonVariants };
