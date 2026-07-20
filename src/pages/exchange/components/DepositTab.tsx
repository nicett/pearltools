import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { DataTable, type Column } from "@/components/DataTable";
import { exchangeDepositsList, type Deposit } from "@/api/exchange";
import { useListen } from "@/hooks/useListen";
import { errMsg } from "@/lib/utils";

type CurrencyFilter = "all" | "prl" | "mdl" | "usdt";

const CURRENCY_OPTIONS: { value: CurrencyFilter; label: string }[] = [
  { value: "all", label: "全部币种" },
  { value: "prl", label: "PRL" },
  { value: "mdl", label: "MDL" },
  { value: "usdt", label: "USDT" },
];

function formatTime(value?: string): string {
  if (!value) return "—";
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? value : date.toLocaleString();
}

function shorten(value?: string, head = 10, tail = 8): string {
  if (!value) return "—";
  if (value.length <= head + tail + 1) return value;
  return `${value.slice(0, head)}…${value.slice(-tail)}`;
}

function statusView(deposit: Deposit): {
  label: string;
  variant: "default" | "secondary" | "destructive" | "outline";
} {
  const raw = deposit.status.trim();
  const status = raw.toLowerCase();
  if (
    deposit.completed_at ||
    ["completed", "complete", "accepted", "collected", "succeed", "succeeded"].includes(status)
  ) {
    return { label: raw ? `已入账 · ${raw}` : "已入账", variant: "default" };
  }
  if (["failed", "rejected", "canceled", "cancelled", "errored"].includes(status)) {
    return { label: raw ? `失败 · ${raw}` : "失败", variant: "destructive" };
  }
  return { label: raw ? `处理中 · ${raw}` : "处理中", variant: "secondary" };
}

/** SafeTrade 已检测到的链上充值记录；未被交易所扫描的交易不会出现在此列表。 */
export function DepositTab() {
  const qc = useQueryClient();
  const [currency, setCurrency] = useState<CurrencyFilter>("all");

  const depositsQ = useQuery({
    queryKey: ["exchange", "deposits", currency],
    queryFn: () =>
      exchangeDepositsList({
        currency: currency === "all" ? undefined : currency,
        limit: 50,
      }),
    refetchInterval: 30_000,
  });

  useListen<unknown>("exchange:balance", () => {
    qc.invalidateQueries({ queryKey: ["exchange", "deposits"] });
  });

  const deposits = depositsQ.data ?? [];

  const columns: Column<Deposit>[] = [
    {
      key: "currency",
      header: "币种",
      cell: (deposit) => (
        <span className="font-medium uppercase">{deposit.currency}</span>
      ),
    },
    {
      key: "amount",
      header: "金额",
      cell: (deposit) => (
        <span className="font-mono tabular-nums">{deposit.amount}</span>
      ),
      className: "text-right",
    },
    {
      key: "network",
      header: "网络",
      cell: (deposit) => (
        <span className="font-mono text-xs">
          {deposit.blockchain_key ?? "—"}
        </span>
      ),
    },
    {
      key: "status",
      header: "状态",
      cell: (deposit) => {
        const view = statusView(deposit);
        return (
          <Badge variant={view.variant} title={deposit.status || undefined}>
            {view.label}
          </Badge>
        );
      },
    },
    {
      key: "from",
      header: "来源地址",
      cell: (deposit) => (
        <span
          className="font-mono text-xs"
          title={deposit.from_address || undefined}
        >
          {shorten(deposit.from_address)}
        </span>
      ),
    },
    {
      key: "txid",
      header: "TXID",
      cell: (deposit) => (
        <span className="font-mono text-xs" title={deposit.txid || undefined}>
          {shorten(deposit.txid)}
        </span>
      ),
    },
    {
      key: "created",
      header: "检测时间",
      cell: (deposit) => (
        <span className="text-xs text-muted whitespace-nowrap">
          {formatTime(deposit.created_at)}
        </span>
      ),
    },
    {
      key: "completed",
      header: "入账时间",
      cell: (deposit) => (
        <span className="text-xs text-muted whitespace-nowrap">
          {formatTime(deposit.completed_at)}
        </span>
      ),
    },
  ];

  return (
    <div className="space-y-4">
      <div className="border border-border bg-muted/30 px-3 py-2 text-xs text-muted">
        这里显示 SafeTrade 已经扫描到的充值。刚广播但尚未被交易所检测到的交易，需要通过对应链的节点或区块浏览器查询。
      </div>

      <Card>
        <CardHeader className="flex-row items-center justify-between gap-3 space-y-0">
          <CardTitle className="text-sm">充值记录</CardTitle>
          <div className="flex items-center gap-2">
            <Select
              value={currency}
              onValueChange={(value) => setCurrency(value as CurrencyFilter)}
            >
              <SelectTrigger className="h-8 w-[120px] text-xs">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {CURRENCY_OPTIONS.map((option) => (
                  <SelectItem key={option.value} value={option.value}>
                    {option.label}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
            <Button
              size="sm"
              variant="outline"
              className="h-8 text-xs"
              disabled={depositsQ.isFetching}
              onClick={() => depositsQ.refetch()}
            >
              {depositsQ.isFetching ? "刷新中…" : "刷新"}
            </Button>
          </div>
        </CardHeader>
        <CardContent>
          {depositsQ.isError ? (
            <div className="border border-destructive/40 bg-destructive/10 px-3 py-4 text-sm text-destructive">
              充值记录加载失败：{errMsg(depositsQ.error)}
            </div>
          ) : (
            <DataTable
              columns={columns}
              rows={deposits}
              totalCount={deposits.length}
              page={1}
              pageSize={Math.max(deposits.length, 1)}
              onPageChange={() => {}}
              getRowKey={(deposit) => deposit.id || deposit.txid || 0}
              emptyMessage={depositsQ.isLoading ? "正在加载充值记录…" : "暂无充值记录"}
            />
          )}
        </CardContent>
      </Card>
    </div>
  );
}
