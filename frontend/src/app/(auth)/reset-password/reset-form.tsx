"use client";

import { Suspense, useState } from "react";
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { zodResolver } from "@hookform/resolvers/zod";
import { useForm } from "react-hook-form";
import { z } from "zod";
import { ArrowRight, KeyRound } from "lucide-react";
import { toast } from "sonner";
import { api, ApiError, errorMessage } from "@/lib/api/client";
import { Button } from "@/components/ui/button";
import { FieldError, Input, Label } from "@/components/ui/input";
import { Alert } from "@/components/ui/primitives";

const schema = z
  .object({
    new_password: z
      .string()
      .min(10, "Use at least 10 characters.")
      .regex(/[A-Za-z]/, "Include at least one letter.")
      .regex(/[0-9]/, "Include at least one number."),
    confirm: z.string(),
  })
  .refine((values) => values.new_password === values.confirm, {
    path: ["confirm"],
    message: "Passwords do not match.",
  });

type Values = z.infer<typeof schema>;

function ResetFormInner() {
  const router = useRouter();
  const searchParams = useSearchParams();
  const token = searchParams.get("token") ?? "";
  const [formError, setFormError] = useState<string | null>(null);

  const {
    register,
    handleSubmit,
    setError,
    formState: { errors, isSubmitting },
  } = useForm<Values>({
    resolver: zodResolver(schema),
    defaultValues: { new_password: "", confirm: "" },
  });

  async function onSubmit(values: Values) {
    setFormError(null);
    try {
      await api.post("/api/v1/auth/reset-password", {
        token,
        new_password: values.new_password,
      });
      toast.success("Password updated", { description: "Sign in with your new password." });
      router.push("/login");
      router.refresh();
    } catch (error) {
      if (error instanceof ApiError) {
        for (const [field, message] of Object.entries(error.fieldErrors)) {
          if (field === "new_password" || field === "password") {
            setError("new_password", { message });
          }
        }
      }
      setFormError(errorMessage(error, "Could not reset the password."));
    }
  }

  if (!token) {
    return (
      <div className="animate-fade-up">
        <span className="flex size-11 items-center justify-center rounded-xl border border-line bg-surface text-pine shadow-soft">
          <KeyRound className="size-5" />
        </span>
        <h1 className="mt-5 font-display text-[2rem] font-semibold leading-[1.08] text-ink">
          Reset link missing.
        </h1>
        <p className="mt-3 text-[13.5px] leading-relaxed text-muted">
          This page needs a valid one-time token. Request a new link to continue.
        </p>
        <Button asChild className="mt-6 w-full">
          <Link href="/forgot-password">Request a reset link</Link>
        </Button>
      </div>
    );
  }

  return (
    <div className="animate-fade-up">
      <span className="flex size-11 items-center justify-center rounded-xl border border-line bg-surface text-pine shadow-soft">
        <KeyRound className="size-5" />
      </span>
      <h1 className="mt-5 font-display text-[2.1rem] font-semibold leading-[1.08] text-ink">
        Choose a new password.
      </h1>
      <p className="mt-2.5 text-[13.5px] leading-relaxed text-muted">
        This link can be used once. Resetting your password signs out every existing session, so
        you will need to sign in again on each device.
      </p>

      {formError ? (
        <Alert tone="danger" className="mt-5" title="Could not reset password">
          {formError}
        </Alert>
      ) : null}

      <form onSubmit={handleSubmit(onSubmit)} noValidate className="mt-6 space-y-4">
        <div>
          <Label htmlFor="new_password">New password</Label>
          <Input
            id="new_password"
            type="password"
            autoComplete="new-password"
            aria-invalid={Boolean(errors.new_password)}
            {...register("new_password")}
          />
          {errors.new_password ? <FieldError>{errors.new_password.message}</FieldError> : null}
        </div>
        <div>
          <Label htmlFor="confirm">Confirm new password</Label>
          <Input
            id="confirm"
            type="password"
            autoComplete="new-password"
            aria-invalid={Boolean(errors.confirm)}
            {...register("confirm")}
          />
          {errors.confirm ? <FieldError>{errors.confirm.message}</FieldError> : null}
        </div>
        <Button type="submit" className="w-full" size="lg" loading={isSubmitting}>
          Update password <ArrowRight />
        </Button>
      </form>
    </div>
  );
}

export function ResetPasswordForm() {
  return (
    <Suspense fallback={<div className="h-72 animate-pulse rounded-xl bg-paper-deep/50" />}>
      <ResetFormInner />
    </Suspense>
  );
}
