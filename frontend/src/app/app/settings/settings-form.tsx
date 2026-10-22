"use client";

import { useState } from "react";
import { useRouter } from "next/navigation";
import {
  BadgeCheck,
  Bot,
  Clock3,
  CopyCheck,
  HardDrive,
  Info,
  RotateCcw,
  Save,
  SlidersHorizontal,
  Sparkles,
} from "lucide-react";
import { toast } from "sonner";
import { api, ApiError, errorMessage } from "@/lib/api/client";
import type { WorkspaceSettings } from "@/lib/api/types";
import { currencyOptions } from "@/lib/utils";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { FieldError, FieldHint, Input, Label } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Checkbox, Switch } from "@/components/ui/toggle";
import { Alert } from "@/components/ui/primitives";

const locales = [
  { value: "en-US", label: "English (United States)" },
  { value: "en-GB", label: "English (United Kingdom)" },
  { value: "de-DE", label: "German (Germany)" },
  { value: "fr-FR", label: "French (France)" },
  { value: "es-ES", label: "Spanish (Spain)" },
  { value: "nl-NL", label: "Dutch (Netherlands)" },
];

export function SettingsForm({ settings }: { settings: WorkspaceSettings }) {
  const router = useRouter();
  const canManage = settings.role === "owner" || settings.role === "admin";

  const [name, setName] = useState(settings.workspace_name);
  const [currency, setCurrency] = useState(settings.default_currency);
  const [locale, setLocale] = useState(settings.locale);
  const [threshold, setThreshold] = useState(settings.review_confidence_threshold);
  const [rounding, setRounding] = useState(settings.rounding_tolerance);
  const [futureDays, setFutureDays] = useState(String(settings.suspicious_future_days));
  const [types, setTypes] = useState<string[]>(settings.enabled_document_types);
  const [duplicatesEnabled, setDuplicatesEnabled] = useState(settings.duplicate_detection_enabled);
  const [minScore, setMinScore] = useState(settings.duplicate_min_score);

  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [fieldErrors, setFieldErrors] = useState<Record<string, string>>({});

  const dirty =
    name !== settings.workspace_name ||
    currency !== settings.default_currency ||
    locale !== settings.locale ||
    threshold !== settings.review_confidence_threshold ||
    rounding !== settings.rounding_tolerance ||
    futureDays !== String(settings.suspicious_future_days) ||
    duplicatesEnabled !== settings.duplicate_detection_enabled ||
    minScore !== settings.duplicate_min_score ||
    types.join(",") !== settings.enabled_document_types.join(",");

  function reset() {
    setName(settings.workspace_name);
    setCurrency(settings.default_currency);
    setLocale(settings.locale);
    setThreshold(settings.review_confidence_threshold);
    setRounding(settings.rounding_tolerance);
    setFutureDays(String(settings.suspicious_future_days));
    setTypes(settings.enabled_document_types);
    setDuplicatesEnabled(settings.duplicate_detection_enabled);
    setMinScore(settings.duplicate_min_score);
    setError(null);
    setFieldErrors({});
  }

  async function save() {
    setError(null);
    setFieldErrors({});
    const days = Number.parseInt(futureDays, 10);
    if (!Number.isFinite(days) || days < 0 || days > 3650) {
      setFieldErrors({ suspicious_future_days: "Choose a number between 0 and 3650." });
      return;
    }
    if (types.length === 0) {
      setFieldErrors({ enabled_document_types: "Keep at least one document type enabled." });
      return;
    }
    setSaving(true);
    try {
      await api.patch<WorkspaceSettings>("/api/v1/settings", {
        workspace_name: name.trim(),
        default_currency: currency,
        locale,
        review_confidence_threshold: threshold,
        rounding_tolerance: rounding,
        suspicious_future_days: days,
        enabled_document_types: types,
        duplicate_detection_enabled: duplicatesEnabled,
        duplicate_min_score: minScore,
      });
      toast.success("Settings updated", { description: "The change is recorded in the activity log." });
      router.refresh();
    } catch (caught) {
      if (caught instanceof ApiError) setFieldErrors(caught.fieldErrors);
      setError(errorMessage(caught, "Could not save settings."));
    } finally {
      setSaving(false);
    }
  }

  return (
    <div className="space-y-5">
      {!canManage ? (
        <Alert tone="neutral" icon={<Info />} title="Read-only for your role">
          Your role is <span className="font-medium capitalize">{settings.role}</span>. Only workspace
          owners and admins can change these settings. You can still read every value.
        </Alert>
      ) : null}

      {error ? (
        <Alert tone="danger" title="Settings not saved">
          {error}
        </Alert>
      ) : null}

      <div className="grid gap-5 xl:grid-cols-[minmax(0,1.3fr)_minmax(300px,0.7fr)] xl:items-start">
        <div className="space-y-5">
          <Card>
            <CardHeader>
              <div>
                <CardTitle className="flex items-center gap-2">
                  <SlidersHorizontal className="size-3.5 text-pine" /> Workspace identity
                </CardTitle>
                <p className="mt-1 text-[12px] text-muted">
                  Shown in the sidebar, exports and every audit event.
                </p>
              </div>
              {settings.is_demo ? <Badge variant="accent">Demo workspace</Badge> : null}
            </CardHeader>
            <CardContent className="grid gap-4 sm:grid-cols-2">
              <div className="sm:col-span-2">
                <Label htmlFor="workspace-name">Workspace name</Label>
                <Input
                  id="workspace-name"
                  value={name}
                  onChange={(event) => setName(event.target.value)}
                  maxLength={120}
                  disabled={!canManage}
                />
                {fieldErrors.workspace_name ? (
                  <FieldError>{fieldErrors.workspace_name}</FieldError>
                ) : (
                  <FieldHint>Between 1 and 120 characters.</FieldHint>
                )}
              </div>
              <div>
                <Label htmlFor="default-currency">Default currency</Label>
                <Select value={currency} onValueChange={setCurrency} disabled={!canManage}>
                  <SelectTrigger id="default-currency">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {currencyOptions.map((option) => (
                      <SelectItem key={option} value={option}>
                        {option}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </div>
              <div>
                <Label htmlFor="locale">Locale</Label>
                <Select value={locale} onValueChange={setLocale} disabled={!canManage}>
                  <SelectTrigger id="locale">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {locales.map((option) => (
                      <SelectItem key={option.value} value={option.value}>
                        {option.label}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </div>
            </CardContent>
          </Card>

          <Card>
            <CardHeader>
              <div>
                <CardTitle className="flex items-center gap-2">
                  <BadgeCheck className="size-3.5 text-pine" /> Validation &amp; review
                </CardTitle>
                <p className="mt-1 text-[12px] text-muted">
                  These values feed the validation rules that run after every extraction.
                </p>
              </div>
            </CardHeader>
            <CardContent className="space-y-5">
              <div>
                <div className="flex items-center justify-between">
                  <Label htmlFor="threshold" className="mb-0">
                    Review confidence threshold
                  </Label>
                  <span className="rounded-full bg-paper-deep px-2 py-0.5 text-[11px] font-medium tabular-nums text-ink-soft">
                    {Math.round(threshold * 100)}%
                  </span>
                </div>
                <input
                  id="threshold"
                  type="range"
                  min={0}
                  max={1}
                  step={0.01}
                  value={threshold}
                  onChange={(event) => setThreshold(Number(event.target.value))}
                  disabled={!canManage}
                  className="mt-2 w-full accent-[#2f6148]"
                />
                <FieldHint>
                  Extracted values below this confidence are flagged for review. Confidence is a
                  provider signal, not a probability.
                </FieldHint>
              </div>

              <div className="grid gap-4 sm:grid-cols-2">
                <div>
                  <Label htmlFor="rounding-tolerance">Rounding tolerance</Label>
                  <Input
                    id="rounding-tolerance"
                    value={rounding}
                    onChange={(event) => setRounding(event.target.value)}
                    inputMode="decimal"
                    disabled={!canManage}
                  />
                  {fieldErrors.rounding_tolerance ? (
                    <FieldError>{fieldErrors.rounding_tolerance}</FieldError>
                  ) : (
                    <FieldHint>A decimal such as 0.02. Totals within this gap pass arithmetic checks.</FieldHint>
                  )}
                </div>
                <div>
                  <Label htmlFor="future-days">Future-date allowance (days)</Label>
                  <Input
                    id="future-days"
                    type="number"
                    min={0}
                    max={3650}
                    value={futureDays}
                    onChange={(event) => setFutureDays(event.target.value)}
                    disabled={!canManage}
                  />
                  {fieldErrors.suspicious_future_days ? (
                    <FieldError>{fieldErrors.suspicious_future_days}</FieldError>
                  ) : (
                    <FieldHint>Document dates beyond this many days in the future are flagged.</FieldHint>
                  )}
                </div>
              </div>

              <div>
                <Label>Enabled document types</Label>
                <div className="grid gap-2 sm:grid-cols-2">
                  {settings.document_types.map((option) => {
                    const checked = types.includes(option.value);
                    return (
                      <label
                        key={option.value}
                        className="flex cursor-pointer items-center gap-2.5 rounded-lg border border-line bg-paper-deep/25 px-3 py-2.5 text-[12px] text-ink-soft transition-colors hover:border-line-strong"
                      >
                        <Checkbox
                          checked={checked}
                          disabled={!canManage}
                          onCheckedChange={(value) => {
                            if (value === true) setTypes((current) => [...current, option.value]);
                            else setTypes((current) => current.filter((item) => item !== option.value));
                          }}
                        />
                        {option.label}
                      </label>
                    );
                  })}
                </div>
                {fieldErrors.enabled_document_types ? (
                  <FieldError>{fieldErrors.enabled_document_types}</FieldError>
                ) : (
                  <FieldHint>Disabled types still process, but validation reports them as out of scope.</FieldHint>
                )}
              </div>
            </CardContent>
          </Card>

          <Card>
            <CardHeader>
              <div>
                <CardTitle className="flex items-center gap-2">
                  <CopyCheck className="size-3.5 text-pine" /> Duplicate detection
                </CardTitle>
                <p className="mt-1 text-[12px] text-muted">
                  Controls the heuristic that compares each new document with the existing library.
                </p>
              </div>
              <Switch
                checked={duplicatesEnabled}
                onCheckedChange={setDuplicatesEnabled}
                disabled={!canManage}
                aria-label="Enable duplicate detection"
              />
            </CardHeader>
            <CardContent className="space-y-4">
              <div>
                <div className="flex items-center justify-between">
                  <Label htmlFor="min-score" className="mb-0">
                    Minimum match score
                  </Label>
                  <span className="rounded-full bg-paper-deep px-2 py-0.5 text-[11px] font-medium tabular-nums text-ink-soft">
                    {minScore}
                  </span>
                </div>
                <input
                  id="min-score"
                  type="range"
                  min={1}
                  max={100}
                  step={1}
                  value={minScore}
                  onChange={(event) => setMinScore(Number(event.target.value))}
                  disabled={!canManage || !duplicatesEnabled}
                  className="mt-2 w-full accent-[#2f6148]"
                />
                <FieldHint>
                  Pairs scoring at or above this value appear on the duplicates desk. A lower score
                  surfaces more pairs but adds noise.
                </FieldHint>
              </div>
            </CardContent>
          </Card>

          {canManage ? (
            <div className="flex flex-col gap-3 rounded-xl border border-line bg-surface p-4 sm:flex-row sm:items-center sm:justify-between">
              <p className="text-[11.5px] text-muted">
                {dirty ? "You have unsaved changes." : "All changes are saved."}
              </p>
              <div className="flex items-center gap-2">
                <Button variant="ghost" onClick={reset} disabled={!dirty || saving}>
                  <RotateCcw /> Discard
                </Button>
                <Button onClick={save} loading={saving} disabled={!dirty}>
                  <Save /> Save settings
                </Button>
              </div>
            </div>
          ) : null}
        </div>

        <div className="space-y-5">
          <Card>
            <CardHeader>
              <div>
                <CardTitle className="flex items-center gap-2">
                  <Bot className="size-3.5 text-pine" /> Extraction provider
                </CardTitle>
                <p className="mt-1 text-[12px] text-muted">Configured outside the workspace.</p>
              </div>
              <Badge variant={settings.provider.mode === "ai" ? "success" : "info"}>
                {settings.provider.mode === "ai" ? "AI enabled" : "Deterministic"}
              </Badge>
            </CardHeader>
            <CardContent className="space-y-3">
              <InfoRow label="Provider" value={settings.provider.label} />
              <InfoRow label="Model" value={settings.provider.model ?? "Not configured"} />
              <p className="rounded-lg border border-line bg-paper-deep/35 px-3 py-2.5 text-[10.5px] leading-relaxed text-muted">
                {settings.provider.note}
              </p>
              {settings.provider.mode === "ai" ? null : (
                <p className="text-[10px] leading-relaxed text-muted">
                  Demo and heuristic values are labelled in the review view. No AI result is invented
                  when credentials are absent.
                </p>
              )}
            </CardContent>
          </Card>

          <Card>
            <CardHeader>
              <div>
                <CardTitle className="flex items-center gap-2">
                  <HardDrive className="size-3.5 text-pine" /> Storage &amp; retention
                </CardTitle>
              </div>
            </CardHeader>
            <CardContent className="space-y-3">
              <InfoRow label="Backend" value={settings.storage_backend} />
              <InfoRow label="File access" value="Signed, user-bound URLs" />
              <InfoRow label="Audit log" value="Append-only in PostgreSQL" />
              <p className="text-[10px] leading-relaxed text-muted">
                Files are stored privately. The browser never receives a durable path or storage key.
              </p>
            </CardContent>
          </Card>

          <Card>
            <CardHeader>
              <div>
                <CardTitle className="flex items-center gap-2">
                  <Sparkles className="size-3.5 text-pine" /> Workspace ID
                </CardTitle>
              </div>
            </CardHeader>
            <CardContent>
              <p className="break-all rounded-md bg-paper-deep/50 px-2.5 py-2 font-mono text-[10.5px] text-muted">
                {settings.workspace_id}
              </p>
              <p className="mt-2 flex items-center gap-1.5 text-[10px] text-muted">
                <Clock3 className="size-3" /> Role: <span className="font-medium capitalize">{settings.role}</span>
              </p>
            </CardContent>
          </Card>
        </div>
      </div>
    </div>
  );
}

function InfoRow({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex items-center justify-between gap-3 border-b border-line/60 pb-2 last:border-0 last:pb-0">
      <span className="text-[10.5px] uppercase tracking-[0.1em] text-muted">{label}</span>
      <span className="truncate text-[11.5px] font-medium text-ink-soft" title={value}>
        {value}
      </span>
    </div>
  );
}
