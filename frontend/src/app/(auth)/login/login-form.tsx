"use client";

import { useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { zodResolver } from "@hookform/resolvers/zod";
import { useForm } from "react-hook-form";
import { z } from "zod";
import { ArrowRight, Eye, EyeOff, KeyRound, Mail, Sparkles } from "lucide-react";
import { toast } from "sonner";
import { api, ApiError, errorMessage } from "@/lib/api/client";
import type { MeResponse } from "@/lib/api/types";
import { Button } from "@/components/ui/button";
import { FieldError, Input, Label } from "@/components/ui/input";
import { Alert } from "@/components/ui/primitives";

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
      toast.success("Signed in");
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
  }

  async function startDemo() {
    setDemoLoading(true);
    setFormError(null);
    try {
      await api.post("/api/v1/demo/start");
      router.push("/app");
      router.refresh();
    } catch (error) {
      setFormError(errorMessage(error, "Could not start the demo."));
    } finally {
      setDemoLoading(false);
    }
  }

  return (
    <div className="animate-fade-up">
      <div className="mb-8">
        <span className="inline-flex items-center gap-1.5 rounded-full border border-line bg-surface px-2.5 py-1 text-[10px] font-medium uppercase tracking-[0.14em] text-muted">
          <KeyRound className="size-3 text-pine" /> Welcome back
        </span>
        <h1 className="mt-5 font-display text-[2.1rem] font-semibold leading-[1.08] text-ink">
          Sign in to the desk.
        </h1>
        <p className="mt-2.5 text-[13.5px] leading-relaxed text-muted">
          Pick up the review queue where you left it. Sessions are server-side and expire after 30
          days.
        </p>
      </div>

      {formError ? (
        <Alert tone="danger" className="mb-5" title="Sign-in failed">
          {formError}
        </Alert>
      ) : null}

      <form onSubmit={handleSubmit(onSubmit)} noValidate className="space-y-4">
        <div>
          <Label htmlFor="email">Email address</Label>
          <div className="relative">
            <Mail className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-muted/70" />
            <Input
              id="email"
              type="email"
              autoComplete="email"
              placeholder="you@company.com"
              className="pl-9"
              aria-invalid={Boolean(errors.email)}
              {...register("email")}
            />
          </div>
          {errors.email ? <FieldError>{errors.email.message}</FieldError> : null}
        </div>

        <div>
          <div className="flex items-baseline justify-between">
            <Label htmlFor="password">Password</Label>
            <Link
              href="/forgot-password"
              className="mb-1.5 text-[11.5px] text-pine underline-offset-2 hover:underline"
            >
              Forgot password?
            </Link>
          </div>
          <div className="relative">
            <Input
              id="password"
              type={showPassword ? "text" : "password"}
              autoComplete="current-password"
              placeholder="Your password"
              className="pr-10"
              aria-invalid={Boolean(errors.password)}
              {...register("password")}
            />
            <button
              type="button"
              onClick={() => setShowPassword((visible) => !visible)}
              className="focus-ring absolute right-2 top-1/2 -translate-y-1/2 rounded p-1.5 text-muted hover:text-ink"
              aria-label={showPassword ? "Hide password" : "Show password"}
            >
              {showPassword ? <EyeOff className="size-3.5" /> : <Eye className="size-3.5" />}
            </button>
          </div>
          {errors.password ? <FieldError>{errors.password.message}</FieldError> : null}
        </div>

        <Button type="submit" className="w-full" size="lg" loading={isSubmitting}>
          Sign in <ArrowRight />
        </Button>
      </form>

      <div className="my-6 flex items-center gap-3">
        <span className="h-px flex-1 bg-line" />
        <span className="text-[10px] uppercase tracking-[0.14em] text-muted">or explore first</span>
        <span className="h-px flex-1 bg-line" />
      </div>

      <Button
        type="button"
        variant="secondary"
        className="w-full"
        size="lg"
        onClick={startDemo}
        loading={demoLoading}
      >
        {demoLoading ? null : <Sparkles />}
        Start a fresh demo workspace
      </Button>

      <div className="mt-4 rounded-lg border border-line bg-surface-muted/70 px-3.5 py-3">
        <div className="flex items-start justify-between gap-3">
          <div>
            <p className="text-[11.5px] font-medium text-ink-soft">Seeded demo account</p>
            <p className="mt-1 font-mono text-[10.5px] leading-relaxed text-muted">
              demo@papertrail.local
              <br />
              PaperTrail-demo-2026
            </p>
          </div>
          <Button type="button" size="sm" variant="ghost" onClick={fillDemo}>
            Use
          </Button>
        </div>
      </div>

      <p className="mt-7 text-center text-[12.5px] text-muted">
        New to PaperTrail?{" "}
        <Link href="/signup" className="font-medium text-pine underline-offset-2 hover:underline">
          Create a workspace
        </Link>
      </p>
    </div>
  );
}
