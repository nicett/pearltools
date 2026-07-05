import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTheme } from "next-themes";
import { useQuery } from "@tanstack/react-query";
import {
  CandlestickSeries,
  ColorType,
  createChart,
  HistogramSeries,
  type IChartApi,
  type ISeriesApi,
  type CandlestickData,
  type HistogramData,
  type Time,
} from "lightweight-charts";

import { exchangeKline, type Trade } from "@/api/exchange";
import { useListen } from "@/hooks/useListen";

interface Props {
  market: string;
  period: number;
}

interface TradeEventPayload {
  stream?: string;
  data?: Trade | Trade[];
}

interface OHLCV {
  time: number;
  open: number;
  high: number;
  low: number;
  close: number;
  volume: number;
  change: number;
  changePct: number;
}

const KLINE_LIMIT = 200;

/**
 * 把 SafeTrade k-line `[ts, open, high, low, close, volume]` 转成 candlestick + volume 数据。
 */
function parseKline(raw: unknown): { candles: CandlestickData[]; volumes: HistogramData[] } {
  if (!Array.isArray(raw)) return { candles: [], volumes: [] };
  const candles: CandlestickData[] = [];
  const volumes: HistogramData[] = [];
  for (const row of raw) {
    if (!Array.isArray(row) || row.length < 6) continue;
    const ts = Number(row[0]);
    const open = Number(row[1]);
    const high = Number(row[2]);
    const low = Number(row[3]);
    const close = Number(row[4]);
    const vol = Number(row[5]);
    if (!Number.isFinite(ts) || !Number.isFinite(open) || !Number.isFinite(high) || !Number.isFinite(low) || !Number.isFinite(close)) continue;
    candles.push({ time: ts as Time, open, high, low, close });
    volumes.push({
      time: ts as Time,
      value: vol,
      color: close >= open ? "rgba(34,197,94,0.4)" : "rgba(239,68,68,0.4)",
    });
  }
  candles.sort((a, b) => (a.time as number) - (b.time as number));
  volumes.sort((a, b) => (a.time as number) - (b.time as number));
  return { candles, volumes };
}

/**
 * 从原始 kline 数据中按 time 查找 OHLCV。
 */
function findOHLCV(raw: unknown, time: number): OHLCV | null {
  if (!Array.isArray(raw)) return null;
  for (const row of raw) {
    if (!Array.isArray(row) || row.length < 6) continue;
    if (Number(row[0]) !== time) continue;
    const open = Number(row[1]);
    const high = Number(row[2]);
    const low = Number(row[3]);
    const close = Number(row[4]);
    const volume = Number(row[5]);
    const change = close - open;
    const changePct = open !== 0 ? (change / open) * 100 : 0;
    return { time, open, high, low, close, volume, change, changePct };
  }
  return null;
}

/**
 * K 线图表（Binance/OKX 专业版）。
 *
 * - 蜡烛图 + 成交量柱状图（底部 20%）
 * - 十字光标跟踪：左上角实时显示 OHLCV 数据
 * - 主题适配：next-themes
 */
