import { useEffect, useMemo, useRef } from "react";
import { useTheme } from "next-themes";
import { useQuery } from "@tanstack/react-query";
import {
  AreaSeries,
  ColorType,
  createChart,
  type IChartApi,
  type ISeriesApi,
  type Time,
} from "lightweight-charts";
import { exchangeKline } from "@/api/exchange";

interface Props {
  market?: string;
}

/**
 * 24h 价格走势图 — lightweight-charts 纯面积图。
 *
 * 风格参照 pearl-compute.pages.dev：
 * - 面积图：价格走势（cyan 线 + 渐变填充）
 * - 占满容器（autoSize: true）
 * - 无柱状图、无 LOGO
 */
export function PriceChart({ market = "prlusdt" }: Props) {
  const { resolvedTheme } = useTheme();
  const isDark = resolvedTheme === "dark";
  const containerRef = useRef<HTMLDivElement | null>(null);
  const chartRef = useRef<IChartApi | null>(null);
  const seriesRef = useRef<ISeriesApi<"Area"> | null>(null);

  const klineQ = useQuery({
    queryKey: ["exchange", "kline", market, 15, 96],
    queryFn: () => exchangeKline({ market, period: 15, limit: 96 }),
    refetchInterval: 60_000,
  });

  const chartData = useMemo(() => {
    const raw = klineQ.data;
    if (!Array.isArray(raw)) return [];
    return raw
      .filter((row: unknown[]) => Array.isArray(row) && row.length >= 5)
      .map((row: unknown[]) => ({
        time: Number(row[0]) as Time,
        value: Number(row[4]), // close price
      }))
      .filter((d) => Number.isFinite(d.value) && d.value > 0)
      .sort((a, b) => (a.time as number) - (b.time as number));
  }, [klineQ.data]);

  // 创建 chart
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const chart = createChart(el, {
      autoSize: true,
      layout: {
        background: { type: ColorType.Solid, color: "transparent" },
        textColor: isDark ? "#666" : "#888",
        attributionLogo: false,
      },
      grid: {
        vertLines: { color: isDark ? "rgba(34,34,34,0.3)" : "rgba(224,224,224,0.5)" },
        horzLines: { color: isDark ? "rgba(34,34,34,0.3)" : "rgba(224,224,224,0.5)" },
      },
      rightPriceScale: {
        borderColor: isDark ? "#222" : "#e0e0e0",
        scaleMargins: { top: 0.1, bottom: 0.1 },
      },
      timeScale: {
        borderColor: isDark ? "#222" : "#e0e0e0",
        timeVisible: true,
        secondsVisible: false,
      },
      crosshair: { mode: 0 },
    });

    const series = chart.addSeries(AreaSeries, {
      lineColor: "hsl(187 100% 50%)",
      topColor: "hsl(187 100% 50% / 0.3)",
      bottomColor: "hsl(187 100% 50% / 0)",
      lineWidth: 2,
    });

    chartRef.current = chart;
    seriesRef.current = series;

    return () => {
      chart.remove();
      chartRef.current = null;
      seriesRef.current = null;
    };
    // mount 一次
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // 主题变化
  useEffect(() => {
    const chart = chartRef.current;
    if (!chart) return;
    chart.applyOptions({
      layout: {
        background: { type: ColorType.Solid, color: "transparent" },
        textColor: isDark ? "#666" : "#888",
      },
      grid: {
        vertLines: { color: isDark ? "rgba(34,34,34,0.3)" : "rgba(224,224,224,0.5)" },
        horzLines: { color: isDark ? "rgba(34,34,34,0.3)" : "rgba(224,224,224,0.5)" },
      },
      rightPriceScale: { borderColor: isDark ? "#222" : "#e0e0e0" },
      timeScale: { borderColor: isDark ? "#222" : "#e0e0e0" },
    });
  }, [isDark]);

  // 数据更新
  useEffect(() => {
    const series = seriesRef.current;
    const chart = chartRef.current;
    if (!series || !chart) return;
    if (chartData.length === 0) return;
    series.setData(chartData);
    chart.timeScale().fitContent();
  }, [chartData]);

  return (
    <div className="relative h-full w-full">
      <div ref={containerRef} className="h-full w-full" />
      {chartData.length === 0 && !klineQ.isLoading && (
        <p className="absolute inset-x-0 top-1/2 text-center text-xs text-muted">
          暂无价格数据
        </p>
      )}
    </div>
  );
}
