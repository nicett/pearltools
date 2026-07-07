import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useListen } from "@/hooks/useListen";
import { exchangeBalancesSpot } from "@/api/exchange";
import { splitMarket } from "@/api/coin";

interface Props {
  market: string;
}

function formatAmount(a: string): string {
  const n = parseFloat(a);
  if (!Number.isFinite(n)) return a;
  return n.toLocaleString(undefined, {
    minimumFractionDigits: 2,
    maximumFractionDigits: 6,
  });
}

export function AssetsPanel({ market }: Props) {
  const qc = useQueryClient();
  const { base, quote } = splitMarket(market);

  const balancesQ = useQuery({
    queryKey: ["exchange", "balances"],
    queryFn: exchangeBalancesSpot,
  });

  useListen<unknown>("exchange:balance", () => {
    qc.invalidateQueries({ queryKey: ["exchange", "balances"] });
  });

  const balances = balancesQ.data ?? [];

  // 仅显示当前交易对的 base/quote（即使余额为零），不显示其他币种。
  const baseBal = balances.find((b) => b.currency.toLowerCase() === base);
  const quoteBal = balances.find((b) => b.currency.toLowerCase() === quote);

  const renderRow = (currency: string, balance: string, locked: string) => (
    <div
      key={currency}
      className="grid h-5 grid-cols-[1fr_1fr_1fr] items-center gap-2 px-2 hover:bg-muted/30"
    >
      <span className="font-medium">{currency.toUpperCase()}</span>
      <span className="tabular-nums text-center">{formatAmount(balance)}</span>
      <span className="tabular-nums text-right text-muted">
        {parseFloat(locked) > 0 ? formatAmount(locked) : "—"}
      </span>
    </div>
  );

  return (
    <div className="flex flex-col h-full min-h-0 overflow-hidden bg-surface font-mono text-[11px]">
      <div className="flex items-center justify-between border-b border-border px-2 py-1.5 text-[11px] text-muted shrink-0">
        <span>资产</span>
        <span>2</span>
      </div>
      <div className="grid grid-cols-[1fr_1fr_1fr] gap-2 border-b border-border px-2 py-1 text-[10px] text-muted shrink-0">
        <span>币种</span>
        <span className="text-center">可用</span>
        <span className="text-right">冻结</span>
      </div>
      <div className="flex-1 overflow-y-auto">
        {balances.length === 0 && !balancesQ.isLoading ? (
          <p className="py-4 text-center text-muted">无余额</p>
        ) : (
          <>
            {renderRow(base, baseBal?.balance ?? "0", baseBal?.locked ?? "0")}
            {renderRow(quote, quoteBal?.balance ?? "0", quoteBal?.locked ?? "0")}
          </>
        )}
      </div>
    </div>
  );
}
