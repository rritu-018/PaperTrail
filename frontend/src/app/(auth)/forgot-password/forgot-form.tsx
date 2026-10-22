"use client";

import { useState } from "react";
import Link from "next/link";
import { zodResolver } from "@hookform/resolvers/zod";
import { useForm } from "react-hook-form";
import { z } from "zod";
import { ArrowLeft, ArrowRight, Mail, MailCheck } from "lucide-react";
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
      <div className="animate-fade-up">
        <span className="flex size-11 items-center justify-center rounded-xl border border-line bg-surface text-pine shadow-soft">
          <MailCheck className="size-5" />
        </span>
        <h1 className="mt-5 font-display text-[2rem] font-semibold leading-[1.08] text-ink">
          Check your inbox.
        </h1>
        <p className="mt-2.5 text-[13.5px] leading-relaxed text-muted">{result.message}</p>

        {result.dev_reset_path ? (
          <Alert tone="warning" className="mt-6" title="Development reset link">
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
          <Alert tone="neutral" className="mt-6" title="About email delivery">
            This build does not connect an email provider. In a real deployment the link would be
            delivered by your transactional email service.
          </Alert>
        )}

        <Button asChild variant="secondary" className="mt-6 w-full">
          <Link href="/login">
            <ArrowLeft /> Back to sign in
          </Link>
        </Button>
      </div>
    );
  }

  return (
    <div className="animate-fade-up">
      <span className="flex size-11 items-center justify-center rounded-xl border border-line bg-surface text-pine shadow-soft">
        <Mail className="size-5" />
      </span>
      <h1 className="mt-5 font-display text-[2.1rem] font-semibold leading-[1.08] text-ink">
        Reset your password.
      </h1>
      <p className="mt-2.5 text-[13.5px] leading-relaxed text-muted">
        Enter the email on your account. If it exists, PaperTrail creates a single-use reset link
        that expires in one hour.
      </p>

      {formError ? (
        <Alert tone="danger" className="mt-5" title="Request failed">
          {formError}
        </Alert>
      ) : null}

      <form onSubmit={handleSubmit(onSubmit)} noValidate className="mt-6 space-y-4">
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
        <Button type="submit" className="w-full" size="lg" loading={isSubmitting}>
          Send reset instructions <ArrowRight />
        </Button>
      </form>

      <p className="mt-6 text-center text-[12.5px] text-muted">
        <Link href="/login" className="inline-flex items-center gap-1.5 text-pine hover:underline">
          <ArrowLeft className="size-3.5" /> Back to sign in
        </Link>
      </p>
    </div>
  );
}
