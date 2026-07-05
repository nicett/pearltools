import { useMemo } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Area,
  AreaChart,
  CartesianGrid,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import { useTheme } from "next-themes";
import { useListen } from "@/hooks/useListen";
import { exchangeDepth, type OrderBookDepth } from "@/api/exchange";

interface Props {
  market: string;
}

interface DepthEventPayload {
  stream?: string;
  data?: {
    asks?: [string, string][];
    bids?: [string, string][];
    sequence?: number;
  };
}

/**
 * 深度图（Binance/OKX 标准）：
 *
 * - X 轴：价格（从低到高）
 * - 左半（绿）：买单累积深度（从最优买价向左累加）
 * - 右半（红）：卖单累积深度（从最优卖价向右累加）
 * - 中间：当前价分界线
 *
 * 数据来源：REST exchangeDepth(market, 50) + WS exchange:depth 实时更新。
 */
export function DepthChart({ market }: Props) {
  const { resolvedTheme } = useTheme();
  const isDark = resolvedTheme === "dark";
  const qc = useQueryClient();

  // WS 实时更新深度数据
  useListen<DepthEventPayload>("exchange:depth", (p) => {
    const stream = (p.stream ?? "").toLowerCase();
    if (stream && !stream.startsWith(market.toLowerCase())) return;
    if (!p.data) return;

    qc.setQueryData<OrderBookDepth | undefined>(
      ["exchange", "depth", market],
      (prev) => {
        if (!prev) return prev;
        const mergeLevels = (
          existing: { price: string; amount: string }[],
          diff: [string, string][],
          side: "ask" | "bid",
        ) => {
          const map = new Map<string, string>();
          for (const lvl of existing) map.set(lvl.price, lvl.amount);
          for (const [price, amount] of diff) {
            const amt = parseFloat(amount);
            if (!Number.isFinite(amt) || amt === 0) {
              map.delete(price);
            } else {
              map.set(price, amount);
            }
          }
          const arr = Array.from(map.entries()).map(([price, amount]) => ({ price, amount }));
          arr.sort((a, b) => {
            const pa = parseFloat(a.price);
            const pb = parseFloat(b.price);
            return side === "ask" ? pa - pb : pb - pa;
          });
          return arr;
        };

        return {
          asks: mergeLevels(prev.asks ?? [], p.data!.asks ?? [], "ask"),
          bids: mergeLevels(prev.bids ?? [], p.data!.bids ?? [], "bid"),
          sequence: p.data!.sequence ?? prev.sequence,
        };
      },
    );
  });

  const depthQ = useQuery({
    queryKey: ["exchange", "depth", market],
    queryFn: () => exchangeDepth({ market, limit: 50 }),
    refetchInterval: 30_000,
  });

  const chartData = useMemo(() => {
    const depth = depthQ.data as OrderBookDepth | undefined;
    if (!depth) return [];

    const bids = (depth.bids ?? [])
      .map((l) => ({ price: parseFloat(l.price), amount: parseFloat(l.amount) }))
      .filter((d) => Number.isFinite(d.price) && Number.isFinite(d.amount))
      .sort((a, b) => b.price - a.price); // 买盘从高到低

    const asks = (depth.asks ?? [])
      .map((l) => ({ price: parseFloat(l.price), amount: parseFloat(l.amount) }))
      .filter((d) => Number.isFinite(d.price) && Number.isFinite(d.amount))
      .sort((a, b) => a.price - b.price); // 卖盘从低到高

    if (bids.length === 0 && asks.length === 0) return [];

    // 累积：买单从最优买价向左（低价方向）累加，卖单从最优卖价向右（高价方向）累加
    const bidCum: { price: number; bidTotal: number }[] = [];
    let bidSum = 0;
    for (const b of bids) {
      bidSum += b.amount;
      bidCum.push({ price: b.price, bidTotal: bidSum });
    }
    bidCum.reverse(); // 价格升序

    const askCum: { price: number; askTotal: number }[] = [];
    let askSum = 0;
    for (const a of asks) {
      askSum += a.amount;
      askCum.push({ price: a.price, askTotal: askSum });
    }

    // 合并为统一数据点
    const allPrices = new Set<number>();
    for (const d of bidCum) allPrices.add(d.price);
    for (const d of askCum) allPrices.add(d.price);

    const priceArr = Array.from(allPrices).sort((a, b) => a - b);
    const bidMap = new Map(bidCum.map((d) => [d.price, d.bidTotal]));
    const askMap = new Map(askCum.map((d) => [d.price, d.askTotal]));

    return priceArr.map((price) => ({
      price,
      bid: bidMap.get(price) ?? null,
      ask: askMap.get(price) ?? null,
    }));
  }, [depthQ.data]);

  if (chartData.length === 0) {
    return (
      <div className="flex h-full items-center justify-center text-xs text-muted">
        暂无深度数据
      </div>
    );
  }

  return (
    <div className="h-full w-full">
      <ResponsiveContainer width="100%" height="100%">
        <AreaChart data={chartData} margin={{ top: 4, right: 4, left: 0, bottom: 0 }}>
          <defs>
            <linearGradient id="bidGrad" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="hsl(142 71% 45%)" stopOpacity={0.5} />
              <stop offset="100%" stopColor="hsl(142 71% 45%)" stopOpacity={0.05} />
            </linearGradient>
            <linearGradient id="askGrad" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="hsl(0 84% 60%)" stopOpacity={0.5} />
              <stop offset="100%" stopColor="hsl(0 84% 60%)" stopOpacity={0.05} />
            </linearGradient>
          </defs>
          <CartesianGrid
            strokeDasharray="3 3"
            stroke={isDark ? "rgba(148,163,184,0.1)" : "rgba(100,116,139,0.15)"}
          />
          <XAxis
            dataKey="price"
            stroke={isDark ? "hsl(220 9% 60%)" : "hsl(220 9% 40%)"}
            fontSize={10}
            tickFormatter={(v: unknown) => (typeof v === "number" ? v.toFixed(2) : String(v))}
          />
          <YAxis
            stroke={isDark ? "hsl(220 9% 60%)" : "hsl(220 9% 40%)"}
            fontSize={10}
            width={60}
          />
          <Tooltip
            contentStyle={{
              background: isDark ? "hsl(220 13% 12%)" : "hsl(0 0% 100%)",
              border: `1px solid ${isDark ? "hsl(220 13% 25%)" : "hsl(220 13% 85%)"}`,
              borderRadius: 6,
              fontSize: 11,
            }}
            labelFormatter={(v) => `价格: ${Number(v).toFixed(4)}`}
            formatter={(value: unknown, name: unknown) => [
              typeof value === "number" ? value.toFixed(2) : String(value ?? "—"),
              name === "bid" ? "买单深度" : name === "ask" ? "卖单深度" : String(name ?? ""),
            ]}
          />
          <Area
            type="stepAfter"
            dataKey="bid"
            stroke="hsl(142 71% 45%)"
            fill="url(#bidGrad)"
            strokeWidth={1.5}
            connectNulls={false}
          />
          <Area
            type="stepBefore"
            dataKey="ask"
            stroke="hsl(0 84% 60%)"
            fill="url(#askGrad)"
            strokeWidth={1.5}
            connectNulls={false}
          />
        </AreaChart>
      </ResponsiveContainer>
    </div>
  );
}
