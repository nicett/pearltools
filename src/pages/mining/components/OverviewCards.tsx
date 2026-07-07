import { Amount } from "@/components/Amount";
import type { MinerOverview, MarketPrice } from "@/api/mining";

interface Props {
  overview: MinerOverview | null;
  mdlOverview: MinerOverview | null;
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

export function OverviewCards({ overview, mdlOverview, price }: Props) {
  const priceUsd = price?.price_usd ?? 0;

  const prlBalance = overview?.balance.balance_atomic ?? 0;
  const prlPending = overview?.pending_shares.pending_estimate_amount_atomic ?? 0;
  const prlCredited24h = overview?.hourly_shares.credited_amount_by_window_atomic?.h24 ?? 0;

  const mdlBalance = mdlOverview?.balance.balance_atomic ?? 0;
  const mdlPending = mdlOverview?.pending_shares.pending_estimate_amount_atomic ?? 0;
  const mdlCredited24h = mdlOverview?.hourly_shares.credited_amount_by_window_atomic?.h24 ?? 0;

  return (
    <div className="grid gap-0 md:grid-cols-3">
      {/* 账户余额 */}
      <div className="border border-border p-4">
        <div className="text-[10px] text-muted uppercase tracking-wider">账户余额</div>
        <p className="mt-1 text-xl font-bold font-mono tabular-nums">
          <Amount atoms={prlBalance} decimals={4} unit="PRL" />
        </p>
        <div className="mt-2 pt-2 border-t border-border">
          <p className="text-xl font-bold font-mono tabular-nums">
            <Amount atoms={mdlBalance} decimals={4} unit="MDL" />
          </p>
        </div>
      </div>

      {/* 待入账 */}
      <div className="border border-border border-l-0 p-4">
        <div className="text-[10px] text-muted uppercase tracking-wider">待入账</div>
        <p className="mt-1 text-xl font-bold font-mono tabular-nums text-warning">
          <Amount atoms={prlPending} decimals={4} unit="PRL" />
        </p>
        <div className="mt-2 pt-2 border-t border-border">
          <p className="text-xl font-bold font-mono tabular-nums text-warning">
            <Amount atoms={mdlPending} decimals={4} unit="MDL" />
          </p>
        </div>
      </div>

      {/* 已发放(24H) */}
      <div className="border border-border border-l-0 p-4">
        <div className="text-[10px] text-muted uppercase tracking-wider">已发放(24H)</div>
        <p className="mt-1 text-xl font-bold font-mono tabular-nums text-success">
          <Amount atoms={prlCredited24h} decimals={4} unit="PRL" />
        </p>
        <p className="mt-1 text-[10px] text-muted">
          ≈ ${atomicToUsd(prlCredited24h, priceUsd)} USD
        </p>
        <div className="mt-2 pt-2 border-t border-border">
          <p className="text-xl font-bold font-mono tabular-nums text-success">
            <Amount atoms={mdlCredited24h} decimals={4} unit="MDL" />
          </p>
        </div>
      </div>
    </div>
  );
}
