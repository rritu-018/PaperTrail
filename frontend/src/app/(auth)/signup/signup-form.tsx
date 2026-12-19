"use client";

import { useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { zodResolver } from "@hookform/resolvers/zod";
import { useForm, useWatch } from "react-hook-form";
import { z } from "zod";
import { ArrowLeft, Building2, Check, Eye, EyeOff, Sparkles } from "lucide-react";
import { toast } from "sonner";
import { api, ApiError, errorMessage } from "@/lib/api/client";
import type { MeResponse } from "@/lib/api/types";
import { Button } from "@/components/ui/button";
import { FieldError, FieldHint, Input, Label } from "@/components/ui/input";
import { Alert } from "@/components/ui/primitives";
import { cn } from "@/lib/utils";

const schema = z
  .object({
    display_name: z
      .string()
      .trim()
      .min(2, "Use at least 2 characters.")
      .max(120, "Keep your name under 120 characters.")
      .optional(),
    email: z.string().trim().min(1, "Enter your email address.").email("Enter a valid email address."),
    workspace_name: z
      .string()
      .trim()
      .max(120, "Keep the workspace name under 120 characters.")
      .optional(),
    password: z
      .string()
      .min(10, "Use at least 10 characters.")
      .max(200, "Use fewer than 200 characters.")
      .regex(/[A-Za-z]/, "Include at least one letter.")
      .regex(/[0-9]/, "Include at least one number."),
    confirm: z.string(),
  })
  .refine((values) => values.password === values.confirm, {
    path: ["confirm"],
    message: "Passwords do not match.",
  });

type Values = z.infer<typeof schema>;

const requirements = [
  { label: "10 characters or more", test: (value: string) => value.length >= 10 },
  { label: "At least one letter", test: (value: string) => /[A-Za-z]/.test(value) },
  { label: "At least one number", test: (value: string) => /[0-9]/.test(value) },
];

export function SignupForm() {
  const router = useRouter();
  const [formError, setFormError] = useState<string | null>(null);
  const [showPassword, setShowPassword] = useState(false);

  const {
    register,
    handleSubmit,
    control,
    setError,
    formState: { errors, isSubmitting },
  } = useForm<Values>({
    resolver: zodResolver(schema),
    defaultValues: {
      display_name: "",
      email: "",
      workspace_name: "",
      password: "",
      confirm: "",
    },
  });

  const password = useWatch({ control, name: "password" });

  async function onSubmit(values: Values) {
    setFormError(null);
    try {
      await api.post<MeResponse>("/api/v1/auth/signup", {
        display_name: values.display_name?.trim(),
        email: values.email.trim(),
        workspace_name: values.workspace_name?.trim() || undefined,
        password: values.password,
      });
      toast.success("Workspace created", {
        description: "Upload a document to start the review queue.",
      });
      router.push("/app");
      router.refresh();
    } catch (error) {
      if (error instanceof ApiError) {
        for (const [field, message] of Object.entries(error.fieldErrors)) {
          if (
            field === "email" ||
            field === "password" ||
            field === "display_name" ||
            field === "workspace_name"
          ) {
            setError(field, { message });
          }
        }
      }
      setFormError(errorMessage(error, "Could not create your workspace."));
    }
  }

  return (
    <div className="page-enter">
      <div className="mb-7">
        <span className="inline-flex items-center gap-1.5 rounded-full border border-line bg-surface px-2.5 py-1 text-[10px] font-medium uppercase tracking-[0.14em] text-muted">
          <Building2 className="size-3 text-amber" />
          New workspace
        </span>
        <h1 className="mt-5 font-display text-[2.1rem] font-semibold leading-[1.08] tracking-[-0.02em] text-ink">
          Start with a clean desk.
        </h1>
        <p className="mt-2.5 text-[13.5px] leading-relaxed text-muted">
          You become the owner of a private workspace. Upload up to ten documents at a time and
          review them with the deterministic extractor.
        </p>
      </div>

      {formError ? (
        <div className="animate-fade-in mb-5">
          <Alert tone="danger" title="Could not create the workspace">
            {formError}
          </Alert>
        </div>
      ) : null}

      <form onSubmit={handleSubmit(onSubmit)} noValidate className="space-y-4">
        <div>
          <Label htmlFor="display_name">Your name</Label>
          <Input
            id="display_name"
            autoComplete="name"
            placeholder="Avery Chen"
            className="mt-1.5"
            aria-invalid={Boolean(errors.display_name)}
            {...register("display_name")}
          />
          {errors.display_name ? <FieldError>{errors.display_name.message}</FieldError> : null}
        </div>

        <div>
          <Label htmlFor="email">Work email</Label>
          <Input
            id="email"
            type="email"
            autoComplete="email"
            placeholder="you@company.com"
            className="mt-1.5"
            aria-invalid={Boolean(errors.email)}
            {...register("email")}
          />
          {errors.email ? <FieldError>{errors.email.message}</FieldError> : null}
        </div>

        <div>
          <Label htmlFor="workspace_name">
            Workspace name <span className="font-normal text-muted">(optional)</span>
          </Label>
          <Input
            id="workspace_name"
            autoComplete="organization"
            placeholder="Harbor &amp; Pine Studio"
            className="mt-1.5"
            aria-invalid={Boolean(errors.workspace_name)}
            {...register("workspace_name")}
          />
          <FieldHint className="mt-1.5 text-[10px] text-muted/70">
            Defaults to &quot;Your name&apos;s workspace&quot;.
          </FieldHint>
          {errors.workspace_name ? <FieldError>{errors.workspace_name.message}</FieldError> : null}
        </div>

        <div>
          <Label htmlFor="password">Password</Label>
          <div className="relative mt-1.5">
            <Input
              id="password"
              type={showPassword ? "text" : "password"}
              autoComplete="new-password"
              placeholder="At least 10 characters"
              className="pr-11"
              aria-invalid={Boolean(errors.password)}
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
          <div className="mt-2 flex flex-wrap gap-x-3 gap-y-1">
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
          {errors.password ? <FieldError>{errors.password.message}</FieldError> : null}
        </div>

        <div>
          <Label htmlFor="confirm">Confirm password</Label>
          <Input
            id="confirm"
            type={showPassword ? "text" : "password"}
            autoComplete="new-password"
            placeholder="Repeat password"
            className="mt-1.5"
            aria-invalid={Boolean(errors.confirm)}
            {...register("confirm")}
          />
          {errors.confirm ? <FieldError>{errors.confirm.message}</FieldError> : null}
        </div>

        <Button
          type="submit"
          className={cn("w-full active:scale-[0.99]", isSubmitting && "cursor-wait")}
          size="lg"
          loading={isSubmitting}
        >
          <Sparkles className="size-4" />
          Create workspace
        </Button>
      </form>

      <p className="mt-5 text-[11px] leading-relaxed text-muted">
        By creating an account you agree to the{" "}
        <Link href="/terms" className="text-pine underline-offset-2 hover:underline">
          terms
        </Link>{" "}
        and acknowledge the{" "}
        <Link href="/privacy" className="text-pine underline-offset-2 hover:underline">
          privacy notice
        </Link>
        . This build does not claim regulatory certification.
      </p>

      <div className="my-6 flex items-center gap-3">
        <span className="h-px flex-1 bg-line" />
        <span className="text-[10px] uppercase tracking-[0.14em] text-muted">already set up</span>
        <span className="h-px flex-1 bg-line" />
      </div>

      <Button asChild variant="secondary" className="w-full active:scale-[0.99]">
        <Link href="/login" className="flex items-center justify-center gap-1.5">
          <ArrowLeft className="size-3.5" /> Sign in to an existing workspace
        </Link>
      </Button>
    </div>
  );
}
