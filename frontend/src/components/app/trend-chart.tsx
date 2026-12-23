"use client";

import {
  Area,
  AreaChart,
  CartesianGrid,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import type { TrendPoint } from "@/lib/api/types";

function formatDay(value: string) {
  const date = new Date(`${value}T12:00:00`);
  return date.toLocaleDateString("en-US", { month: "short", day: "numeric" });
}

export function TrendChart({ data }: { data: TrendPoint[] }) {
  return (
    <div className="h-[260px] w-full">
      <ResponsiveContainer width="100%" height="100%">
        <AreaChart data={data} margin={{ top: 8, right: 8, left: -22, bottom: 0 }}>
          <defs>
            <linearGradient id="uploadedFill" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="var(--pine)" stopOpacity={0.26} />
              <stop offset="100%" stopColor="var(--pine)" stopOpacity={0.01} />
            </linearGradient>
            <linearGradient id="approvedFill" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="var(--gold)" stopOpacity={0.2} />
              <stop offset="100%" stopColor="var(--gold)" stopOpacity={0.01} />
            </linearGradient>
          </defs>
          <CartesianGrid vertical={false} stroke="var(--line)" strokeDasharray="3 5" />
          <XAxis
            dataKey="date"
            tickFormatter={formatDay}
            tickLine={false}
            axisLine={false}
            tick={{ fill: "var(--muted)", fontSize: 10 }}
            minTickGap={28}
          />
          <YAxis
            allowDecimals={false}
            tickLine={false}
            axisLine={false}
            tick={{ fill: "var(--muted)", fontSize: 10 }}
            width={38}
          />
          <Tooltip
            cursor={{ stroke: "var(--line-strong)", strokeDasharray: "3 4" }}
            content={({ active, payload, label }) => {
              if (!active || !payload?.length) return null;
              return (
                <div className="rounded-lg border border-line bg-surface px-3 py-2 shadow-lift">
                  <p className="text-[10px] font-medium uppercase tracking-[0.12em] text-muted">
                    {formatDay(String(label))}
                  </p>
                  {payload.map((entry) => (
                    <p key={entry.dataKey as string} className="mt-1 flex items-center gap-2 text-[11.5px] text-ink">
                      <span
                        className="size-1.5 rounded-full"
                        style={{ background: entry.dataKey === "approved" ? "var(--gold)" : "var(--pine)" }}
                      />
                      <span className="capitalize text-muted">{entry.dataKey as string}</span>
                      <span className="ml-auto font-medium numeric">{entry.value as number}</span>
                    </p>
                  ))}
                </div>
              );
            }}
          />
          <Area
            type="monotone"
            dataKey="uploaded"
            stroke="var(--pine)"
            strokeWidth={2}
            fill="url(#uploadedFill)"
            dot={false}
            activeDot={{ r: 3.5, stroke: "var(--surface)", strokeWidth: 2 }}
          />
          <Area
            type="monotone"
            dataKey="approved"
            stroke="var(--gold)"
            strokeWidth={1.7}
            fill="url(#approvedFill)"
            dot={false}
            activeDot={{ r: 3.5, stroke: "var(--surface)", strokeWidth: 2 }}
          />
        </AreaChart>
      </ResponsiveContainer>
    </div>
  );
}
