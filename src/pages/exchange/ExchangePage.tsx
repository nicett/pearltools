import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { useQuery } from "@tanstack/react-query";
import { Button } from "@/components/ui/button";
import { exchangeMarket } from "@/api/exchange";
import { TopBar } from "./components/TopBar";
import { KlineChart } from "./components/KlineChart";
import { DepthChart } from "./components/DepthChart";
import { OrderBookPanel } from "./components/OrderBookPanel";
import { RecentTradesPanel } from "./components/RecentTradesPanel";
import { AssetsPanel } from "./components/AssetsPanel";
import { DualOrderForm } from "./components/DualOrderForm";
import { BottomTabs } from "./components/BottomTabs";
import { useCoinStore } from "@/store/coin";

const MARKET = "prlusdt";

const PERIODS = [
  { value: 1, label: "1m" },
  { value: 15, label: "15m" },
  { value: 60, label: "1H" },
  { value: 240, label: "4H" },
  { value: 1440, label: "1D" },
  { value: 10080, label: "1W" },
];

export function ExchangePage() {
  const activeCoin = useCoinStore((s) => s.activeCoin);
  const isSwitching = useCoinStore((s) => s.isSwitching);
  if (!isSwitching && activeCoin !== "prl") {
    return (
      <div className="flex h-full items-center justify-center text-muted text-sm">
        交易所仅支持 PRL 币种，切回 PRL 后查看
      </div>
    );
  }
  return (
    <div className="relative h-full">
      {isSwitching && (
        <div className="absolute inset-0 z-50 flex items-center justify-center bg-background/80 backdrop-blur-sm">
          <p className="text-sm text-muted">切换币种中，请稍候…</p>
        </div>
      )}
      <ExchangePageInner />
    </div>
  );
}

function ExchangePageInner() {
  const navigate = useNavigate();
  const [chartView, setChartView] = useState<"kline" | "depth">("kline");
  const [period, setPeriod] = useState(15);

  const marketQ = useQuery({
    queryKey: ["exchange", "market", MARKET],
    queryFn: () => exchangeMarket(MARKET),
  });

  const err = marketQ.error
    ? String(
        (marketQ.error as { message?: unknown })?.message ?? marketQ.error
      )
    : null;
  const notConfigured =
    err !== null &&
    (err.includes("私有接口需要") || err.includes("api_key / api_secret"));

  if (notConfigured) {
    return (
      <div className="flex items-center justify-center h-full bg-background">
        <div className="text-center space-y-4">
          <p className="text-muted">
            交易所尚未配置 API 密钥，请先在设置页面添加交易所 API 配置。
          </p>
          <Button onClick={() => navigate("/settings")}>前往设置</Button>
        </div>
      </div>
    );
  }

  return (
    <div className="flex flex-col h-full overflow-hidden bg-background">
      <TopBar market={MARKET} />

      {/* 三列：左盘口 | 中 K线+下单 | 右(成交+资产) */}
      <div
        className="flex-1 min-h-0"
        style={{
          display: "grid",
          gridTemplateColumns: "220px 1fr 200px",
          gridTemplateRows: "1fr",
        }}
      >
        {/* LEFT: Order book */}
        <div className="min-h-0 overflow-hidden hidden lg:block border-r border-border">
          <OrderBookPanel market={MARKET} />
        </div>

        {/* CENTER: Chart + Order form */}
        <div
          className="min-h-0 min-w-0"
          style={{
            display: "grid",
            gridTemplateRows: "2.5fr 1.5fr",
          }}
        >
          <div className="flex flex-col min-h-0 overflow-hidden border-b border-border">
            <div className="flex items-center justify-between border-b border-border px-2 py-0.5 shrink-0">
              <div className="flex items-center gap-0.5">
                {PERIODS.map((p) => (
                  <button
                    key={p.value}
                    onClick={() => setPeriod(p.value)}
                    className={`px-2 py-0.5 text-[10px] font-medium transition-colors ${
                      period === p.value
                        ? "bg-primary text-primary-foreground"
                        : "text-muted hover:text-foreground hover:bg-muted/50"
                    }`}
                  >
                    {p.label}
                  </button>
                ))}
              </div>
              <div className="flex items-center gap-0.5">
                <button
                  onClick={() => setChartView("kline")}
                  className={`px-2 py-0.5 text-[10px] font-medium transition-colors ${
                    chartView === "kline"
                      ? "bg-primary text-primary-foreground"
                      : "text-muted hover:text-foreground hover:bg-muted/50"
                  }`}
                >
                  K线
                </button>
                <button
                  onClick={() => setChartView("depth")}
                  className={`px-2 py-0.5 text-[10px] font-medium transition-colors ${
                    chartView === "depth"
                      ? "bg-primary text-primary-foreground"
                      : "text-muted hover:text-foreground hover:bg-muted/50"
                  }`}
                >
                  深度
                </button>
              </div>
            </div>
            <div className="relative flex-1 min-h-0">
              {chartView === "kline" ? (
                <KlineChart market={MARKET} period={period} />
              ) : (
                <DepthChart market={MARKET} />
              )}
            </div>
          </div>
          <div className="min-h-0 overflow-hidden">
            <DualOrderForm market={MARKET} />
          </div>
        </div>

        {/* RIGHT: Trades + Assets */}
        <div className="min-h-0 overflow-hidden hidden lg:flex flex-col border-l border-border">
          <div className="flex-1 min-h-0 border-b border-border">
            <RecentTradesPanel market={MARKET} maxRows={100} />
          </div>
          <div className="flex-1 min-h-0">
            <AssetsPanel />
          </div>
        </div>
      </div>

      <BottomTabs market={MARKET} />
    </div>
  );
}
