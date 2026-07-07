import { useEffect, useRef, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { StatusDot } from "@/components/StatusDot";
import { useListen } from "@/hooks/useListen";
import { exchangeTicker, type Ticker } from "@/api/exchange";
import { splitMarket } from "@/api/coin";
import { cn } from "@/lib/utils";

interface Props {
  market: string;
}

type WsKind = "online" | "offline" | "reconnecting" | "error";

function aggregateWs(a: WsKind, b: WsKind): WsKind {
  if (a === "error" && b === "error") return "error";
  if (a === "error" || b === "error") return "reconnecting";
  if (a === "reconnecting" || b === "reconnecting") return "reconnecting";
  if (a === "offline" || b === "offline") return "offline";
  return "online";
}

interface WsStatusPayload {
  kind: "connected" | "disconnected" | "error";
  message?: string;
}

interface TickerEventPayload {
  stream?: string;
  data?: Record<string, Ticker>;
}

function formatNum(s: string | undefined, digits = 2): string {
  if (!s) return "—";
  const n = parseFloat(s);
  if (!Number.isFinite(n)) return s;
  return n.toLocaleString(undefined, {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  });
}

function formatPairLabel(market: string): string {
  const m = market.toUpperCase();
  if (m.endsWith("USDT")) return `${m.slice(0, -4)}/USDT`;
  if (m.endsWith("USDC")) return `${m.slice(0, -4)}/USDC`;
  if (m.endsWith("BTC")) return `${m.slice(0, -3)}/BTC`;
  return m;
}

export function TopBar({ market }: Props) {
  const qc = useQueryClient();
  const { base, quote } = splitMarket(market);
  const baseUpper = base.toUpperCase();
  const quoteUpper = quote.toUpperCase();
  const [publicStatus, setPublicStatus] = useState<WsKind>("online");
  const [privateStatus, setPrivateStatus] = useState<WsKind>("online");
  const [wsError, setWsError] = useState<string | null>(null);
  const [priceFlash, setPriceFlash] = useState<"up" | "down" | null>(null);
  const prevPriceRef = useRef<string | null>(null);

  useListen<WsStatusPayload>("exchange:ws:public", (p) => {
    if (p.kind === "connected") setPublicStatus("online");
    else if (p.kind === "disconnected") setPublicStatus("reconnecting");
    else {
      setPublicStatus("error");
      if (p.message) setWsError(p.message);
    }
  });

  useListen<WsStatusPayload>("exchange:ws:private", (p) => {
    if (p.kind === "connected") setPrivateStatus("online");
    else if (p.kind === "disconnected") setPrivateStatus("reconnecting");
    else {
      setPrivateStatus("error");
      if (p.message) setWsError(p.message);
    }
  });

  const wsKind = aggregateWs(publicStatus, privateStatus);

  useEffect(() => {
    if (wsKind === "online") setWsError(null);
  }, [wsKind]);

  // WS 实时更新 ticker
  useListen<TickerEventPayload>("exchange:tickers", (p) => {
    if (!p.data) return;
    const tickerData = p.data[market];
    if (tickerData) {
      qc.setQueryData(["exchange", "ticker", market], tickerData);
    }
  });

  const tickerQ = useQuery({
    queryKey: ["exchange", "ticker", market],
    queryFn: () => exchangeTicker(market),
  });

  const ticker = tickerQ.data ?? null;

  // 价格变化闪烁
  useEffect(() => {
    const currentPrice = ticker?.last;
    if (!currentPrice) return;

    const prevPrice = prevPriceRef.current;
    if (prevPrice !== null && prevPrice !== currentPrice) {
      const curr = parseFloat(currentPrice);
      const prev = parseFloat(prevPrice);
      if (Number.isFinite(curr) && Number.isFinite(prev)) {
        setPriceFlash(curr > prev ? "up" : "down");
        const timer = setTimeout(() => setPriceFlash(null), 500);
        return () => clearTimeout(timer);
      }
    }
    prevPriceRef.current = currentPrice;
  }, [ticker?.last]);

  const change = ticker?.price_change_percent
    ? parseFloat(ticker.price_change_percent)
    : null;
  const priceColor =
    change === null
      ? "text-foreground"
      : change > 0
      ? "text-success"
      : change < 0
      ? "text-destructive"
      : "text-foreground";
  const changeColor =
    change === null
      ? "text-muted"
      : change > 0
      ? "text-success"
      : change < 0
      ? "text-destructive"
      : "text-muted";

  return (
    <div className="h-9 shrink-0 border-b border-border bg-surface flex items-center px-3 gap-5 text-xs">
      <span className="font-bold">{formatPairLabel(market)}</span>
      <span
        className={cn(
          "text-base font-bold tabular-nums font-mono transition-colors duration-300",
          priceColor,
          priceFlash === "up" && "bg-success/20",
          priceFlash === "down" && "bg-destructive/20"
        )}
      >
        {formatNum(ticker?.last, 2)}
      </span>
      <span className={cn("tabular-nums font-mono", changeColor)}>
        {change === null ? "—" : `${change >= 0 ? "+" : ""}${change.toFixed(2)}%`}
      </span>
      <div className="flex gap-4">
        <div>
          <span className="text-muted">24H涨跌</span>{" "}
          <span className={cn("font-mono tabular-nums", changeColor)}>
            {change === null ? "—" : `${change >= 0 ? "+" : ""}${change.toFixed(2)}%`}
          </span>
        </div>
        <div>
          <span className="text-muted">最高</span>{" "}
          <span className="font-mono tabular-nums">{formatNum(ticker?.high, 2)}</span>
        </div>
        <div>
          <span className="text-muted">最低</span>{" "}
          <span className="font-mono tabular-nums">{formatNum(ticker?.low, 2)}</span>
        </div>
        <div>
          <span className="text-muted">成交量</span>{" "}
          <span className="font-mono tabular-nums">{formatNum(ticker?.volume, 0)} {baseUpper}</span>
        </div>
        <div>
          <span className="text-muted">成交额</span>{" "}
          <span className="font-mono tabular-nums">{formatNum(ticker?.amount, 2)} {quoteUpper}</span>
        </div>
      </div>

      <div className="ml-auto flex items-center gap-2">
        {(wsKind === "error" || wsKind === "reconnecting") && wsError && (
          <span
            className={`text-[10px] truncate max-w-[300px] animate-pulse ${wsKind === "error" ? "text-destructive" : "text-warning"}`}
            title={wsError}
          >
            {wsError}
          </span>
        )}
        {wsKind === "online" && (
          <span className="text-success text-[10px]">已连接</span>
        )}
        {wsKind === "reconnecting" && !wsError && (
          <span className="text-warning text-[10px] animate-pulse">部分连接异常</span>
        )}
        <StatusDot kind={wsKind} />
      </div>
    </div>
  );
}
