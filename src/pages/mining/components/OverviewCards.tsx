import { Amount } from "@/components/Amount";
import type { MinerOverview, MarketPrice } from "@/api/mining";

interface Props {
  overview: MinerOverview | null;
  price: MarketPrice | null;
}

const SATS_PER_PRL = 100_000_000;

function atomicToUsd(atomic: number, priceUsd: number): string {
  const usd = (atomic / SATS_PER_PRL) * priceUsd;
  if (!Number.isFinite(usd)) return "—";
  return usd.toLocaleString("en-US", {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  });
}

export function OverviewCards({ overview, price }: Props) {
  const priceUsd = price?.price_usd ?? 0;

  const balanceAtomic = overview?.balance.balance_atomic ?? 0;
  const pendingAtomic = overview?.pending_shares.pending_estimate_amount_atomic ?? 0;
  const credited24h = overview?.hourly_shares.credited_amount_by_window_atomic?.h24 ?? 0;

  return (
    <div className="grid gap-0 md:grid-cols-3">
      <div className="border border-border p-4">
        <div className="text-[10px] text-muted uppercase tracking-wider">账户余额</div>
        <p className="mt-1 text-xl font-bold font-mono tabular-nums">
          <Amount atoms={balanceAtomic} decimals={4} />
        </p>
      </div>

      <div className="border border-border border-l-0 p-4">
        <div className="text-[10px] text-muted uppercase tracking-wider">待入账</div>
        <p className="mt-1 text-xl font-bold font-mono tabular-nums text-warning">
          <Amount atoms={pendingAtomic} decimals={4} />
        </p>
      </div>

      <div className="border border-border border-l-0 p-4">
        <div className="text-[10px] text-muted uppercase tracking-wider">已发放(24H)</div>
        <p className="mt-1 text-xl font-bold font-mono tabular-nums text-success">
          <Amount atoms={credited24h} decimals={4} />
        </p>
        <p className="mt-1 text-[10px] text-muted">
          ≈ ${atomicToUsd(credited24h, priceUsd)} USD
        </p>
      </div>
    </div>
  );
}
