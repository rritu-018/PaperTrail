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
    <div className="h-[240px] w-full">
      <ResponsiveContainer width="100%" height="100%">
        <AreaChart data={data} margin={{ top: 8, right: 8, left: -22, bottom: 0 }}>
          <defs>
            <linearGradient id="uploadedFill" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="#2f6148" stopOpacity={0.22} />
              <stop offset="100%" stopColor="#2f6148" stopOpacity={0.01} />
            </linearGradient>
            <linearGradient id="approvedFill" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="#c99a4b" stopOpacity={0.18} />
              <stop offset="100%" stopColor="#c99a4b" stopOpacity={0.01} />
            </linearGradient>
          </defs>
          <CartesianGrid vertical={false}             stroke="#e2dccd" strokeDasharray="3 5" />
          <XAxis
            dataKey="date"
            tickFormatter={formatDay}
            tickLine={false}
            axisLine={false}
            tick={{ fill: "#6c7a72", fontSize: 10 }}
            minTickGap={28}
          />
          <YAxis
            allowDecimals={false}
            tickLine={false}
            axisLine={false}
            tick={{ fill: "#6c7a72", fontSize: 10 }}
            width={38}
          />
          <Tooltip
            cursor={{ stroke: "#cec6b4", strokeDasharray: "3 4" }}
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
                        style={{ background: entry.dataKey === "approved" ? "#c99a4b" : "#2f6148" }}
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
            stroke="#2f6148"
            strokeWidth={1.8}
            fill="url(#uploadedFill)"
            activeDot={{ r: 3, strokeWidth: 0 }}
          />
          <Area
            type="monotone"
            dataKey="approved"
            stroke="#c99a4b"
            strokeWidth={1.5}
            fill="url(#approvedFill)"
            activeDot={{ r: 3, strokeWidth: 0 }}
          />
        </AreaChart>
      </ResponsiveContainer>
    </div>
  );
}
