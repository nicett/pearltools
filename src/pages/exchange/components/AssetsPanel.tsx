import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useListen } from "@/hooks/useListen";
import { exchangeBalancesSpot } from "@/api/exchange";

function formatAmount(a: string): string {
  const n = parseFloat(a);
  if (!Number.isFinite(n)) return a;
  return n.toLocaleString(undefined, {
    minimumFractionDigits: 2,
    maximumFractionDigits: 6,
  });
}

export function AssetsPanel() {
  const qc = useQueryClient();

  const balancesQ = useQuery({
    queryKey: ["exchange", "balances"],
    queryFn: exchangeBalancesSpot,
  });

  useListen<unknown>("exchange:balance", () => {
    qc.invalidateQueries({ queryKey: ["exchange", "balances"] });
  });

  const balances = balancesQ.data ?? [];
  const nonZero = balances.filter(
    (b) => parseFloat(b.balance) > 0 || parseFloat(b.locked) > 0,
  );

  return (
    <div className="flex flex-col h-full min-h-0 overflow-hidden bg-surface font-mono text-[11px]">
      <div className="flex items-center justify-between border-b border-border px-2 py-1.5 text-[11px] text-muted shrink-0">
        <span>资产</span>
        <span>{nonZero.length}</span>
      </div>
      <div className="grid grid-cols-[1fr_1fr_1fr] gap-2 border-b border-border px-2 py-1 text-[10px] text-muted shrink-0">
        <span>币种</span>
        <span className="text-center">可用</span>
        <span className="text-right">冻结</span>
      </div>
      <div className="flex-1 overflow-y-auto">
        {nonZero.length === 0 ? (
          <p className="py-4 text-center text-muted">无余额</p>
        ) : (
          nonZero.map((b) => (
            <div
              key={b.currency}
              className="grid h-5 grid-cols-[1fr_1fr_1fr] items-center gap-2 px-2 hover:bg-muted/30"
            >
              <span className="font-medium">{b.currency.toUpperCase()}</span>
              <span className="tabular-nums text-center">{formatAmount(b.balance)}</span>
              <span className="tabular-nums text-right text-muted">
                {parseFloat(b.locked) > 0 ? formatAmount(b.locked) : "—"}
              </span>
            </div>
          ))
        )}
      </div>
    </div>
  );
}
