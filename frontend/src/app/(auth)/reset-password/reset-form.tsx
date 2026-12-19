"use client";

import { Suspense, useState } from "react";
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { zodResolver } from "@hookform/resolvers/zod";
import { useForm, useWatch } from "react-hook-form";
import { z } from "zod";
import { ArrowRight, Check, Eye, EyeOff, KeyRound } from "lucide-react";
import { toast } from "sonner";
import { api, ApiError, errorMessage } from "@/lib/api/client";
import { Button } from "@/components/ui/button";
import { FieldError, Input, Label } from "@/components/ui/input";
import { Alert } from "@/components/ui/primitives";
import { cn } from "@/lib/utils";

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

const requirements = [
  { label: "10 characters or more", test: (value: string) => value.length >= 10 },
  { label: "At least one letter", test: (value: string) => /[A-Za-z]/.test(value) },
  { label: "At least one number", test: (value: string) => /[0-9]/.test(value) },
];

function ResetFormInner() {
  const router = useRouter();
  const searchParams = useSearchParams();
  const token = searchParams.get("token") ?? "";
  const [formError, setFormError] = useState<string | null>(null);
  const [showPassword, setShowPassword] = useState(false);

  const {
    register,
    handleSubmit,
    setError,
    control,
    formState: { errors, isSubmitting },
  } = useForm<Values>({
    resolver: zodResolver(schema),
    defaultValues: { new_password: "", confirm: "" },
  });

  const password = useWatch({ control, name: "new_password" }) ?? "";
  const confirmValue = useWatch({ control, name: "confirm" }) ?? "";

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
      <div className="page-enter">
        <div className="mb-8">
          <span className="inline-flex items-center gap-1.5 rounded-full border border-line bg-surface px-2.5 py-1 text-[10px] font-medium uppercase tracking-[0.14em] text-muted">
            <KeyRound className="size-3 text-danger" />
            Invalid link
          </span>
          <h1 className="mt-5 font-display text-[2rem] font-semibold leading-[1.08] tracking-[-0.02em] text-ink">
            Reset link missing.
          </h1>
          <p className="mt-3 text-[13.5px] leading-relaxed text-muted">
            This page needs a valid one-time token. Request a new link to continue.
          </p>
        </div>
        <Button asChild variant="secondary" className="w-full active:scale-[0.99]">
          <Link href="/forgot-password" className="flex items-center justify-center gap-1.5">
            Request a reset link
          </Link>
        </Button>
      </div>
    );
  }

  return (
    <div className="page-enter">
      <div className="mb-8">
        <span className="inline-flex items-center gap-1.5 rounded-full border border-line bg-surface px-2.5 py-1 text-[10px] font-medium uppercase tracking-[0.14em] text-muted">
          <KeyRound className="size-3 text-pine" />
          Secure reset
        </span>
        <h1 className="mt-5 font-display text-[2.1rem] font-semibold leading-[1.08] tracking-[-0.02em] text-ink">
          Choose a new password.
        </h1>
        <p className="mt-2.5 text-[13.5px] leading-relaxed text-muted">
          This link can be used once. Resetting your password signs out every existing session, so
          you will need to sign in again on each device.
        </p>
      </div>

      {formError ? (
        <div className="animate-fade-in mb-4">
          <Alert tone="danger" title="Could not reset password">
            {formError}
          </Alert>
        </div>
      ) : null}

      <form onSubmit={handleSubmit(onSubmit)} noValidate className="space-y-5">
        <div>
          <Label htmlFor="new_password">New password</Label>
          <div className="relative mt-1.5">
            <Input
              id="new_password"
              type={showPassword ? "text" : "password"}
              autoComplete="new-password"
              className="pr-11"
              aria-invalid={Boolean(errors.new_password)}
              aria-describedby={errors.new_password ? "new_password-error" : "password-hint"}
              {...register("new_password")}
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
          <div className="mt-2 flex flex-wrap gap-x-3 gap-y-1" id="password-hint">
            {requirements.map((requirement) => {
              const met = requirement.test(password);
              return (
                <span
                  key={requirement.label}
                  className={cn(
                    "inline-flex items-center gap-1 text-[10.5px] transition-colors duration-200",
                    met ? "text-success" : "text-muted",
                  )}
                >
                  <Check
                    className={cn("size-3 transition-opacity", met ? "opacity-100" : "opacity-30")}
                  />
                  {requirement.label}
                </span>
              );
            })}
          </div>
          {errors.new_password ? (
            <FieldError id="new_password-error">{errors.new_password.message}</FieldError>
          ) : null}
        </div>

        <div>
          <Label htmlFor="confirm">Confirm new password</Label>
          <div className="relative mt-1.5">
            <Input
              id="confirm"
              type={showPassword ? "text" : "password"}
              autoComplete="new-password"
              placeholder="Repeat new password"
              className="pr-10"
              aria-invalid={Boolean(errors.confirm)}
              aria-describedby={errors.confirm ? "confirm-error" : undefined}
              {...register("confirm")}
            />
            <div className="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2">
              {errors.confirm ? (
                <Check className="size-4 text-danger" />
              ) : password.length > 0 && password === confirmValue ? (
                <Check className="size-4 text-success" />
              ) : null}
            </div>
          </div>
          {errors.confirm ? (
            <FieldError id="confirm-error">{errors.confirm.message}</FieldError>
          ) : null}
        </div>

        <Button
          type="submit"
          className={cn("w-full active:scale-[0.99]", isSubmitting && "cursor-wait")}
          size="lg"
          loading={isSubmitting}
        >
          Update password
          <ArrowRight className="size-4" />
        </Button>
      </form>
    </div>
  );
}

export function ResetPasswordForm() {
  return (
    <Suspense fallback={<div className="skeleton h-72 rounded-xl" />}>
      <ResetFormInner />
    </Suspense>
  );
}
