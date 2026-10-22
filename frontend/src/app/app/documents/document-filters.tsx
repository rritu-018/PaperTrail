"use client";

import { useState, useTransition } from "react";
import { usePathname, useRouter, useSearchParams } from "next/navigation";
import { Search, SlidersHorizontal, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";

const processingOptions = [
  { value: "all", label: "Any processing status" },
  { value: "review_required", label: "Review required" },
  { value: "completed", label: "Completed" },
  { value: "failed", label: "Failed" },
  { value: "queued", label: "Queued" },
];

const reviewOptions = [
  { value: "all", label: "Any review status" },
  { value: "not_reviewed", label: "Not reviewed" },
  { value: "in_review", label: "In review" },
  { value: "approved", label: "Approved" },
  { value: "rejected", label: "Rejected" },
];

const validationOptions = [
  { value: "all", label: "Any validation" },
  { value: "invalid", label: "Needs correction" },
  { value: "warnings", label: "Warnings" },
  { value: "valid", label: "No issues" },
];

const typeOptions = [
  { value: "all", label: "Any document type" },
  { value: "supplier_invoice", label: "Supplier invoice" },
  { value: "sales_invoice", label: "Sales invoice" },
  { value: "receipt", label: "Receipt" },
  { value: "credit_note", label: "Credit note" },
  { value: "purchase_order", label: "Purchase order" },
  { value: "other", label: "Other" },
];

const sortOptions = [
  { value: "created_at:desc", label: "Newest first" },
  { value: "created_at:asc", label: "Oldest first" },
  { value: "document_date:desc", label: "Document date ↓" },
  { value: "total_amount:desc", label: "Largest total" },
  { value: "vendor_name:asc", label: "Vendor A–Z" },
  { value: "updated_at:desc", label: "Recently updated" },
];

export function DocumentFilters({ total }: { total: number }) {
  const searchParams = useSearchParams();

  // The panel is keyed by the committed search term so navigating (back/forward or
  // "clear filters") re-seeds the input without a state-syncing effect.
  return <DocumentFiltersPanel key={searchParams.get("search") ?? ""} total={total} />;
}

function DocumentFiltersPanel({ total }: { total: number }) {
  const router = useRouter();
  const pathname = usePathname();
  const searchParams = useSearchParams();
  const [pending, startTransition] = useTransition();
  const [search, setSearch] = useState(searchParams.get("search") ?? "");

  const currentSort = `${searchParams.get("sort") ?? "created_at"}:${searchParams.get("direction") ?? "desc"}`;

  function update(patch: Record<string, string | null>, keepPage = false) {
    const params = new URLSearchParams(searchParams.toString());
    for (const [key, value] of Object.entries(patch)) {
      if (!value || value === "all" || value === "") params.delete(key);
      else params.set(key, value);
    }
    if (!keepPage) params.delete("page");
    const query = params.toString();
    startTransition(() => router.push(query ? `${pathname}?${query}` : pathname));
  }

  const hasFilters =
    ["search", "processing", "review", "validation", "document_type", "from", "to", "approved_only", "has_duplicates"].some(
      (key) => searchParams.has(key),
    );

  return (
    <div className="rounded-xl border border-line bg-surface p-3 shadow-[0_1px_0_rgba(255,255,255,0.7)_inset]">
      <div className="flex flex-col gap-2.5 lg:flex-row lg:items-center">
        <form
          className="flex min-w-0 flex-1 items-center gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            update({ search: search.trim() || null });
          }}
        >
          <div className="relative min-w-0 flex-1">
            <Search className="pointer-events-none absolute left-3 top-1/2 size-3.5 -translate-y-1/2 text-muted/70" />
            <Input
              value={search}
              onChange={(event) => setSearch(event.target.value)}
              placeholder="Search vendor, document number or filename…"
              className="h-9 pl-9 text-[12.5px]"
              aria-label="Search documents"
            />
            {search ? (
              <button
                type="button"
                onClick={() => {
                  setSearch("");
                  update({ search: null });
                }}
                className="absolute right-2 top-1/2 -translate-y-1/2 rounded p-1 text-muted hover:text-ink"
                aria-label="Clear search"
              >
                <X className="size-3" />
              </button>
            ) : null}
          </div>
          <Button type="submit" size="sm" variant="secondary" loading={pending}>
            Search
          </Button>
        </form>

        <div className="flex flex-wrap items-center gap-2">
          <FilterSelect
            value={searchParams.get("processing") ?? "all"}
            onChange={(value) => update({ processing: value })}
            options={processingOptions}
            label="Processing status"
          />
          <FilterSelect
            value={searchParams.get("review") ?? "all"}
            onChange={(value) => update({ review: value })}
            options={reviewOptions}
            label="Review status"
          />
          <FilterSelect
            value={searchParams.get("validation") ?? "all"}
            onChange={(value) => update({ validation: value })}
            options={validationOptions}
            label="Validation status"
          />
          <FilterSelect
            value={searchParams.get("document_type") ?? "all"}
            onChange={(value) => update({ document_type: value })}
            options={typeOptions}
            label="Document type"
          />
          <FilterSelect
            value={currentSort}
            onChange={(value) => {
              const [sort = "", direction = "desc"] = value.split(":");
              if (sort) update({ sort, direction: direction || "desc" });
            }}
            options={sortOptions}
            label="Sort order"
            className="min-w-[150px]"
          />
        </div>
      </div>

      <div className="mt-2.5 flex flex-wrap items-center justify-between gap-2 border-t border-line/70 pt-2.5">
        <p className="text-[10.5px] text-muted">
          <span className="font-medium text-ink-soft">{total}</span> document{total === 1 ? "" : "s"} match
          {hasFilters ? " the current filters" : " in this workspace"}
        </p>
        <div className="flex items-center gap-2">
          <label className="flex cursor-pointer items-center gap-1.5 text-[10.5px] text-muted">
            <input
              type="checkbox"
              checked={searchParams.get("approved_only") === "true"}
              onChange={(event) => update({ approved_only: event.target.checked ? "true" : null })}
              className="size-3.5 rounded border-line-strong accent-[#2f6148]"
            />
            Approved only
          </label>
          <label className="flex cursor-pointer items-center gap-1.5 text-[10.5px] text-muted">
            <input
              type="checkbox"
              checked={searchParams.get("has_duplicates") === "true"}
              onChange={(event) => update({ has_duplicates: event.target.checked ? "true" : null })}
              className="size-3.5 rounded border-line-strong accent-[#2f6148]"
            />
            Has duplicates
          </label>
          {hasFilters ? (
            <button
              type="button"
              onClick={() => startTransition(() => router.push(pathname))}
              className="inline-flex items-center gap-1 rounded px-1.5 py-1 text-[10.5px] text-amber hover:bg-amber-soft"
            >
              <SlidersHorizontal className="size-3" /> Clear filters
            </button>
          ) : null}
        </div>
      </div>
    </div>
  );
}

function FilterSelect({
  value,
  onChange,
  options,
  label,
  className,
}: {
  value: string;
  onChange: (value: string) => void;
  options: { value: string; label: string }[];
  label: string;
  className?: string;
}) {
  return (
    <Select value={value} onValueChange={onChange}>
      <SelectTrigger className={`h-9 w-auto min-w-[126px] text-[11.5px] ${className ?? ""}`} aria-label={label}>
        <SelectValue placeholder={label} />
      </SelectTrigger>
      <SelectContent>
        {options.map((option) => (
          <SelectItem key={option.value} value={option.value}>
            {option.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}
