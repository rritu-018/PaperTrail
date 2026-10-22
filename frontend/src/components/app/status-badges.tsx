import { Badge, processingTone, reviewTone, validationTone } from "@/components/ui/badge";
import { cn } from "@/lib/utils";

export function ProcessingBadge({ status, label }: { status: string; label?: string }) {
  const labelMap: Record<string, string> = {
    queued: "Queued",
    uploaded: "Uploaded",
    extracting: "Extracting",
    validating: "Validating",
    completed: "Completed",
    review_required: "Review required",
    failed: "Failed",
  };
  return (
    <Badge variant={processingTone(status)} dot>
      {label ?? labelMap[status] ?? status}
    </Badge>
  );
}

export function ReviewBadge({ status, label }: { status: string; label?: string }) {
  const labelMap: Record<string, string> = {
    not_reviewed: "Not reviewed",
    in_review: "In review",
    approved: "Approved",
    rejected: "Rejected",
  };
  return <Badge variant={reviewTone(status)}>{label ?? labelMap[status] ?? status}</Badge>;
}

export function ValidationBadge({ status, label }: { status: string; label?: string }) {
  const labelMap: Record<string, string> = {
    valid: "No issues",
    warnings: "Warnings",
    invalid: "Needs correction",
    not_validated: "Not validated",
  };
  return <Badge variant={validationTone(status)}>{label ?? labelMap[status] ?? status}</Badge>;
}

export function SeverityBadge({ severity }: { severity: string }) {
  const variant =
    severity === "critical" ? "danger" : severity === "error" ? "danger" : severity === "warning" ? "warning" : "info";
  return (
    <Badge variant={variant} className="capitalize">
      {severity}
    </Badge>
  );
}

export function FileTypeIcon({ mime, className }: { mime?: string | null; className?: string }) {
  const isImage = mime?.startsWith("image/");
  return (
    <span
      className={cn(
        "flex size-8 shrink-0 items-center justify-center rounded-md border text-[9px] font-semibold uppercase tracking-wide",
        isImage ? "border-info/20 bg-info-soft text-info" : "border-danger/15 bg-danger-soft/60 text-danger",
        className,
      )}
    >
      {isImage ? "IMG" : "PDF"}
    </span>
  );
}