export function KlineChart({ market, period }: Props) {
  const { resolvedTheme } = useTheme();
  const isDark = resolvedTheme === "dark";

  const containerRef = useRef<HTMLDivElement | null>(null);
  const chartRef = useRef<IChartApi | null>(null);
  const candleRef = useRef<ISeriesApi<"Candlestick"> | null>(null);
  const volumeRef = useRef<ISeriesApi<"Histogram"> | null>(null);
  const rawRef = useRef<unknown>(null);
  const periodRef = useRef(period);
  const [hovered, setHovered] = useState<OHLCV | null>(null);

  // 保持 period 引用最新
  useEffect(() => { periodRef.current = period; }, [period]);

  // WS 实时更新最新 K 线
  useListen<TradeEventPayload>("exchange:trades", (p) => {
    const stream = (p.stream ?? "").toLowerCase();
    if (stream && !stream.startsWith(market.toLowerCase())) return;
    if (!p.data) return;

    const candle = candleRef.current;
    const volume = volumeRef.current;
    if (!candle || !volume) return;

    const trades: Trade[] = Array.isArray(p.data) ? p.data : [p.data];
    if (trades.length === 0) return;

    const periodSec = periodRef.current * 60; // period 是分钟

    for (const trade of trades) {
      const tradeTime = Math.floor(new Date(trade.created_at).getTime() / 1000);
      const candleTime = Math.floor(tradeTime / periodSec) * periodSec;
      const price = parseFloat(trade.price);
      const amount = parseFloat(trade.amount);

      if (!Number.isFinite(price) || !Number.isFinite(amount)) continue;

      // 获取当前蜡烛数据
      const currentData = candle.data() as CandlestickData[];
      const lastCandle = currentData.length > 0 ? currentData[currentData.length - 1] : null;

      if (lastCandle && (lastCandle.time as number) === candleTime) {
        // 更新当前蜡烛
        candle.update({
          time: candleTime as Time,
          open: lastCandle.open,
          high: Math.max(lastCandle.high, price),
          low: Math.min(lastCandle.low, price),
          close: price,
        });
        // 更新成交量
        const currentVolumes = volume.data() as HistogramData[];
        const lastVol = currentVolumes.length > 0 ? currentVolumes[currentVolumes.length - 1] : null;
        if (lastVol && (lastVol.time as number) === candleTime) {
          volume.update({
            time: candleTime as Time,
            value: (lastVol.value ?? 0) + amount,
            color: price >= lastCandle.open ? "rgba(34,197,94,0.4)" : "rgba(239,68,68,0.4)",
          });
        }
      } else if (!lastCandle || (lastCandle.time as number) < candleTime) {
        // 新蜡烛
        candle.update({
          time: candleTime as Time,
          open: price,
          high: price,
          low: price,
          close: price,
        });
        volume.update({
          time: candleTime as Time,
          value: amount,
          color: "rgba(34,197,94,0.4)",
        });
      }
    }
  });

  const klineQ = useQuery({
    queryKey: ["exchange", "kline", market, period, KLINE_LIMIT],
    queryFn: () => exchangeKline({ market, period, limit: KLINE_LIMIT }),
    refetchInterval: 30_000,
  });

  const { candles, volumes } = useMemo(() => parseKline(klineQ.data), [klineQ.data]);

  // 十字光标回调：提取当前悬停的 K 线 OHLCV 数据
  const onCrosshair = useCallback(
    (param: { time?: Time; seriesData?: Map<unknown, unknown> }) => {
      if (!param.time || !rawRef.current) {
        setHovered(null);
        return;
      }
      const ts = param.time as number;
      const data = findOHLCV(rawRef.current, ts);
      setHovered(data);
    },
    [],
  );

  // 创建 chart（mount 一次）
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;

    const chart = createChart(el, {
      autoSize: true,
      layout: {
        background: { type: ColorType.Solid, color: "transparent" },
        textColor: isDark ? "#cbd5e1" : "#334155",
      },
      grid: {
        vertLines: { color: isDark ? "rgba(148,163,184,0.1)" : "rgba(100,116,139,0.15)" },
        horzLines: { color: isDark ? "rgba(148,163,184,0.1)" : "rgba(100,116,139,0.15)" },
      },
      crosshair: { mode: 0 },
      rightPriceScale: {
        borderColor: isDark ? "rgba(148,163,184,0.2)" : "rgba(100,116,139,0.3)",
        scaleMargins: { top: 0.1, bottom: 0.25 },
      },
      timeScale: {
        borderColor: isDark ? "rgba(148,163,184,0.2)" : "rgba(100,116,139,0.3)",
        timeVisible: true,
        secondsVisible: false,
      },
    });

    // 蜡烛图
    const candle = chart.addSeries(CandlestickSeries, {
      upColor: "hsl(142 71% 45%)",
      downColor: "hsl(0 84% 60%)",
      borderUpColor: "hsl(142 71% 45%)",
      borderDownColor: "hsl(0 84% 60%)",
      wickUpColor: "hsl(142 71% 45%)",
      wickDownColor: "hsl(0 84% 60%)",
    });

    // 成交量柱状图 — 底部 20% 区域
    const volume = chart.addSeries(HistogramSeries, {
      priceFormat: { type: "volume" },
      priceScaleId: "volume",
    });
    chart.priceScale("volume").applyOptions({
      scaleMargins: { top: 0.8, bottom: 0 },
    });

    chartRef.current = chart;
    candleRef.current = candle;
    volumeRef.current = volume;

    // 订阅十字光标事件
    chart.subscribeCrosshairMove(onCrosshair);

    return () => {
      chart.unsubscribeCrosshairMove(onCrosshair);
      chart.remove();
      chartRef.current = null;
      candleRef.current = null;
      volumeRef.current = null;
    };
    // mount 一次；颜色变化通过下方 effect 单独处理
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // 主题切换
  useEffect(() => {
    const chart = chartRef.current;
    if (!chart) return;
    chart.applyOptions({
      layout: {
        background: { type: ColorType.Solid, color: "transparent" },
        textColor: isDark ? "#cbd5e1" : "#334155",
      },
      grid: {
        vertLines: { color: isDark ? "rgba(148,163,184,0.1)" : "rgba(100,116,139,0.15)" },
        horzLines: { color: isDark ? "rgba(148,163,184,0.1)" : "rgba(100,116,139,0.15)" },
      },
    });
  }, [isDark]);

  // 数据更新
  useEffect(() => {
    const candle = candleRef.current;
    const volume = volumeRef.current;
    const chart = chartRef.current;
    if (!candle || !volume || !chart) return;
    rawRef.current = klineQ.data;
    candle.setData(candles);
    volume.setData(volumes);
    if (candles.length > 0) {
      chart.timeScale().fitContent();
    }
  }, [candles, volumes, klineQ.data]);

  return (
    <div className="flex h-full min-h-0 flex-col">
      {/* OHLCV 跟踪栏 — 固定在图表上方，不遮挡内容 */}
      {hovered ? (
        <div className="flex shrink-0 items-center gap-4 border-b border-border bg-surface px-3 py-1 font-mono text-[11px] tabular-nums">
          <span className="text-muted">
            {new Date(hovered.time * 1000).toLocaleString(undefined, {
              month: "2-digit",
              day: "2-digit",
              hour: "2-digit",
              minute: "2-digit",
            })}
          </span>
          <span>
            <span className="text-muted">O </span>
            <span>{hovered.open.toFixed(2)}</span>
          </span>
          <span>
            <span className="text-muted">H </span>
            <span className="text-success">{hovered.high.toFixed(2)}</span>
          </span>
          <span>
            <span className="text-muted">L </span>
            <span className="text-destructive">{hovered.low.toFixed(2)}</span>
          </span>
          <span>
            <span className="text-muted">C </span>
            <span className={hovered.change >= 0 ? "text-success" : "text-destructive"}>
              {hovered.close.toFixed(2)}
            </span>
          </span>
          <span>
            <span className="text-muted">Vol </span>
            <span>{formatVolume(hovered.volume)}</span>
          </span>
          <span className={hovered.changePct >= 0 ? "text-success" : "text-destructive"}>
            {hovered.changePct >= 0 ? "+" : ""}
            {hovered.changePct.toFixed(2)}%
          </span>
        </div>
      ) : (
        <div className="flex shrink-0 items-center border-b border-border bg-surface px-3 py-1 text-[11px] text-muted">
          悬停K线查看数据
        </div>
      )}

      {/* 图表区 */}
      <div className="relative min-h-0 flex-1">
        <div ref={containerRef} className="h-full w-full" />
        {klineQ.isFetching && (
          <div className="absolute right-2 top-2 z-10">
            <span className="inline-block h-3 w-3 animate-spin rounded-full border-2 border-muted-foreground/40 border-t-foreground" />
          </div>
        )}
        {candles.length === 0 && !klineQ.isLoading && (
          <p className="absolute inset-x-0 top-1/2 text-center text-xs text-muted">
            暂无 K 线数据
          </p>
        )}
      </div>
    </div>
  );
}

function formatVolume(v: number): string {
  if (v >= 1e9) return (v / 1e9).toFixed(2) + "B";
  if (v >= 1e6) return (v / 1e6).toFixed(2) + "M";
  if (v >= 1e3) return (v / 1e3).toFixed(1) + "K";
  return v.toFixed(0);
}
