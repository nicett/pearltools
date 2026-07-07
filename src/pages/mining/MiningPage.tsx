import { useEffect, useState } from "react";
import { useSearchParams } from "react-router-dom";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Button } from "@/components/ui/button";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";

import {
  poolMinerOverview,
  poolSummary,
  poolMarketPrice,
  poolStartPolling,
  type MinerConnections,
  type MinerOverview,
} from "@/api/mining";
import { configLoad } from "@/api/system";
import { useListen } from "@/hooks/useListen";
import { OverviewCards } from "./components/OverviewCards";
import { HashrateChart } from "./components/HashrateChart";
import { ConnectionsTab } from "./components/ConnectionsTab";
import { SharesTab } from "./components/SharesTab";
import { LedgerTab } from "./components/LedgerTab";
import { BlockHitRate } from "./components/BlockHitRate";
import { AddressLookup } from "./components/AddressLookup";
import { NetworkStatusBar } from "./components/NetworkStatusBar";
import { RollingHashrates } from "./components/RollingHashrates";
import { useCoinStore } from "@/store/coin";

type MiningTab = "connections" | "shares" | "ledger";

const TABS: { value: MiningTab; label: string }[] = [
  { value: "connections", label: "矿机连接" },
  { value: "shares", label: "份额分布" },
  { value: "ledger", label: "账户流水" },
];

export function MiningPage() {
  const isSwitching = useCoinStore((s) => s.isSwitching);
  return (
    <div className="relative h-full">
      {isSwitching && (
        <div className="absolute inset-0 z-50 flex items-center justify-center bg-background/80 backdrop-blur-sm">
          <p className="text-sm text-muted">切换币种中，请稍候…</p>
        </div>
      )}
      <MiningPageInner />
    </div>
  );
}

