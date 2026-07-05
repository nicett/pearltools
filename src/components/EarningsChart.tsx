import { useMemo } from "react";
import {
  Bar,
  CartesianGrid,
  ComposedChart,
  Line,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import { useTheme } from "next-themes";
import type { HourlyAmount, HourlyShareRow } from "@/api/mining";

interface Props {
  credited: HourlyAmount[];
  pending?: HourlyAmount[];
  hashrate?: HourlyShareRow[];
}

// ponytail: 保留本地版本，坐标轴用 toFixed(1) 紧凑显示，与 utils.formatHashrate(toFixed(2)) 视觉约定不同
function formatHashrate(h: number): string {
  if (h >= 1e12) return (h / 1e12).toFixed(1) + " TH/s";
  if (h >= 1e9) return (h / 1e9).toFixed(1) + " GH/s";
  if (h >= 1e6) return (h / 1e6).toFixed(1) + " MH/s";
  return h.toFixed(0) + " H/s";
}

export function EarningsChart({ credited, pending, hashrate }: Props) {
  const { resolvedTheme } = useTheme();
  const isDark = resolvedTheme === "dark";

  const chartData = useMemo(() => {
    if (!credited || credited.length === 0) return [];

    // 构建已分配收益映射
    const creditedMap = new Map<number, number>();
    for (const d of credited) {
      if (d.hour > 0) {
        creditedMap.set(d.hour, d.amount_atomic / 1e8);
      }
    }

    // 构建未分配收益映射
    const pendingMap = new Map<number, number>();
    if (pending) {
      for (const d of pending) {
        if (d.hour > 0) {
          pendingMap.set(d.hour, d.amount_atomic / 1e8);
        }
      }
    }

    // 构建算力映射
    const hashrateMap = new Map<number, number>();
    if (hashrate) {
      for (const h of hashrate) {
        if (h.total_share_sum > 0 && h.share_sum > 0) {
          const personalHashrate = (h.share_sum / h.total_share_sum) * h.pool_hashrate;
          hashrateMap.set(h.hour, personalHashrate);
        }
      }
    }

    // 合并所有小时
    const allHours = new Set<number>([
      ...creditedMap.keys(),
      ...pendingMap.keys(),
      ...hashrateMap.keys(),
    ]);
    if (allHours.size === 0) return [];

    const sortedHours = Array.from(allHours).sort((a, b) => a - b);

    return sortedHours.map((h) => {
      const timeStr = new Date(h * 1000).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
      const c = creditedMap.get(h) ?? 0;
      const p = pendingMap.get(h) ?? 0;
      return {
        time: timeStr,
        credited: c,
        pending: p,
        amount: c + p, // 总收益 = 已分配 + 未分配
        hashrate: hashrateMap.get(h) ?? 0,
      };
    });
  }, [credited, pending, hashrate]);

  if (chartData.length === 0) {
    return (
      <div className="flex h-full items-center justify-center text-xs text-muted">
        暂无收益数据
      </div>
    );
  }

  const hasHashrate = chartData.some((d) => d.hashrate > 0);

  return (
    <ResponsiveContainer width="100%" height="100%">
      <ComposedChart data={chartData} margin={{ top: 4, right: 4, left: 0, bottom: 0 }}>
        <CartesianGrid
          strokeDasharray="3 3"
          stroke={isDark ? "rgba(100,116,139,0.15)" : "rgba(203,213,225,0.5)"}
          vertical={false}
        />
        <XAxis
          dataKey="time"
          stroke={isDark ? "#94a3b8" : "#64748b"}
          fontSize={9}
          tickLine={false}
          axisLine={false}
          interval="preserveStartEnd"
        />
        <YAxis
          yAxisId="amount"
          stroke={isDark ? "#94a3b8" : "#64748b"}
          fontSize={9}
          tickLine={false}
          axisLine={false}
          tickFormatter={(v: unknown) => typeof v === "number" ? v.toFixed(2) : String(v)}
          width={40}
          orientation="right"
        />
        {hasHashrate && (
          <YAxis
            yAxisId="hashrate"
            stroke="transparent"
            tickLine={false}
            axisLine={false}
            tickFormatter={() => ""}
            width={0}
          />
        )}
        <Tooltip
          contentStyle={{
            background: isDark ? "#1e293b" : "#ffffff",
            border: `1px solid ${isDark ? "#334155" : "#e2e8f0"}`,
            borderRadius: 0,
            fontSize: 11,
            fontFamily: "monospace",
            padding: "8px 10px",
            color: isDark ? "#e2e8f0" : "#1e293b",
            boxShadow: isDark ? "0 4px 12px rgba(0,0,0,0.4)" : "0 4px 12px rgba(0,0,0,0.1)",
          }}
          labelStyle={{
            color: isDark ? "#94a3b8" : "#64748b",
            marginBottom: 4,
          }}
          itemStyle={{
            color: isDark ? "#e2e8f0" : "#1e293b",
          }}
          labelFormatter={(label) => `时间: ${label}`}
          formatter={(value: unknown, name: unknown) => {
              const green = isDark ? "rgb(52,211,153)" : "rgb(16,185,129)";
              const yellow = isDark ? "rgb(251,191,36)" : "rgb(245,158,11)";
              const blue = isDark ? "#60a5fa" : "#3b82f6";
              if (name === "amount") {
                return [typeof value === "number" ? value.toFixed(4) + " PRL" : String(value ?? "—"), "总收益"];
              }
              if (name === "credited") {
                return [<span style={{ color: green }}>{typeof value === "number" ? value.toFixed(4) + " PRL" : String(value ?? "—")}</span>, "已分配"];
              }
              if (name === "pending") {
                return [<span style={{ color: yellow }}>{typeof value === "number" ? value.toFixed(4) + " PRL" : String(value ?? "—")}</span>, "未分配"];
              }
              if (name === "hashrate") {
                return [<span style={{ color: blue }}>{typeof value === "number" ? formatHashrate(value) : String(value ?? "—")}</span>, "算力"];
              }
              return [String(value ?? "—"), String(name ?? "")];
            }}
        />
        <Bar
          yAxisId="amount"
          dataKey="credited"
          stackId="earnings"
          fill={isDark ? "rgba(52,211,153,0.6)" : "rgba(16,185,129,0.5)"}
          stroke={isDark ? "rgba(52,211,153,0.8)" : "rgba(16,185,129,0.6)"}
          strokeWidth={1}
          radius={[2, 2, 0, 0]}
          name="credited"
        />
        <Bar
          yAxisId="amount"
          dataKey="pending"
          stackId="earnings"
          fill={isDark ? "rgba(251,191,36,0.4)" : "rgba(245,158,11,0.3)"}
          stroke={isDark ? "rgba(251,191,36,0.6)" : "rgba(245,158,11,0.5)"}
          strokeWidth={1}
          radius={[0, 0, 0, 0]}
          name="pending"
        />
        {hasHashrate && (
          <Line
            yAxisId="hashrate"
            type="monotone"
            dataKey="hashrate"
            stroke={isDark ? "#60a5fa" : "#3b82f6"}
            strokeWidth={2}
            dot={false}
            name="hashrate"
          />
        )}
      </ComposedChart>
    </ResponsiveContainer>
  );
}
