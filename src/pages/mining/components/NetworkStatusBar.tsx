import type { PoolSummary, MarketPrice } from "@/api/mining";

interface Props {
  summary: PoolSummary | null;
  price: MarketPrice | null;
}

function formatInt(n: number): string {
  if (!Number.isFinite(n)) return "—";
  return n.toLocaleString("en-US");
}

export function NetworkStatusBar({ summary, price }: Props) {
  const netHashrate = summary?.stats.network_hashrate ?? "—";
  const netHeight = summary?.stats.latest_height ?? 0;
  const blockReward = summary?.stats.latest_block_reward ?? 0;
  const priceUsd = price?.price_usd ?? 0;

  return (
    <div className="space-y-2 text-xs">
      <div className="flex justify-between">
        <span className="text-muted">网络算力</span>
        <span className="font-mono font-medium">{netHashrate}</span>
      </div>
      <div className="flex justify-between">
        <span className="text-muted">高度</span>
        <span className="font-mono font-medium">{formatInt(netHeight)}</span>
      </div>
      <div className="flex justify-between">
        <span className="text-muted">出块奖励</span>
        <span className="font-mono font-medium">
          {blockReward ? blockReward.toFixed(2) : "—"} PRL
        </span>
      </div>
      <div className="flex justify-between">
        <span className="text-muted">PRL</span>
        <span className="font-mono font-medium">${priceUsd.toFixed(4)}</span>
      </div>
    </div>
  );
}
