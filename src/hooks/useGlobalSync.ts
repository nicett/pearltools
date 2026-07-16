import { useEffect, useRef } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { balanceGet, addressList, walletList, transactionsGet } from "@/api/wallet";
import { exchangeTicker, exchangeBalancesSpot, exchangeTrades } from "@/api/exchange";
import { poolConnections, poolMinerOverview, poolSummary, poolMarketPrice, poolShares } from "@/api/mining";
import { configLoad } from "@/api/system";
import { log } from "@/api/log";
import { useCoinStore } from "@/store/coin";
import { coinToMarket } from "@/api/coin";
import { reconcilePendingTransactions } from "@/lib/pendingTransactions";

const SYNC_INTERVAL = 15_000;

/**
 * 全局数据同步器。
 *
 * 每 15 秒静默拉取所有模块数据写入 React Query 缓存，
 * 无论当前在哪个页面，切页时直接读缓存。
 *
 * 钱包模块始终拉取（后端按 active_coin 路由到对应币 Blockbook）；
 * exchange 始终拉取当前 activeCoin 对应交易对；
 * mining 始终拉取 PRL 链数据 + MDL 链 overview（双链同时显示）。
 */
export function useGlobalSync() {
  const qc = useQueryClient();
  const timerRef = useRef<ReturnType<typeof setInterval> | null>(null);
  const syncCountRef = useRef(0);
  const activeCoin = useCoinStore((s) => s.activeCoin);
  const isSwitching = useCoinStore((s) => s.isSwitching);

  useEffect(() => {
    if (isSwitching) return;
    const market = coinToMarket(activeCoin);
    let stopped = false;
    let syncInFlight = false;
    const sync = async () => {
      if (stopped || syncInFlight) return;
      syncInFlight = true;
      syncCountRef.current++;
      const syncId = syncCountRef.current;
      try {
        // 先确认交易，再刷新链上余额，最后才释放本地预扣。任一步失败都继续预扣。
        try {
          await reconcilePendingTransactions(async () => {
            if (stopped) throw new Error("global sync stopped");
            await qc.cancelQueries({
              queryKey: ["wallet", "balance"],
              exact: true,
            });
            await qc.fetchQuery({
              queryKey: ["wallet", "balance"],
              queryFn: balanceGet,
              staleTime: 0,
            });
          });
        } catch (error) {
          if (!stopped) {
            log.warn("pending 交易核对失败，继续保留余额预扣", {
              error: String(error),
            });
          }
        }
        if (stopped) return;

        // 钱包模块始终拉取（后端按 active_coin 路由到对应币 Blockbook）
        const walletTasks = [
          qc.fetchQuery({ queryKey: ["wallet", "balance"], queryFn: balanceGet }),
          qc.fetchQuery({ queryKey: ["wallet", "addresses"], queryFn: addressList }),
          qc.fetchQuery({ queryKey: ["wallet", "list"], queryFn: walletList }),
          qc.fetchQuery({ queryKey: ["wallet", "transactions", 1, 15], queryFn: () => transactionsGet({ count: 15, skip: 0 }) }),
        ];
        const configTask = qc.fetchQuery({ queryKey: ["system", "config"], queryFn: configLoad });

        // 交易所：始终拉取当前 activeCoin 对应交易对
        const exchangeTasks = [
          qc.fetchQuery({ queryKey: ["exchange", "ticker", market], queryFn: () => exchangeTicker(market) }),
          qc.fetchQuery({ queryKey: ["exchange", "balances"], queryFn: exchangeBalancesSpot }),
          qc.fetchQuery({ queryKey: ["exchange", "trades", market], queryFn: () => exchangeTrades({ market, limit: 100 }) }),
        ];

        const results = await Promise.allSettled([
          ...walletTasks,
          ...exchangeTasks,
          configTask,
        ]);
        const failures = results.filter((r) => r.status === "rejected");
        if (failures.length > 0) {
          log.warn(`同步 #${syncId}: ${failures.length} 个请求失败`);
        }
        if (stopped) return;

        // 矿池数据：PRL 链数据 + MDL 链 overview（复用 default_address，双链同时拉取）
        const config = qc.getQueryData<ReturnType<typeof configLoad> extends Promise<infer T> ? T : never>(["system", "config"]);
        const defaultAddr = (config as any)?.mining?.pools?.[0]?.default_address;
        if (defaultAddr) {
          await Promise.allSettled([
            qc.fetchQuery({ queryKey: ["mining", "connections", defaultAddr], queryFn: () => poolConnections(defaultAddr) }),
            qc.fetchQuery({ queryKey: ["mining", "overview", defaultAddr, "24h"], queryFn: () => poolMinerOverview({ address: defaultAddr, timeWindow: "24h" }) }),
            qc.fetchQuery({ queryKey: ["mining", "overview", defaultAddr, "24h", "mdl"], queryFn: () => poolMinerOverview({ address: defaultAddr, timeWindow: "24h", chain: "modelos" }) }),
            qc.fetchQuery({ queryKey: ["mining", "summary", "24h"], queryFn: () => poolSummary({ timeWindow: "24h" }) }),
            qc.fetchQuery({ queryKey: ["mining", "price"], queryFn: poolMarketPrice }),
            qc.fetchQuery({ queryKey: ["mining", "shares", defaultAddr, "credited", 1, 20], queryFn: () => poolShares({ address: defaultAddr, status: "credited", page: 1, pageSize: 20 }) }),
          ]);
        }
      } catch (e) {
        if (!stopped) {
          log.error(`同步 #${syncId} 异常`, { error: String(e) });
        }
      } finally {
        syncInFlight = false;
      }
    };

    // 立即执行一次（切币时 effect 重跑触发即时 sync）
    sync();

    // 每 15 秒执行一次
    timerRef.current = setInterval(sync, SYNC_INTERVAL);

    return () => {
      stopped = true;
      if (timerRef.current) {
        clearInterval(timerRef.current);
      }
    };
  }, [qc, activeCoin, isSwitching]);
}
