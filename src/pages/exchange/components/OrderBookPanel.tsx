import { useMemo, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useListen } from "@/hooks/useListen";
import { exchangeDepth, type OrderBookDepth } from "@/api/exchange";
import { splitMarket } from "@/api/coin";
import { useOrderFormStore } from "@/store/orderForm";
import { cn } from "@/lib/utils";

interface Props {
  market: string;
  depthLimit?: number;
}

interface DepthEventPayload {
  stream?: string;
  data?: {
    bids?: [string, string][];
    asks?: [string, string][];
    sequence?: number;
  };
}

function formatPrice(p: string): string {
  const n = parseFloat(p);
  if (!Number.isFinite(n)) return p;
  return n.toLocaleString(undefined, {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  });
}

function formatAmount(a: string): string {
  const n = parseFloat(a);
  if (!Number.isFinite(n)) return a;
  return n.toLocaleString(undefined, {
    minimumFractionDigits: 4,
    maximumFractionDigits: 4,
  });
}

/**
 * 合并 WS depth diff 到现有盘口。
 *
 * SafeTrade 的 `<market>.depth` WS 推送是**增量**：每条只含变化的价位。
 * 合并规则（与 Binance/Kraken/Bybit 标准一致）：
 * - amount === "0" 或 0 → 删除该价位
 * - 其他 → 设置（新增或覆盖）
 *
 * 合并后按价格排序：asks 升序（最低在前），bids 降序（最高在前）。
 */
function mergeLevels(
  existing: { price: string; amount: string }[],
  diff: [string, string][],
  side: "ask" | "bid",
): { price: string; amount: string }[] {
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
}

/**
 * 盘口面板（专业版）：去 Card 框，紧凑行高 h-5，深度色块从右向左。
 *
 * - 初始数据：`exchangeDepth` REST 查询（limit=50 默认）。
 * - 实时更新：`exchange:depth` event 携带 `{stream, data:{bids, asks}}`。
 *   SafeTrade WS 是**增量** diff，使用 mergeLevels 本地合并而非整体替换。
 * - 重连定时：每 30s REST refetch 一次做对账（防 WS 漏推/乱序）
 * - 点击价格写入 `useOrderFormStore.selectedPrice`，由 OrderForm 监听以预填限价单价格。
 */
