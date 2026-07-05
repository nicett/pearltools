import { useQuery, useQueryClient } from "@tanstack/react-query";
import { DataTable, type Column } from "@/components/DataTable";
import { useListen } from "@/hooks/useListen";
import { exchangeBalancesSpot, type Balance } from "@/api/exchange";

function formatAmount(a: string): string {
  const n = parseFloat(a);
  if (!Number.isFinite(n)) return a;
  return n.toLocaleString(undefined, {
    minimumFractionDigits: 2,
    maximumFractionDigits: 8,
  });
}

const columns: Column<Balance>[] = [
  {
    key: "currency",
    header: "币种",
    cell: (r) => <span className="font-medium">{r.currency.toUpperCase()}</span>,
  },
  {
    key: "balance",
    header: "可用",
    cell: (r) => <span className="font-mono">{formatAmount(r.balance)}</span>,
    className: "text-right",
  },
  {
    key: "locked",
    header: "冻结",
    cell: (r) => (
      <span className="font-mono text-muted">{formatAmount(r.locked)}</span>
    ),
    className: "text-right",
  },
  {
    key: "total",
    header: "总额",
    cell: (r) => {
      const total = parseFloat(r.balance) + parseFloat(r.locked);
      return (
        <span className="font-mono">
          {Number.isFinite(total) ? formatAmount(String(total)) : "—"}
        </span>
      );
    },
    className: "text-right",
  },
];

/**
 * 现货余额 Tab：REST 拉取初始数据，监听 `exchange:balance` 推送实时更新缓存。
 *
 * SafeTrade 私有 WS 的 balance 流通常推送变更的单一币种 `{currency, balance, locked}`，
 * 这里采用「收到推送即 invalidate 触发重取」策略，保证一致性。
 */
export function BalancesTab() {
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
    <DataTable
      columns={columns}
      rows={nonZero}
      totalCount={nonZero.length}
      page={1}
      pageSize={Math.max(nonZero.length, 1)}
      onPageChange={() => {}}
      getRowKey={(r) => r.currency}
      emptyMessage="无余额"
    />
  );
}
