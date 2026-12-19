"use client";

import { useCallback, useRef, useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import {
  AlertCircle,
  ArrowRight,
  CheckCircle2,
  FileText,
  Files,
  Info,
  Loader2,
  LockKeyhole,
  ScanLine,
  ShieldCheck,
  Trash2,
  UploadCloud,
  X,
} from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Progress } from "@/components/ui/feedback";
import { Alert } from "@/components/ui/primitives";
import type { UploadResponse, UploadResult } from "@/lib/api/types";
import { cn } from "@/lib/utils";

const MAX_FILES = 10;
const MAX_BYTES = 15 * 1024 * 1024;
const ACCEPTED = ["application/pdf", "image/jpeg", "image/png", "image/webp"];
const ACCEPTED_EXT = [".pdf", ".jpg", ".jpeg", ".png", ".webp"];

interface PendingFile {
  id: string;
  file: File;
  error: string | null;
}

export function UploadWorkspace() {
  const router = useRouter();
  const inputRef = useRef<HTMLInputElement>(null);
  const xhrRef = useRef<XMLHttpRequest | null>(null);
  const [files, setFiles] = useState<PendingFile[]>([]);
  const [dragging, setDragging] = useState(false);
  const [progress, setProgress] = useState(0);
  const [uploading, setUploading] = useState(false);
  const [results, setResults] = useState<UploadResult[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  const addFiles = useCallback((incoming: FileList | File[]) => {
    setError(null);
    setResults(null);
    const next = [...files];
    for (const file of Array.from(incoming)) {
      if (next.length >= MAX_FILES) {
        setError(`A batch can contain at most ${MAX_FILES} files.`);
        break;
      }
      const extension = `.${file.name.split(".").pop()?.toLowerCase() ?? ""}`;
      const typeOk =
        ACCEPTED.includes(file.type) || (file.type === "" && ACCEPTED_EXT.includes(extension));
      let fileError: string | null = null;
      if (!typeOk || !ACCEPTED_EXT.includes(extension)) {
        fileError = "Unsupported type. Use PDF, JPEG, PNG or WebP.";
      } else if (file.size === 0) {
        fileError = "This file is empty.";
      } else if (file.size > MAX_BYTES) {
        fileError = "Larger than the 15 MB limit.";
      } else if (next.some((entry) => entry.file.name === file.name && entry.file.size === file.size)) {
        fileError = "Already added to this batch.";
      }
      next.push({
        id: `${file.name}-${file.size}-${file.lastModified}-${Math.random().toString(36).slice(2, 6)}`,
        file,
        error: fileError,
      });
    }
    setFiles(next);
  }, [files]);

  function removeFile(id: string) {
    if (uploading) return;
    setFiles((current) => current.filter((entry) => entry.id !== id));
  }

  function upload() {
    const valid = files.filter((entry) => !entry.error);
    if (valid.length === 0) return;
    setUploading(true);
    setProgress(0);
    setError(null);
    setResults(null);

    const form = new FormData();
    for (const entry of valid) form.append("files", entry.file, entry.file.name);

    const xhr = new XMLHttpRequest();
    xhrRef.current = xhr;
    xhr.open("POST", "/api/v1/documents");
    xhr.withCredentials = true;
    xhr.setRequestHeader("Accept", "application/json");

    xhr.upload.onprogress = (event) => {
      if (event.lengthComputable) {
        setProgress(Math.round((event.loaded / event.total) * 100));
      }
    };

    xhr.onload = () => {
      setUploading(false);
      xhrRef.current = null;
      setProgress(100);
      let payload: UploadResponse | { error?: { message?: string } } | null = null;
      try {
        payload = JSON.parse(xhr.responseText);
      } catch {
        payload = null;
      }
      if (xhr.status >= 200 && xhr.status < 300 && payload && "results" in payload) {
        setResults(payload.results);
        const failed = payload.results.filter((result) => result.status === "failed");
        if (failed.length === 0) {
          toast.success("Upload complete", {
            description: `${payload.results.length} document${payload.results.length === 1 ? "" : "s"} queued for processing.`,
          });
        } else {
          toast.warning("Upload finished with issues", {
            description: `${failed.length} file${failed.length === 1 ? "" : "s"} could not be accepted.`,
          });
        }
        setFiles([]);
        router.refresh();
      } else {
        const message =
          (payload && "error" in payload ? payload.error?.message : null) ??
          `Upload failed with status ${xhr.status}.`;
        setError(message);
        toast.error("Upload failed", { description: message });
      }
    };

    xhr.onerror = () => {
      setUploading(false);
      xhrRef.current = null;
      setError("The upload was interrupted. Check that the API is still running and try again.");
    };

    xhr.onabort = () => {
      setUploading(false);
      xhrRef.current = null;
      setProgress(0);
      toast.message("Upload cancelled");
    };

    xhr.send(form);
  }

  function cancel() {
    xhrRef.current?.abort();
  }

  const validCount = files.filter((entry) => !entry.error).length;
  const invalidCount = files.length - validCount;
  const totalBytes = files.reduce((sum, entry) => sum + entry.file.size, 0);

  return (
    <div className="grid gap-5 xl:grid-cols-[1.5fr_1fr]">
      <div className="space-y-4">
        <div
          onDragOver={(event) => {
            event.preventDefault();
            setDragging(true);
          }}
          onDragLeave={(event) => {
            event.preventDefault();
            setDragging(false);
          }}
          onDrop={(event) => {
            event.preventDefault();
            setDragging(false);
            if (event.dataTransfer.files.length) addFiles(event.dataTransfer.files);
          }}
          className={cn(
            "relative flex min-h-[300px] flex-col items-center justify-center overflow-hidden rounded-xl border border-dashed px-6 py-10 text-center transition-colors",
            dragging
              ? "border-pine bg-success-soft/50"
              : "border-line-strong bg-surface hover:border-ink/25 hover:bg-surface-muted/60",
          )}
        >
          <div className="absolute inset-x-0 top-0 h-24 bg-[radial-gradient(ellipse_at_top,rgba(47,97,72,0.08),transparent_70%)]" />
          <span
            className={cn(
              "relative flex size-14 items-center justify-center rounded-2xl border shadow-sm transition-transform",
              dragging ? "scale-105 border-pine/30 bg-surface text-pine" : "border-line bg-paper text-pine",
            )}
          >
            <UploadCloud className="size-6" />
          </span>
          <h2 className="relative mt-5 font-display text-xl font-semibold text-ink">
            {dragging ? "Drop to add documents" : "Drop documents here"}
          </h2>
          <p className="relative mt-2 max-w-sm text-[12.5px] leading-relaxed text-muted">
            PDF, JPEG, PNG or WebP. Up to {MAX_FILES} files per batch, 15 MB each. The server checks
            magic bytes and PDF structure before storing anything.
          </p>
          <div className="relative mt-5 flex items-center gap-2">
            <Button type="button" onClick={() => inputRef.current?.click()} disabled={uploading}>
              <Files /> Choose files
            </Button>
            <span className="text-[10.5px] text-muted">or drag and drop</span>
          </div>
          <input
            ref={inputRef}
            type="file"
            multiple
            accept={ACCEPTED.join(",")}
            className="sr-only"
            onChange={(event) => {
              if (event.target.files?.length) addFiles(event.target.files);
              event.target.value = "";
            }}
          />
        </div>

        {error ? (
          <Alert tone="danger" title="Upload problem" icon={<AlertCircle />}>
            {error}
          </Alert>
        ) : null}

        {files.length > 0 ? (
          <div className="overflow-hidden rounded-xl border border-line bg-surface">
            <div className="flex items-center justify-between border-b border-line px-4 py-3">
              <div>
                <p className="text-[12px] font-medium text-ink">
                  {files.length} file{files.length === 1 ? "" : "s"} in this batch
                </p>
                <p className="mt-0.5 text-[10.5px] text-muted">
                  {(totalBytes / 1024 / 1024).toFixed(1)} MB total
                  {invalidCount > 0 ? ` · ${invalidCount} need attention` : ""}
                </p>
              </div>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                onClick={() => setFiles([])}
                disabled={uploading}
              >
                Clear
              </Button>
            </div>
            <ul className="divide-y divide-line/80">
              {files.map((entry) => (
                <li key={entry.id} className="flex items-center gap-3 px-4 py-2.5">
                  <span className="flex size-8 shrink-0 items-center justify-center rounded-md border border-line bg-paper text-pine">
                    <FileText className="size-3.5" />
                  </span>
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-[11.5px] font-medium text-ink">{entry.file.name}</p>
                    <p className="mt-0.5 text-[10px] text-muted">
                      {(entry.file.size / 1024).toFixed(0)} KB
                      {entry.error ? ` · ${entry.error}` : " · ready"}
                    </p>
                  </div>
                  {entry.error ? <AlertCircle className="size-3.5 shrink-0 text-danger" /> : null}
                  <button
                    type="button"
                    onClick={() => removeFile(entry.id)}
                    disabled={uploading}
                    className="rounded p-1.5 text-muted hover:bg-paper-deep hover:text-danger disabled:opacity-40"
                    aria-label={`Remove ${entry.file.name}`}
                  >
                    <Trash2 className="size-3.5" />
                  </button>
                </li>
              ))}
            </ul>
            <div className="space-y-3 border-t border-line px-4 py-3">
              {uploading ? (
                <div>
                  <div className="mb-1.5 flex items-center justify-between text-[10.5px] text-muted">
                    <span>Uploading and verifying…</span>
                    <span className="numeric">{progress}%</span>
                  </div>
                  <Progress value={progress} />
                </div>
              ) : null}
              <div className="flex items-center justify-between gap-3">
                <p className="text-[10.5px] text-muted">
                  {validCount} file{validCount === 1 ? "" : "s"} will be queued for processing.
                </p>
                <div className="flex gap-2">
                  {uploading ? (
                    <Button type="button" variant="secondary" size="sm" onClick={cancel}>
                      <X /> Cancel
                    </Button>
                  ) : null}
                  <Button
                    type="button"
                    size="sm"
                    onClick={upload}
                    disabled={validCount === 0 || uploading}
                    loading={uploading}
                  >
                    {uploading ? null : <UploadCloud />}
                    {uploading ? "Uploading" : "Upload batch"}
                  </Button>
                </div>
              </div>
            </div>
          </div>
        ) : null}

        {results ? (
          <div className="overflow-hidden rounded-xl border border-line bg-surface">
            <div className="flex items-center justify-between border-b border-line px-4 py-3">
              <div>
                <p className="text-[12px] font-medium text-ink">Upload results</p>
                <p className="mt-0.5 text-[10.5px] text-muted">
                  {results.filter((result) => result.status !== "failed").length} accepted ·{" "}
                  {results.filter((result) => result.status === "failed").length} rejected
                </p>
              </div>
              <Button asChild variant="ghost" size="sm">
                <Link href="/app/review">
                  Review queue <ArrowRight />
                </Link>
              </Button>
            </div>
            <ul className="divide-y divide-line/80">
              {results.map((result, index) => (
                <li key={`${result.filename}-${index}`} className="flex items-center gap-3 px-4 py-3">
                  {result.status === "failed" ? (
                    <AlertCircle className="size-4 shrink-0 text-danger" />
                  ) : (
                    <CheckCircle2 className="size-4 shrink-0 text-pine" />
                  )}
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-[11.5px] font-medium text-ink">{result.filename}</p>
                    <p className="mt-0.5 text-[10px] text-muted">
                      {result.error ?? (result.status === "queued" ? "Queued for processing" : result.status)}
                    </p>
                  </div>
                  {result.document_id ? (
                    <Button asChild size="sm" variant="secondary">
                      <Link href={`/app/documents/${result.document_id}`}>Open</Link>
                    </Button>
                  ) : null}
                </li>
              ))}
            </ul>
          </div>
        ) : null}
      </div>

      <aside className="space-y-4">
        <div className="rounded-xl border border-line bg-surface p-5">
          <h2 className="text-[12px] font-semibold uppercase tracking-[0.12em] text-ink">What happens next</h2>
          <ol className="mt-4 space-y-4">
            {[
              {
                icon: ShieldCheck,
                title: "Signature verification",
                body: "The server detects the real type from magic bytes and checks the PDF trailer. The browser's content type is ignored.",
              },
              {
                icon: ScanLine,
                title: "Private storage + queue",
                body: "The file is written under a random key and a PostgreSQL job is enqueued. A durable worker picks it up.",
              },
              {
                icon: Info,
                title: "Extraction, then validation",
                body: "OCR text feeds the deterministic rules extractor. Arithmetic, dates, currency and confidence are checked.",
              },
              {
                icon: LockKeyhole,
                title: "A person decides",
                body: "Uncertain documents land in review. Critical mismatches need an explicit, reasoned override.",
              },
            ].map((step, index) => (
              <li key={step.title} className="flex gap-3">
                <span className="flex size-7 shrink-0 items-center justify-center rounded-md border border-line bg-paper text-pine">
                  <step.icon className="size-3.5" />
                </span>
                <div>
                  <p className="text-[11.5px] font-medium text-ink">
                    <span className="mr-1.5 font-mono text-[9.5px] text-muted">0{index + 1}</span>
                    {step.title}
                  </p>
                  <p className="mt-1 text-[10.5px] leading-relaxed text-muted">{step.body}</p>
                </div>
              </li>
            ))}
          </ol>
        </div>

        <div className="rounded-xl border border-[#b96a2f]/30 bg-[#f7ecce] p-4">
          <div className="flex items-start gap-2.5">
            <Info className="mt-0.5 size-3.5 shrink-0 text-amber" />
            <div>
              <p className="text-[11.5px] font-medium text-[#b96a2f]">Deterministic by default</p>
              <p className="mt-1 text-[10.5px] leading-relaxed text-[#394a42]">
                If no AI credentials are configured, extraction uses deterministic label matching.
                Values are labelled heuristic, and confidence is not presented as a probability.
              </p>
            </div>
          </div>
        </div>

        <div className="rounded-xl border border-line bg-surface-muted/60 p-4">
          <div className="flex items-center gap-2">
            <Loader2 className={cn("size-3.5 text-muted", uploading && "animate-spin")} />
            <p className="text-[10.5px] text-muted">
              Worker status is visible on the dashboard. Failed runs can be retried.
            </p>
          </div>
        </div>
      </aside>
    </div>
  );
}