function MiningPageInner() {
  const [params, setParams] = useSearchParams();
  const tabParam = (params.get("tab") as MiningTab) ?? "connections";
  const tab = TABS.some((t) => t.value === tabParam) ? tabParam : "connections";

  const configQ = useQuery({ queryKey: ["system", "config"], queryFn: configLoad });
  const defaultAddress = configQ.data?.mining?.pools?.[0]?.default_address ?? "";

  const [address, setAddress] = useState(params.get("address") ?? "");

  useEffect(() => {
    if (!address && defaultAddress) {
      setAddress(defaultAddress);
    }
  }, [address, defaultAddress]);

  useEffect(() => {
    setParams((prev) => {
      const next = new URLSearchParams(prev);
      if (address) next.set("address", address);
      else next.delete("address");
      return next;
    }, { replace: true });
  }, [address, setParams]);

  const setTab = (v: MiningTab) => {
    setParams((prev) => {
      const next = new URLSearchParams(prev);
      if (v === "connections") next.delete("tab");
      else next.set("tab", v);
      return next;
    });
  };

  const overviewQ = useQuery({
    queryKey: ["mining", "overview", address, "24h"],
    queryFn: () => poolMinerOverview({ address, timeWindow: "24h" }),
    enabled: address.length > 0,
  });

  // MDL 链 overview（chain=modelos），与 PRL 独立缓存
  const mdlOverviewQ = useQuery({
    queryKey: ["mining", "overview", address, "24h", "mdl"],
    queryFn: () => poolMinerOverview({ address, timeWindow: "24h", chain: "modelos" }),
    enabled: address.length > 0,
  });

  const summaryQ = useQuery({
    queryKey: ["mining", "summary", "24h"],
    queryFn: () => poolSummary({ timeWindow: "24h" }),
    refetchInterval: 15_000,
  });

  const priceQ = useQuery({
    queryKey: ["mining", "price"],
    queryFn: poolMarketPrice,
    refetchInterval: 15_000,
  });

  const overview = overviewQ.data ?? null;
  const mdlOverview = mdlOverviewQ.data ?? null;
  const summary = summaryQ.data ?? null;
  const price = priceQ.data ?? null;

  const qc = useQueryClient();
  useEffect(() => {
    if (!address) return;
    poolStartPolling({ address }).catch(() => {});
    // 不在卸载时停止轮询，切页保持后台更新
  }, [address]);

  useListen<MinerConnections>("mining:connections", (payload) => {
    if (!address) return;
    qc.setQueryData(["mining", "connections", address], payload);
  });

  useListen<MinerOverview>("mining:overview", (payload) => {
    if (!address) return;
    qc.setQueryData(["mining", "overview", address, "24h"], payload);
  });

  useListen<MinerOverview>("mining:overview:mdl", (payload) => {
    if (!address) return;
    qc.setQueryData(["mining", "overview", address, "24h", "mdl"], payload);
  });

  const refreshAll = () => {
    if (address) {
      overviewQ.refetch();
      mdlOverviewQ.refetch();
    }
    summaryQ.refetch();
    priceQ.refetch();
  };

  return (
    <div className="flex h-full flex-col overflow-hidden bg-background">
      {/* 顶部操作栏 */}
      <div className="flex items-center justify-between shrink-0 border-b border-border bg-surface px-4 py-2">
        <div className="flex items-center gap-3">
          <span className="text-[10px] font-semibold tracking-wider uppercase text-muted">
            MINING
          </span>
          <span className="text-border">│</span>
          <span className="text-[10px] text-muted">矿池监控</span>
        </div>
        <div className="flex items-center gap-3">
          <Button size="sm" variant="outline" onClick={refreshAll}>
            {overviewQ.isFetching || summaryQ.isFetching ? "刷新中…" : "刷新"}
          </Button>
        </div>
      </div>

      {/* 地址输入 */}
      <div className="shrink-0 border-b border-border px-4 py-2">
        <AddressLookup
          value={address}
          onChange={setAddress}
          defaultAddress={defaultAddress}
        />
      </div>

      {/* 主内容区 */}
      <div className="flex-1 min-h-0 overflow-y-auto">
        <div className="p-4 space-y-4">
          {/* 概览卡片 */}
          <OverviewCards overview={overview} mdlOverview={mdlOverview} price={price} />

          {/* 算力趋势 + 网络状态 + 区块命中率 */}
          <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
            <div className="lg:col-span-2 border border-border">
              <div className="px-4 py-3 border-b border-border">
                <div className="flex items-center justify-between">
                  <span className="text-[10px] font-semibold tracking-wider uppercase text-muted">
                    HASHRATE TREND
                  </span>
                  <RollingHashrates
                    rolling={overview?.hourly_shares.rolling_hashrates ?? []}
                  />
                </div>
              </div>
              <div className="p-4">
                <HashrateChart
                  series={overview?.hourly_shares.series ?? []}
                  pendingHourly={
                    overview?.pending_shares.pending_estimate_hourly_atomic ?? []
                  }
                  creditedHourly={
                    overview?.hourly_shares.credited_amount_hourly_atomic ?? []
                  }
                />
              </div>
            </div>

            <div className="space-y-4">
              <div className="border border-border">
                <div className="px-4 py-3 border-b border-border">
                  <span className="text-[10px] font-semibold tracking-wider uppercase text-muted">
                    NETWORK STATUS
                  </span>
                </div>
                <div className="p-4">
                  <NetworkStatusBar summary={summary} price={price} />
                </div>
              </div>

              <div className="border border-border">
                <div className="px-4 py-3 border-b border-border">
                  <span className="text-[10px] font-semibold tracking-wider uppercase text-muted">
                    BLOCK HIT RATE
                  </span>
                </div>
                <div className="p-4">
                  <BlockHitRate address={address} />
                </div>
              </div>
            </div>
          </div>

        {/* 数据表格区 */}
          <div className="border border-border">
            <div className="border-b border-border">
              <Tabs value={tab} onValueChange={(v) => setTab(v as MiningTab)}>
                <TabsList className="h-8">
                  {TABS.map((t) => (
                    <TabsTrigger key={t.value} value={t.value} className="text-[10px]">
                      {t.label}
                    </TabsTrigger>
                  ))}
                </TabsList>
              </Tabs>
            </div>
            <div className="p-4">
              {tab === "connections" && <ConnectionsTab address={address} />}
              {tab === "shares" && <SharesTab address={address} />}
              {tab === "ledger" && <LedgerTab address={address} />}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
