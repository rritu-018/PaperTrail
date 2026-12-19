"use client";

import { useState } from "react";
import Link from "next/link";
import { zodResolver } from "@hookform/resolvers/zod";
import { useForm } from "react-hook-form";
import { z } from "zod";
import { ArrowLeft, ArrowRight, Mail, MailCheck, ShieldCheck } from "lucide-react";
import { api, ApiError, errorMessage } from "@/lib/api/client";
import { Button } from "@/components/ui/button";
import { FieldError, Input, Label } from "@/components/ui/input";
import { Alert } from "@/components/ui/primitives";

const schema = z.object({
  email: z.string().trim().min(1, "Enter your email address.").email("Enter a valid email address."),
});

type Values = z.infer<typeof schema>;

interface ForgotResponse {
  message: string;
  dev_reset_token?: string;
  dev_reset_path?: string;
}

export function ForgotPasswordForm() {
  const [result, setResult] = useState<ForgotResponse | null>(null);
  const [formError, setFormError] = useState<string | null>(null);

  const {
    register,
    handleSubmit,
    setError,
    formState: { errors, isSubmitting },
  } = useForm<Values>({ resolver: zodResolver(schema), defaultValues: { email: "" } });

  async function onSubmit(values: Values) {
    setFormError(null);
    try {
      const response = await api.post<ForgotResponse>("/api/v1/auth/forgot-password", {
        email: values.email.trim(),
      });
      setResult(response);
    } catch (error) {
      if (error instanceof ApiError) {
        for (const [field, message] of Object.entries(error.fieldErrors)) {
          if (field === "email") setError("email", { message });
        }
      }
      setFormError(errorMessage(error, "Could not create a reset link."));
    }
  }

  if (result) {
    return (
      <div className="page-enter">
        <div className="mb-8">
          <span className="inline-flex items-center gap-1.5 rounded-full border border-line bg-surface px-2.5 py-1 text-[10px] font-medium uppercase tracking-[0.14em] text-muted">
            <MailCheck className="size-3 text-success" />
            Email sent
          </span>
          <h1 className="mt-5 font-display text-[2rem] font-semibold leading-[1.08] tracking-[-0.02em] text-ink">
            Check your inbox.
          </h1>
          <p className="mt-2.5 text-[13.5px] leading-relaxed text-muted">{result.message}</p>
        </div>

        <div className="mb-6">
          {result.dev_reset_path ? (
            <Alert tone="warning" title="Development reset link">
              <p>
                Email delivery is not configured in this build. The backend exposed a one-time reset
                link for local development.
              </p>
              <Link
                href={result.dev_reset_path}
                className="mt-2 inline-flex break-all font-mono text-[11px] text-amber underline underline-offset-2"
              >
                {result.dev_reset_path}
              </Link>
            </Alert>
          ) : (
            <Alert tone="neutral" title="About email delivery">
              This build does not connect an email provider. In a real deployment the link would be
              delivered by your transactional email service.
            </Alert>
          )}
        </div>

        <div className="space-y-3">
          <Button asChild variant="secondary" className="w-full active:scale-[0.99]">
            <Link href="/login" className="flex items-center justify-center gap-1.5">
              <ArrowLeft className="size-3.5" /> Back to sign in
            </Link>
          </Button>
          <div className="rounded-xl border border-line bg-surface/60 px-4 py-3">
            <div className="flex items-center gap-2 text-[11px] text-muted">
              <ShieldCheck className="size-3.5 text-pine" />
              <span>Reset links are single-use and expire in 1 hour</span>
            </div>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="page-enter">
      <div className="mb-8">
        <span className="inline-flex items-center gap-1.5 rounded-full border border-line bg-surface px-2.5 py-1 text-[10px] font-medium uppercase tracking-[0.14em] text-muted">
          <Mail className="size-3 text-pine" />
          Forgot password
        </span>
        <h1 className="mt-5 font-display text-[2.1rem] font-semibold leading-[1.08] tracking-[-0.02em] text-ink">
          Reset your password.
        </h1>
        <p className="mt-2.5 text-[13.5px] leading-relaxed text-muted">
          Enter the email on your account. If it exists, PaperTrail creates a single-use reset link
          that expires in one hour.
        </p>
      </div>

      {formError ? (
        <div className="animate-fade-in mb-4">
          <Alert tone="danger" title="Request failed">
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
              className="pl-9"
              aria-invalid={Boolean(errors.email)}
              aria-describedby={errors.email ? "email-error" : undefined}
              {...register("email")}
            />
          </div>
          {errors.email ? <FieldError id="email-error">{errors.email.message}</FieldError> : null}
        </div>

        <Button
          type="submit"
          className="w-full active:scale-[0.99]"
          size="lg"
          loading={isSubmitting}
        >
          Send reset instructions
          <ArrowRight className="size-4" />
        </Button>
      </form>

      <div className="mt-6">
        <Link
          href="/login"
          className="inline-flex items-center gap-1.5 text-pine underline-offset-2 hover:underline"
        >
          <ArrowLeft className="size-3.5" /> Back to sign in
        </Link>
      </div>
    </div>
  );
}