export function OrderBookPanel({ market, depthLimit = 50 }: Props) {
  const qc = useQueryClient();
  const setPrice = useOrderFormStore((s) => s.setPrice);
  const [flashKey, setFlashKey] = useState(0);
  const { base, quote } = splitMarket(market);
  const baseUpper = base.toUpperCase();
  const quoteUpper = quote.toUpperCase();

  const depthQ = useQuery({
    queryKey: ["exchange", "depth", market],
    queryFn: () => exchangeDepth({ market, limit: depthLimit }),
    refetchInterval: 30_000,
  });

  useListen<DepthEventPayload>("exchange:depth", (p) => {
    const stream = (p.stream ?? "").toLowerCase();
    if (stream && !stream.startsWith(market.toLowerCase())) return;
    const data = p.data;
    if (!data) return;
    qc.setQueryData<OrderBookDepth | undefined>(
      ["exchange", "depth", market],
      (prev) => {
        const prevAsks = prev?.asks ?? [];
        const prevBids = prev?.bids ?? [];
        return {
          asks: mergeLevels(prevAsks, data.asks ?? [], "ask"),
          bids: mergeLevels(prevBids, data.bids ?? [], "bid"),
          sequence: data.sequence ?? prev?.sequence,
        };
      },
    );
    setFlashKey((k) => k + 1);
  });

  const depth = depthQ.data ?? null;

  // 展示用：top N 档。
  // asks 升序（mergeLevels 排序），flex-col-reverse 视觉反转 → 降序（最高在上）
  // bids 降序（mergeLevels 排序），flex-col 正序 → 降序（最高在上）
  // 最优卖价和最优买价都在靠近中间价线的位置。
  const displayLimit = 15;
  const { asks, bids, lastPrice, maxTotal } = useMemo(() => {
    const a = (depth?.asks ?? []).slice(0, displayLimit);
    const b = (depth?.bids ?? []).slice(0, displayLimit);
    const bestAsk = a[0]?.price ? parseFloat(a[0].price) : NaN;
    const bestBid = b[0]?.price ? parseFloat(b[0].price) : NaN;
    let mid: string | null = null;
    if (Number.isFinite(bestAsk) && Number.isFinite(bestBid)) {
      mid = ((bestAsk + bestBid) / 2).toString();
    } else if (Number.isFinite(bestAsk)) {
      mid = String(bestAsk);
    } else if (Number.isFinite(bestBid)) {
      mid = String(bestBid);
    }
    const askTotals = a.map((l) => parseFloat(l.amount) || 0);
    const bidTotals = b.map((l) => parseFloat(l.amount) || 0);
    const max = Math.max(...askTotals, ...bidTotals, 1);
    return { asks: a, bids: b, lastPrice: mid, maxTotal: max };
  }, [depth]);

  return (
    <div className="flex h-full min-h-0 flex-col overflow-hidden bg-surface font-mono text-[11px]">
      <div className="flex items-center justify-between border-b border-border px-2 py-1.5 text-[11px]">
        <span className="font-sans font-medium tracking-wide text-muted">
          盘口
        </span>
        <span className="text-muted">
          {depthQ.isFetching
            ? "更新中"
            : `${depth?.asks?.length ?? 0} / ${depth?.bids?.length ?? 0}`}
        </span>
      </div>

      <div className="grid grid-cols-2 gap-2 border-b border-border px-2 py-1.5 text-[10px] text-muted">
        <span>价格 ({quoteUpper})</span>
        <span className="text-right">数量 ({baseUpper})</span>
      </div>

      <div className="flex flex-1 min-h-0 flex-col">
        <div className="flex-1 overflow-hidden">
          <div className="flex h-full flex-col-reverse">
            {asks.length === 0 ? (
              <p className="py-2 text-center text-muted">—</p>
            ) : (
              asks.map((l, i) => {
                const pct = ((parseFloat(l.amount) || 0) / maxTotal) * 100;
                return (
                  <button
                    key={`ask-${l.price}-${flashKey}-${i}`}
                    onClick={() => setPrice(l.price)}
                    className={cn(
                      "relative grid h-6 w-full grid-cols-2 items-center gap-2 px-2 text-destructive",
                      "hover:bg-destructive/10",
                    )}
                    title="点击填入价格"
                  >
                    <span
                      className="absolute inset-y-0 right-0 bg-destructive/15"
                      style={{ width: `${pct}%` }}
                    />
                    <span className="relative tabular-nums text-left">
                      {formatPrice(l.price)}
                    </span>
                    <span className="relative tabular-nums text-right text-foreground/80">
                      {formatAmount(l.amount)}
                    </span>
                  </button>
                );
              })
            )}
          </div>
        </div>

        <div className="flex items-baseline justify-center gap-2 border-y border-border bg-muted/20 px-2 py-2">
          <span className="font-mono text-base font-semibold tabular-nums">
            {lastPrice ? formatPrice(lastPrice) : "—"}
          </span>
        </div>

        <div className="flex-1 overflow-hidden">
          <div className="flex h-full flex-col">
            {bids.length === 0 ? (
              <p className="py-2 text-center text-muted">—</p>
            ) : (
              bids.map((l, i) => {
                const pct = ((parseFloat(l.amount) || 0) / maxTotal) * 100;
                return (
                  <button
                    key={`bid-${l.price}-${flashKey}-${i}`}
                    onClick={() => setPrice(l.price)}
                    className={cn(
                      "relative grid h-6 w-full grid-cols-2 items-center gap-2 px-2 text-success",
                      "hover:bg-success/10",
                    )}
                    title="点击填入价格"
                  >
                    <span
                      className="absolute inset-y-0 right-0 bg-success/15"
                      style={{ width: `${pct}%` }}
                    />
                    <span className="relative tabular-nums text-left">
                      {formatPrice(l.price)}
                    </span>
                    <span className="relative tabular-nums text-right text-foreground/80">
                      {formatAmount(l.amount)}
                    </span>
                  </button>
                );
              })
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
