import { useNavigate } from "react-router-dom";
import { useQuery } from "@tanstack/react-query";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import { DataTable, type Column } from "@/components/DataTable";
import { useUrlPage } from "@/hooks/useUrlPage";
import { useCoinStore } from "@/store/coin";
import { transactionsGet, type TransactionResponse } from "@/api/wallet";
import { Amount } from "@/components/Amount";
import { truncate, formatTime } from "@/lib/utils";

export function HistoryPage() {
  const navigate = useNavigate();
  const isSwitching = useCoinStore((s) => s.isSwitching);
  const { page, size, setPage } = useUrlPage({ size: 20 });

  const txQ = useQuery({
    queryKey: ["wallet", "transactions", page, size],
    queryFn: () => transactionsGet({ count: size, skip: (page - 1) * size }),
  });

  const txs = txQ.data?.transactions ?? [];
  const isLastPage = txs.length < size;
  // 后端不返回总数：若当前页满，则给一个"至少还有一页"的估算让分页器能翻页；
  // 翻到非满页时 totalCount 收敛为真实已知行数。
  const totalCount = isLastPage
    ? (page - 1) * size + txs.length
    : page * size + 1;

  const columns: Column<TransactionResponse>[] = [
    {
      key: "time",
      header: "时间",
      cell: (tx) => <span className="whitespace-nowrap">{formatTime(tx.time)}</span>,
    },
    {
      key: "type",
      header: "类型",
      cell: (tx) => {
        const isReceive = tx.category === "receive" || tx.amount > 0;
        return (
          <Badge variant={isReceive ? "default" : "secondary"}>
            {isReceive ? "收入" : "支出"}
          </Badge>
        );
      },
    },
    {
      key: "amount",
      header: "金额",
      className: "tabular-num text-right",
      cell: (tx) => <Amount atoms={Math.round(tx.amount * 1e8)} />,
    },
    {
      key: "fee",
      header: "手续费",
      className: "tabular-num text-right text-muted",
      cell: (tx) => (tx.fee ? <Amount atoms={Math.round(tx.fee * 1e8)} /> : "—"),
    },
    {
      key: "txid",
      header: "TXID",
      className: "font-mono text-xs",
      cell: (tx) => <span title={tx.txid}>{truncate(tx.txid, 10)}</span>,
    },
    {
      key: "confirmations",
      header: "确认数",
      className: "text-right",
      cell: (tx) =>
        tx.confirmations > 0 ? (
          <span className="tabular-num">{tx.confirmations}</span>
        ) : (
          <Badge variant="secondary">待确认</Badge>
        ),
    },
  ];

  const errorMsg = txQ.error
    ? txQ.error instanceof Error
      ? txQ.error.message
      : String(txQ.error)
    : null;

  return (
    <div className="relative flex h-full flex-col overflow-hidden p-4">
      <div className="flex items-center justify-between shrink-0 pb-3">
        <h1 className="text-lg font-bold tracking-wider uppercase text-muted">交易记录</h1>
        <Button variant="outline" size="sm" onClick={() => navigate("/wallet")}>
          返回钱包
        </Button>
      </div>

      <Card className="flex-1 min-h-0 flex flex-col">
        <CardHeader>
          <CardTitle>历史交易</CardTitle>
        </CardHeader>
        <CardContent className="flex-1 min-h-0 overflow-y-auto space-y-4">
          {errorMsg && <p className="text-sm text-destructive">{errorMsg}</p>}
          <DataTable
            columns={columns}
            rows={txs}
            totalCount={totalCount}
            page={page}
            pageSize={size}
            onPageChange={setPage}
            getRowKey={(tx, i) => `${tx.txid}-${i}`}
            emptyMessage={txQ.isLoading || txQ.isFetching ? "加载中…" : "暂无交易"}
          />
        </CardContent>
      </Card>
      {isSwitching && (
        <div className="absolute inset-0 z-50 flex items-center justify-center bg-background/80 backdrop-blur-sm">
          <p className="text-sm text-muted">切换币种中，请稍候…</p>
        </div>
      )}
    </div>
  );
}
