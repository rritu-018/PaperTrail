import * as React from "react";
import { Slot } from "@radix-ui/react-slot";
import { cva, type VariantProps } from "class-variance-authority";
import { Loader2 } from "lucide-react";
import { cn } from "@/lib/utils";

const buttonVariants = cva(
  "focus-ring inline-flex select-none items-center justify-center gap-2 whitespace-nowrap rounded-lg text-sm font-medium transition-[background-color,border-color,color,box-shadow,transform] duration-150 disabled:pointer-events-none disabled:opacity-50 active:translate-y-px [&_svg]:pointer-events-none [&_svg]:shrink-0",
  {
    variants: {
      variant: {
        primary:
          "btn-shine bg-forest text-[#f9f5ea] shadow-[0_1px_0_rgba(255,255,255,0.12)_inset,0_8px_20px_-12px_rgba(22,40,31,0.65)] hover:bg-forest-soft hover:shadow-[0_1px_0_rgba(255,255,255,0.16)_inset,0_12px_26px_-12px_rgba(22,40,31,0.7)]",
        secondary:
          "border border-line-strong bg-surface text-ink shadow-[0_1px_0_rgba(255,255,255,0.8)_inset] hover:border-ink/25 hover:bg-surface-muted hover:shadow-[0_1px_0_rgba(255,255,255,0.8)_inset,0_10px_22px_-16px_rgba(27,42,36,0.45)]",
        subtle: "bg-paper-deep/70 text-ink hover:bg-paper-deep",
        ghost: "text-ink-soft hover:bg-paper-deep/70 hover:text-ink",
        outline: "border border-line-strong bg-transparent text-ink hover:border-ink/30 hover:bg-surface",
        danger: "bg-danger text-white hover:bg-[#983b31]",
        "danger-soft": "bg-danger-soft text-danger hover:bg-[#f3d5d0]",
        link: "text-pine underline-offset-4 hover:underline",
      },
      size: {
        sm: "h-8 px-3 text-[13px] [&_svg]:size-3.5",
        md: "h-10 px-4 [&_svg]:size-4",
        lg: "h-11 px-5 text-[15px] [&_svg]:size-4",
        icon: "size-9 [&_svg]:size-4",
        "icon-sm": "size-8 [&_svg]:size-3.5",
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
