import { useState, useEffect } from "react";
import { useNavigate } from "react-router-dom";
import { useQuery } from "@tanstack/react-query";
import { Amount } from "@/components/Amount";
import { Button } from "@/components/ui/button";
import {
  Sheet,
  SheetContent,
  SheetHeader,
  SheetTitle,
  SheetDescription,
} from "@/components/ui/sheet";
import { balanceGet, addressList, transactionsGet } from "@/api/wallet";
import { exchangeTicker, exchangeBalancesSpot } from "@/api/exchange";
import { poolConnections, poolShares, poolMinerOverview, poolSummary } from "@/api/mining";
import { configLoad } from "@/api/system";
import { coinToMarket, splitMarket, COIN_META } from "@/api/coin";
import { PriceChart } from "@/components/PriceChart";
import { EarningsChart } from "@/components/EarningsChart";
import { WithdrawTab } from "@/pages/exchange/components/WithdrawTab";
import { useCoinStore } from "@/store/coin";
import { usePendingSendStore } from "@/store/pendingSend";
import { formatHashrate } from "@/lib/utils";

function formatPrice(s: string | undefined, digits = 2): string {
  if (!s) return "—";
  const n = parseFloat(s);
  if (!Number.isFinite(n)) return s;
  return n.toLocaleString(undefined, { minimumFractionDigits: digits, maximumFractionDigits: digits });
}

function formatAmount(s: string | undefined, digits = 4): string {
  if (!s) return "—";
  const n = parseFloat(s);
  if (!Number.isFinite(n)) return s;
  return n.toLocaleString(undefined, { minimumFractionDigits: digits, maximumFractionDigits: digits });
}

function formatTime(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
}

