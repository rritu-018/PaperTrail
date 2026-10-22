import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";
import { format, formatDistanceToNowStrict, isToday, isYesterday, parseISO } from "date-fns";

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}

export function formatMoney(value: string | number | null | undefined, currency?: string | null) {
  if (value === null || value === undefined || value === "") return "—";
  const numeric = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(numeric)) return String(value);
  try {
    return new Intl.NumberFormat("en-US", {
      style: "currency",
      currency: currency && /^[A-Z]{3}$/.test(currency) ? currency : "USD",
      minimumFractionDigits: 2,
      maximumFractionDigits: 2,
    }).format(numeric);
  } catch {
    return `${currency ?? ""} ${numeric.toFixed(2)}`.trim();
  }
}

export function formatCompact(value: number) {
  return new Intl.NumberFormat("en-US", { notation: "compact", maximumFractionDigits: 1 }).format(
    value,
  );
}

export function parseDate(value: string | null | undefined) {
  if (!value) return null;
  try {
    const date = value.length <= 10 ? parseISO(`${value}T12:00:00`) : parseISO(value);
    return Number.isNaN(date.getTime()) ? null : date;
  } catch {
    return null;
  }
}

export function formatDate(value: string | null | undefined, fallback = "—") {
  const date = parseDate(value);
  return date ? format(date, "MMM d, yyyy") : fallback;
}

export function formatDateTime(value: string | null | undefined, fallback = "—") {
  const date = parseDate(value);
  return date ? format(date, "MMM d, yyyy · HH:mm") : fallback;
}

export function relativeTime(value: string | null | undefined, fallback = "—") {
  const date = parseDate(value);
  if (!date) return fallback;
  if (isToday(date)) return `Today, ${format(date, "HH:mm")}`;
  if (isYesterday(date)) return `Yesterday, ${format(date, "HH:mm")}`;
  const distance = formatDistanceToNowStrict(date, { addSuffix: true });
  return distance;
}

export function shortId(value: string, length = 8) {
  return value.slice(0, length);
}

export function initials(name: string | null | undefined) {
  if (!name) return "?";
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return "?";
  if (parts.length === 1) return parts[0]!.slice(0, 2).toUpperCase();
  return `${parts[0]![0] ?? ""}${parts[parts.length - 1]![0] ?? ""}`.toUpperCase();
}

export function titleCase(value: string) {
  return value
    .replace(/[_-]+/g, " ")
    .replace(/\b\w/g, (letter) => letter.toUpperCase());
}

export function humanizeAction(action: string) {
  const map: Record<string, string> = {
    "auth.login": "Signed in",
    "auth.logout": "Signed out",
    "document.uploaded": "Document uploaded",
    "processing.started": "Processing started",
    "processing.completed": "Processing completed",
    "processing.failed": "Processing failed",
    "processing.retry_requested": "Processing retry requested",
    "review.approved": "Document approved",
    "review.rejected": "Document rejected",
    "review.in_review": "Review started",
    "review.correction": "Field corrected",
    "document.field_corrected": "Field corrected",
    "document.validation_rerun": "Validation re-run",
    "document.critical_override": "Critical issue overridden",
    "document.deleted": "Document deleted",
    "duplicate.confirmed": "Duplicate confirmed",
    "duplicate.dismissed": "Duplicate dismissed",
    "duplicate.deferred": "Duplicate deferred",
    "export.requested": "Export requested",
    "export.completed": "Export completed",
    "export.downloaded": "Export downloaded",
    "settings.updated": "Settings updated",
    "member.role_changed": "Member role changed",
    "member.removed": "Member removed",
    "workspace.created": "Workspace created",
  };
  return map[action] ?? titleCase(action.split(".").pop() ?? action);
}

export function percent(value: number, total: number) {
  if (!total) return 0;
  return Math.round((value / total) * 100);
}

export function truncate(value: string, length = 48) {
  return value.length > length ? `${value.slice(0, length - 1)}…` : value;
}

export const currencyOptions = ["USD", "EUR", "GBP", "CAD", "AUD", "JPY", "INR", "CHF", "SGD"];

export function initialsColor(seed: string) {
  const palette = [
    "bg-[#e4efe6] text-[#2f6148]",
    "bg-[#f3e7d5] text-[#8a5725]",
    "bg-[#e5edf2] text-[#3f647c]",
    "bg-[#f0e5ea] text-[#7b435a]",
    "bg-[#ece9dd] text-[#5d5843]",
  ];
  let hash = 0;
  for (let i = 0; i < seed.length; i += 1) hash = (hash * 31 + seed.charCodeAt(i)) % 997;
  return palette[hash % palette.length]!;
}
