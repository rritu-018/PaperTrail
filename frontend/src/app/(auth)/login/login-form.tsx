"use client";

import { useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { zodResolver } from "@hookform/resolvers/zod";
import { useForm } from "react-hook-form";
import { z } from "zod";
import {
  ArrowRight,
  CheckCircle2,
  Eye,
  EyeOff,
  KeyRound,
  Mail,
  ShieldCheck,
  Sparkles,
} from "lucide-react";
import { toast } from "sonner";
import { api, ApiError, errorMessage } from "@/lib/api/client";
import type { MeResponse } from "@/lib/api/types";
import { Button } from "@/components/ui/button";
import { FieldError, Input, Label } from "@/components/ui/input";
import { Alert } from "@/components/ui/primitives";
import { cn } from "@/lib/utils";

const schema = z.object({
  email: z.string().trim().min(1, "Enter your email address.").email("Enter a valid email address."),
  password: z.string().min(1, "Enter your password."),
});

type Values = z.infer<typeof schema>;

export function LoginForm() {
  const router = useRouter();
  const [formError, setFormError] = useState<string | null>(null);
  const [showPassword, setShowPassword] = useState(false);
  const [demoLoading, setDemoLoading] = useState(false);

  const {
    register,
    handleSubmit,
    setValue,
    setError,
    formState: { errors, isSubmitting },
  } = useForm<Values>({
    resolver: zodResolver(schema),
    defaultValues: { email: "", password: "" },
  });

  async function onSubmit(values: Values) {
    setFormError(null);
    try {
      await api.post<MeResponse>("/api/v1/auth/login", {
        email: values.email.trim(),
        password: values.password,
      });
      toast.success("Signed in", {
        description: "Welcome back to the review desk.",
      });
      router.push("/app");
      router.refresh();
    } catch (error) {
      if (error instanceof ApiError) {
        for (const [field, message] of Object.entries(error.fieldErrors)) {
          if (field === "email" || field === "password") setError(field, { message });
        }
      }
      setFormError(errorMessage(error, "Could not sign in."));
    }
  }

  function fillDemo() {
    setValue("email", "demo@papertrail.local", { shouldValidate: true });
    setValue("password", "PaperTrail-demo-2026", { shouldValidate: true });
    setFormError(null);
    toast.info("Demo credentials loaded", {
      description: "Click 'Sign in' to proceed into the demo workspace.",
    });
  }

  async function startDemo() {
    setDemoLoading(true);
    setFormError(null);
    try {
      await api.post("/api/v1/demo/start");
      toast.success("Fresh demo workspace ready");
      router.push("/app");
      router.refresh();
    } catch (error) {
      setFormError(errorMessage(error, "Could not start the demo."));
    } finally {
      setDemoLoading(false);
    }
  }

  return (
    <div className="page-enter">
      <div className="mb-8">
        <span className="inline-flex items-center gap-1.5 rounded-full border border-line bg-surface px-2.5 py-1 text-[10px] font-medium uppercase tracking-[0.14em] text-muted">
          <KeyRound className="size-3 text-pine" />
          Welcome back
        </span>
        <h1 className="mt-5 font-display text-[2.15rem] font-semibold leading-[1.08] tracking-[-0.02em] text-ink">
          Sign in to the desk.
        </h1>
        <p className="mt-2.5 max-w-[360px] text-[13.5px] leading-relaxed text-muted">
          Pick up the review queue where you left it. Sessions are server-side and expire after 30
          days.
        </p>
      </div>

      {formError ? (
        <div className="animate-fade-in mb-5">
          <Alert tone="danger" title="Sign-in failed">
            {formError}
          </Alert>
        </div>
      ) : null}

      <form onSubmit={handleSubmit(onSubmit)} noValidate className="space-y-4">
        <div>
          <Label htmlFor="email">Email address</Label>
          <div className="relative mt-1.5">
            <Mail className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-muted/70" />
            <Input
              id="email"
              type="email"
              autoComplete="email"
              placeholder="you@company.com"
              className={cn(
                "pl-9 transition-all duration-200",
                errors.email && "border-danger ring-2 ring-danger/15",
              )}
              aria-invalid={Boolean(errors.email)}
              aria-describedby={errors.email ? "email-error" : undefined}
              {...register("email")}
            />
          </div>
          {errors.email ? <FieldError id="email-error">{errors.email.message}</FieldError> : null}
        </div>

        <div>
          <div className="flex items-baseline justify-between">
            <Label htmlFor="password">Password</Label>
            <Link
              href="/forgot-password"
              className="mb-1.5 text-[11.5px] text-pine underline-offset-2 transition-colors hover:text-pine-bright hover:underline"
            >
              Forgot password?
            </Link>
          </div>
          <div className="relative mt-1.5">
            <Input
              id="password"
              type={showPassword ? "text" : "password"}
              autoComplete="current-password"
              placeholder="Your password"
              className={cn(
                "pr-11 transition-all duration-200",
                errors.password && "border-danger ring-2 ring-danger/15",
              )}
              aria-invalid={Boolean(errors.password)}
              aria-describedby={errors.password ? "password-error" : undefined}
              {...register("password")}
            />
            <button
              type="button"
              onClick={() => setShowPassword((visible) => !visible)}
              className="focus-ring absolute right-2 top-1/2 -translate-y-1/2 rounded p-1.5 text-muted transition-colors hover:text-ink"
              aria-label={showPassword ? "Hide password" : "Show password"}
            >
              {showPassword ? <EyeOff className="size-3.5" /> : <Eye className="size-3.5" />}
            </button>
          </div>
          {errors.password ? (
            <FieldError id="password-error">{errors.password.message}</FieldError>
          ) : null}
        </div>

        <Button
          type="submit"
          className={cn("w-full active:scale-[0.99]", isSubmitting && "cursor-wait")}
          size="lg"
          loading={isSubmitting}
        >
          <span className="flex items-center justify-center gap-2">
            Sign in
            <ArrowRight className="size-4" />
          </span>
        </Button>
      </form>

      <div className="my-6 flex items-center gap-3">
        <span className="h-px flex-1 bg-line" />
        <span className="whitespace-nowrap text-[10px] uppercase tracking-[0.14em] text-muted">
          or explore first
        </span>
        <span className="h-px flex-1 bg-line" />
      </div>

      <Button
        type="button"
        variant="secondary"
        className="w-full active:scale-[0.99]"
        size="lg"
        onClick={startDemo}
        loading={demoLoading}
      >
        <span className="flex items-center justify-center gap-2">
          {demoLoading ? null : <Sparkles className="size-4 text-amber" />}
          Start a fresh demo workspace
        </span>
      </Button>

      <div
        data-spotlight
        className="spotlight spotlight-shadow mt-4 rounded-xl border border-line bg-surface/80 px-4 py-3.5 backdrop-blur-sm"
      >
        <div className="flex items-start justify-between gap-3">
          <div>
            <div className="mb-1 flex items-center gap-1.5">
              <span className="inline-flex size-4 items-center justify-center rounded-full bg-pine/10 text-pine">
                <ShieldCheck className="size-2.5" />
              </span>
              <p className="text-[11.5px] font-medium text-ink-soft">Seeded demo account</p>
            </div>
            <p className="font-mono text-[10.5px] leading-relaxed text-muted">
              demo@papertrail.local
              <br />
              PaperTrail-demo-2026
            </p>
          </div>
          <Button
            type="button"
            size="sm"
            variant="ghost"
            onClick={fillDemo}
            className="shrink-0 active:scale-95"
          >
            Use
          </Button>
        </div>
      </div>

      <div className="mt-6 grid grid-cols-3 gap-3">
        {[
          { icon: ShieldCheck, label: "Private storage", tone: "text-pine bg-pine/10" },
          { icon: KeyRound, label: "Audit trail", tone: "text-amber bg-amber/10" },
          { icon: CheckCircle2, label: "Human review", tone: "text-success bg-success/10" },
        ].map((item) => (
          <div
            key={item.label}
            data-spotlight
            className="spotlight rounded-xl border border-line bg-surface/60 px-3 py-2.5 text-center backdrop-blur-sm"
          >
            <div
              className={cn(
                "mb-1.5 inline-flex size-6 items-center justify-center rounded-full",
                item.tone,
              )}
            >
              <item.icon className="size-3" />
            </div>
            <p className="text-[9.5px] font-medium uppercase tracking-[0.08em] text-ink-soft">
              {item.label}
            </p>
          </div>
        ))}
      </div>

      <p className="mt-7 text-center text-[12.5px] text-muted">
        New to PaperTrail?{" "}
        <Link
          href="/signup"
          className="font-medium text-pine underline-offset-2 transition-colors hover:text-pine-bright hover:underline"
        >
          Create a workspace
        </Link>
      </p>
    </div>
  );
}