export function Dashboard() {
  const navigate = useNavigate();
  const [withdrawOpen, setWithdrawOpen] = useState(false);
  const activeCoin = useCoinStore((s) => s.activeCoin);
  const isSwitching = useCoinStore((s) => s.isSwitching);
  const market = coinToMarket(activeCoin);
  const { base, quote } = splitMarket(market);
  const baseSymbol = COIN_META[activeCoin].symbol;
  const quoteUpper = quote.toUpperCase();

  // 冷钱包数据
  const balanceQ = useQuery({ queryKey: ["wallet", "balance"], queryFn: balanceGet });
  const totalDeduction = usePendingSendStore((s) => s.pending.filter((p) => (p.coin ?? "prl") === activeCoin).reduce((sum, p) => sum + p.amountSats, 0));
  const reconcile = usePendingSendStore((s) => s.reconcile);

  const addrQ = useQuery({ queryKey: ["wallet", "addresses"], queryFn: addressList });
  const txQ = useQuery({ queryKey: ["wallet", "transactions", 1, 8], queryFn: () => transactionsGet({ count: 8, skip: 0 }) });

  useEffect(() => {
    if (!txQ.data) return;
    reconcile(txQ.data.transactions, activeCoin);
    const otherCoin = activeCoin === "prl" ? "mdl" : "prl";
    transactionsGet({ count: 50, coin: otherCoin })
      .then((otherData) => reconcile(otherData.transactions, otherCoin))
      .catch(() => {});
  }, [txQ.data, activeCoin]); // eslint-disable-line

  // 交易所数据
  const tickerQ = useQuery({ queryKey: ["exchange", "ticker", market], queryFn: () => exchangeTicker(market) });
  const balSpotQ = useQuery({ queryKey: ["exchange", "balances"], queryFn: exchangeBalancesSpot });

  // 矿池数据
  const configQ = useQuery({ queryKey: ["system", "config"], queryFn: configLoad });
  const defaultAddr = configQ.data?.mining?.pools?.[0]?.default_address ?? "";
  const connQ = useQuery({ queryKey: ["mining", "connections", defaultAddr], queryFn: () => poolConnections(defaultAddr), enabled: !!defaultAddr });
  const overviewQ = useQuery({ queryKey: ["mining", "overview", defaultAddr, "24h"], queryFn: () => poolMinerOverview({ address: defaultAddr, timeWindow: "24h" }), enabled: !!defaultAddr });
  const mdlOverviewQ = useQuery({ queryKey: ["mining", "overview", defaultAddr, "24h", "mdl"], queryFn: () => poolMinerOverview({ address: defaultAddr, timeWindow: "24h", chain: "modelos" }), enabled: !!defaultAddr });
  const summaryQ = useQuery({ queryKey: ["mining", "summary", "24h"], queryFn: () => poolSummary({ timeWindow: "24h" }), enabled: !!defaultAddr });
  const sharesQ = useQuery({ queryKey: ["mining", "shares", defaultAddr, "credited", 1, 20], queryFn: () => poolShares({ address: defaultAddr, status: "credited", page: 1, pageSize: 20 }), enabled: !!defaultAddr });

  const wallet = balanceQ.data;
  const addresses = (addrQ.data?.addresses ?? []).map((a) => a.address);
  const ticker = tickerQ.data;
  const balances = balSpotQ.data ?? [];
  const conn = connQ.data;
  const overview = overviewQ.data;
  const mdlOverview = mdlOverviewQ.data;
  const summary = summaryQ.data;
  const shares = sharesQ.data ?? [];

  const baseBalance = balances.find((b) => b.currency.toLowerCase() === base);
  const quoteBalance = balances.find((b) => b.currency.toLowerCase() === quote);
  const change = ticker?.price_change_percent ? parseFloat(ticker.price_change_percent) : null;

  return (
    <div className="flex h-full flex-col overflow-hidden bg-background">
      {/* 三栏主区 */}
      <div className="flex flex-1 min-h-0 flex-col lg:flex-row">
        {/* 左栏：冷钱包 */}
        <div className="relative w-full lg:w-[300px] shrink-0 border-r border-border flex flex-col">
          <div className="p-4 pb-0 shrink-0">
            <div className="text-[10px] tracking-wider uppercase text-muted font-semibold">WALLET</div>
          </div>

          <div className="p-4 pb-0 shrink-0">
            <div className="text-[10px] text-muted uppercase tracking-wider">Balance</div>
            <div className="text-2xl font-bold text-primary mt-1 tabular-nums">
              {balanceQ.isLoading || (balanceQ.isFetching && !balanceQ.data) ? (
                <span className="animate-pulse text-muted select-none">—.—</span>
              ) : balanceQ.isError && !balanceQ.data ? (
                <span className="text-sm text-destructive">加载失败</span>
              ) : (
                <Amount atoms={Math.max(0, (wallet?.confirmed ?? 0) - totalDeduction)} />
              )}
            </div>
            {wallet && wallet.unconfirmed > 0 && (
              <div className="text-[10px] text-warning mt-1">未确认: <Amount atoms={wallet.unconfirmed} /></div>
            )}
          </div>

          <div className="p-4 pb-0 shrink-0">
            <div className="flex gap-2">
              <Button size="sm" className="flex-1" onClick={() => navigate("/wallet/send")} disabled={!wallet}>发送</Button>
              <Button size="sm" variant="outline" className="flex-1" onClick={() => navigate("/wallet")}>接收</Button>
            </div>
          </div>

          {addresses.length > 0 && (
            <div className="p-4 pb-0 shrink-0 border-t border-border">
              <div className="text-[10px] text-muted uppercase tracking-wider mb-2">Address</div>
              <div className="text-[11px] font-mono break-all text-muted bg-surface-dark p-2 border border-border">
                {addresses[0]}
              </div>
            </div>
          )}

          <div className="p-4 flex-1 min-h-0 overflow-y-auto">
            <div className="border-t border-border pt-3">
              <div className="text-[10px] text-muted uppercase tracking-wider mb-2">Recent Transactions</div>
              {txQ.isLoading ? (
                <div className="text-[11px] text-muted">加载中…</div>
              ) : txQ.isError ? (
                <div className="text-[11px] text-destructive">加载失败</div>
              ) : txQ.data && txQ.data.transactions.length > 0 ? (
                <div className="space-y-1">
                  {txQ.data.transactions.slice(0, 8).map((tx, i) => (
                    <div key={`${tx.txid}-${i}`} className="flex items-center justify-between text-[11px] font-mono">
                      <span className={tx.amount >= 0 ? "text-success" : "text-destructive"}>
                        {tx.amount >= 0 ? "+" : ""}<Amount atoms={Math.abs(tx.amount) * 1e8} />
                      </span>
                      <span className="text-muted">
                        {tx.confirmations > 0 ? `${tx.confirmations}确认` : "未确认"}
                      </span>
                    </div>
                  ))}
                </div>
              ) : (
                <div className="text-[11px] text-muted">暂无交易</div>
              )}
            </div>
          </div>
          {isSwitching && (
            <div className="absolute inset-0 z-50 flex items-center justify-center bg-background/80 backdrop-blur-sm">
              <p className="text-sm text-muted">切换币种中，请稍候…</p>
            </div>
          )}
        </div>

        {/* 中栏：交易所 */}
        <div className="flex-1 min-w-0 border-r border-border flex flex-col">
          <div className="p-4 pb-0 shrink-0">
            <div className="text-[10px] tracking-wider uppercase text-muted font-semibold">EXCHANGE — {baseSymbol}/{quoteUpper}</div>
          </div>

          <div className="p-4 pb-0 shrink-0">
            <div className="flex items-baseline gap-4">
              <span className="text-xl font-bold tabular-nums">${formatPrice(ticker?.last)}</span>
              <span className={`text-sm tabular-nums ${change !== null && change >= 0 ? "text-success" : "text-destructive"}`}>
                {change !== null ? `${change >= 0 ? "+" : ""}${change.toFixed(2)}%` : "—"}
              </span>
              <span className="text-[10px] text-muted">
                H: {formatPrice(ticker?.high)} &nbsp; L: {formatPrice(ticker?.low)} &nbsp; Vol: {formatPrice(ticker?.volume, 0)}
              </span>
            </div>
          </div>

          {/* 24h 价格走势图 */}
          <div className="px-4 pb-0 shrink-0">
            <div className="border border-border h-[240px]">
              <PriceChart market={market} />
            </div>
          </div>

          {/* 资产 */}
          <div className="p-4 pb-0 shrink-0">
            <div className="flex gap-4 text-[11px]">
              <div className="flex-1 border border-border p-2">
                <span className="text-muted">{baseSymbol}:</span> <span className="tabular-nums font-semibold">{formatAmount(baseBalance?.balance)}</span>
              </div>
              <div className="flex-1 border border-border p-2">
                <span className="text-muted">{quoteUpper}:</span> <span className="tabular-nums font-semibold">{formatAmount(quoteBalance?.balance)}</span>
              </div>
            </div>
          </div>

          {/* 快捷交易 */}
          <div className="p-4 pb-0 shrink-0">
            <div className="flex gap-3">
              <div className="flex-1 border border-border p-3 flex flex-col gap-2">
                <div className="flex justify-between text-[10px] text-muted"><span>BUY</span><span>限价</span></div>
                <div className="flex gap-2">
                  <div className="flex-1"><div className="text-[9px] text-muted mb-1">价格</div><div className="border border-border p-1 bg-surface-dark text-xs tabular-nums">0.00</div></div>
                  <div className="flex-1"><div className="text-[9px] text-muted mb-1">数量</div><div className="border border-border p-1 bg-surface-dark text-xs">—</div></div>
                </div>
                <div className="text-[9px] text-muted">可用: {formatAmount(quoteBalance?.balance)} {quoteUpper}</div>
                <div className="bg-success text-white text-center py-1.5 text-[11px] font-semibold cursor-pointer hover:opacity-90">买入 {baseSymbol}</div>
              </div>
              <div className="flex-1 border border-border p-3 flex flex-col gap-2">
                <div className="flex justify-between text-[10px] text-muted"><span>SELL</span><span>限价</span></div>
                <div className="flex gap-2">
                  <div className="flex-1"><div className="text-[9px] text-muted mb-1">价格</div><div className="border border-border p-1 bg-surface-dark text-xs tabular-nums">0.00</div></div>
                  <div className="flex-1"><div className="text-[9px] text-muted mb-1">数量</div><div className="border border-border p-1 bg-surface-dark text-xs">—</div></div>
                </div>
                <div className="text-[9px] text-muted">可用: {formatAmount(baseBalance?.balance)} {baseSymbol}</div>
                <div className="bg-destructive text-white text-center py-1.5 text-[11px] font-semibold cursor-pointer hover:opacity-90">卖出 {baseSymbol}</div>
              </div>
            </div>
          </div>

          {/* 交易所余额 + 提现 */}
          <div className="p-4 flex-1 min-h-0 overflow-y-auto">
            <div className="border-t border-border pt-3">
              <div className="text-[10px] text-muted uppercase tracking-wider mb-2">EXCHANGE BALANCE</div>
              <div className="space-y-2">
                <div className="flex justify-between text-[11px]">
                  <span className="text-muted">{baseSymbol}</span>
                  <span className="tabular-nums font-semibold">{formatAmount(baseBalance?.balance)}</span>
                </div>
                <div className="flex justify-between text-[11px]">
                  <span className="text-muted">{quoteUpper}</span>
                  <span className="tabular-nums font-semibold">{formatAmount(quoteBalance?.balance)}</span>
                </div>
              </div>
              <Button
                size="sm"
                variant="outline"
                className="w-full mt-3"
                onClick={() => setWithdrawOpen(true)}
              >
                提现转账
              </Button>
            </div>
          </div>
        </div>

        {/* 右栏：矿池 */}
        <div className="w-full lg:w-[300px] shrink-0 flex flex-col">
          <div className="p-4 pb-0 shrink-0">
            <div className="text-[10px] tracking-wider uppercase text-muted font-semibold">MINING</div>
          </div>

          <div className="p-4 pb-0 shrink-0">
            <div className="flex justify-between items-center">
              <div>
                <div className="text-[10px] text-muted">在线矿机</div>
                <div className="text-lg font-bold tabular-nums">{conn ? `${conn.summary.session_count} / ${conn.summary.worker_count}` : "—"}</div>
              </div>
              <div className="text-right">
                <div className="text-[10px] text-muted">总算力</div>
                <div className="text-lg font-bold text-primary tabular-nums">{conn ? formatHashrate(conn.summary.reported_hashrate) : "—"}</div>
              </div>
            </div>
          </div>

          <div className="p-4 pb-0 shrink-0">
            <div className="flex gap-2 text-[11px]">
              <div className="flex-1 border border-border p-2 text-center">
                <div className="text-[10px] text-muted">余额</div>
                <div className="font-semibold text-success tabular-nums">
                  {overview ? (overview.balance.balance_atomic / 1e8).toFixed(4) + " PRL" : "—"}
                </div>
                <div className="mt-1 pt-1 border-t border-border font-semibold text-success tabular-nums">
                  {mdlOverview ? (mdlOverview.balance.balance_atomic / 1e8).toFixed(4) + " MDL" : "—"}
                </div>
              </div>
              <div className="flex-1 border border-border p-2 text-center">
                <div className="text-[10px] text-muted">待入账</div>
                <div className="font-semibold text-warning tabular-nums">
                  {overview ? (overview.pending_shares.pending_estimate_amount_atomic / 1e8).toFixed(2) + " PRL" : "—"}
                </div>
                <div className="mt-1 pt-1 border-t border-border font-semibold text-warning tabular-nums">
                  {mdlOverview ? (mdlOverview.pending_shares.pending_estimate_amount_atomic / 1e8).toFixed(2) + " MDL" : "—"}
                </div>
              </div>
              <div className="flex-1 border border-border p-2 text-center">
                <div className="text-[10px] text-muted">已发放(24h)</div>
                <div className="font-semibold text-primary tabular-nums">
                  {overview ? (overview.hourly_shares.credited_amount_by_window_atomic.h24 / 1e8).toFixed(4) + " PRL" : "—"}
                </div>
                <div className="mt-1 pt-1 border-t border-border font-semibold text-primary tabular-nums">
                  {mdlOverview ? (mdlOverview.hourly_shares.credited_amount_by_window_atomic.h24 / 1e8).toFixed(4) + " MDL" : "—"}
                </div>
              </div>
            </div>
          </div>

          <div className="p-4 pb-0 shrink-0">
            <div className="border border-border p-2">
              <div className="text-[10px] text-muted mb-1">全网算力</div>
              <div className="text-sm font-semibold tabular-nums">
                {summary?.stats.network_hashrate || "—"}
              </div>
            </div>
          </div>

          {/* 每小时收益图 */}
          <div className="px-4 pb-0 shrink-0">
            <div className="border border-border p-2">
              <div className="text-[10px] text-muted mb-2">每小时收益 (24h)</div>
              <div className="h-[100px] overflow-hidden">
                {overview ? (
                  <EarningsChart
                    credited={overview.hourly_shares.credited_amount_hourly_atomic}
                    pending={overview.pending_shares.pending_estimate_hourly_atomic}
                    hashrate={overview.hourly_shares.series}
                  />
                ) : (
                  <div className="flex h-full items-center justify-center text-[10px] text-muted">加载中…</div>
                )}
              </div>
            </div>
          </div>

          {/* 最近入账 */}
          <div className="p-4 flex-1 min-h-0 overflow-y-auto">
            <div className="border-t border-border pt-3">
              <div className="text-[10px] text-muted uppercase tracking-wider mb-2">Credited (24h)</div>
              {shares.length === 0 ? (
                <div className="text-[11px] text-muted">暂无入账记录</div>
              ) : (
                shares.map((s, i) => (
                  <div key={i} className="flex justify-between text-[11px] py-1.5 border-b border-border last:border-0">
                    <div className="flex items-center gap-2">
                      <span className="text-muted">#{s.block_height}</span>
                      <span className="text-[10px] text-muted">{formatTime(s.created_at)}</span>
                    </div>
                    <div className="flex items-center gap-3">
                      <span className="tabular-nums text-success font-semibold">
                        +{s.credit_amount != null ? (s.credit_amount / 1e8).toFixed(4) : "—"} PRL
                      </span>
                      <span className="text-[10px] text-muted">{s.shares} 份</span>
                    </div>
                  </div>
                ))
              )}
            </div>
          </div>
        </div>
      </div>

      {/* 提现 Sheet */}
      <Sheet open={withdrawOpen} onOpenChange={setWithdrawOpen}>
        <SheetContent
          side="bottom"
          className="max-h-[80vh] overflow-y-auto"
          onPointerDownOutside={(e: Event) => e.preventDefault()}
        >
          <SheetHeader className="px-4 pt-4 pb-2">
            <SheetTitle className="text-sm">提现转账</SheetTitle>
            <SheetDescription>
              从 SafeTrade 账户提币到白名单地址
            </SheetDescription>
          </SheetHeader>
          <div className="px-4 pb-4">
            <WithdrawTab />
          </div>
        </SheetContent>
      </Sheet>
    </div>
  );
}
