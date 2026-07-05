import { useCallback, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useListen } from "@/hooks/useListen";
import { exchangeTrades, type Trade } from "@/api/exchange";
import { cn } from "@/lib/utils";

interface Props {
  market: string;
  maxRows?: number;
}

interface TradeEventPayload {
  stream?: string;
  data?: Trade | Trade[];
}

function formatTime(iso: string): string {
  if (!iso) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  const ss = String(d.getSeconds()).padStart(2, "0");
  return `${hh}:${mm}:${ss}`;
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

export function RecentTradesPanel({ market, maxRows = 100 }: Props) {
  const qc = useQueryClient();
  const [flashId, setFlashId] = useState<number | null>(null);

  // 使用 React Query 缓存存储 trades，页面切换时数据保持
  const tradesQ = useQuery({
    queryKey: ["exchange", "trades", market],
    queryFn: () => exchangeTrades({ market, limit: maxRows }),
    staleTime: 30_000,
  });

  const trades = tradesQ.data ?? [];

  // WS 实时更新：直接操作 React Query 缓存
  const handleWsTrade = useCallback(
    (p: TradeEventPayload) => {
      const stream = (p.stream ?? "").toLowerCase();
      if (stream && !stream.startsWith(market.toLowerCase())) return;
      if (!p.data) return;
      const arr: Trade[] = Array.isArray(p.data) ? p.data : [p.data];
      if (arr.length === 0) return;

      qc.setQueryData<Trade[]>(
        ["exchange", "trades", market],
        (prev) => {
          if (!prev) return arr.slice(0, maxRows);

          // 去重：用 Set 存储已有 ID
          const seen = new Set(prev.map((t) => t.id));
          const fresh = arr.filter((t) => !seen.has(t.id));
          if (fresh.length === 0) return prev;

          // 新数据 prepend，超过 maxRows 出队
          const next = [...fresh, ...prev];
          return next.slice(0, maxRows);
        },
      );

      const newest = arr[arr.length - 1];
      setFlashId(newest.id);
      setTimeout(() => setFlashId((cur) => (cur === newest.id ? null : cur)), 600);
    },
    [market, maxRows, qc],
  );

  useListen<TradeEventPayload>("exchange:trades", handleWsTrade);

  return (
    <div className="flex flex-col h-full min-h-0 overflow-hidden bg-surface font-mono text-[11px]">
      <div className="flex items-center justify-between border-b border-border px-2 py-1.5 text-[11px] text-muted shrink-0">
        <span>最近成交</span>
        <span>{trades.length}</span>
      </div>
      <div className="grid grid-cols-[1fr_1fr_1fr] gap-1 border-b border-border px-2 py-1 text-[10px] text-muted shrink-0">
        <span>价格</span>
        <span className="text-right">数量</span>
        <span className="text-right">时间</span>
      </div>
      <div className="flex-1 overflow-y-auto">
        {trades.length === 0 && !tradesQ.isLoading ? (
          <p className="py-4 text-center text-muted">暂无成交</p>
        ) : (
          trades.map((t) => (
            <div
              key={t.id}
              className={cn(
                "grid h-5 grid-cols-[1fr_1fr_1fr] items-center gap-1 px-2 hover:bg-muted/30",
                t.side === "sell" ? "text-destructive" : "text-success",
                flashId === t.id && (t.side === "sell" ? "bg-destructive/15" : "bg-success/15"),
              )}
            >
              <span className="tabular-nums">{formatPrice(t.price)}</span>
              <span className="tabular-nums text-right">{formatAmount(t.amount)}</span>
              <span className="tabular-nums text-right text-muted">{formatTime(t.created_at)}</span>
            </div>
          ))
        )}
      </div>
    </div>
  );
}
