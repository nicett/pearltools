import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Badge } from "@/components/ui/badge";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Amount } from "@/components/Amount";
import { DataTable, type Column } from "@/components/DataTable";
import { useUrlPage } from "@/hooks/useUrlPage";
import { poolShares, type ShareRow } from "@/api/mining";
import { errMsg, formatTime } from "@/lib/utils";

type StatusFilter = "all" | "credited" | "pending" | "error";

interface Props {
  address: string;
}

function submitStatusVariant(s: string): "default" | "secondary" | "destructive" | "outline" {
  const v = s.toLowerCase();
  if (v === "ok" || v === "accepted" || v === "credited") return "default";
  if (v === "pending" || v === "wait") return "secondary";
  if (v === "rejected" || v === "error" || v === "failed") return "destructive";
  return "outline";
}

export function SharesTab({ address }: Props) {
  const [status, setStatus] = useState<StatusFilter>("all");
  const { page, size, setPage } = useUrlPage({ size: 50 });

  const sharesQ = useQuery({
    queryKey: ["mining", "shares", address, status, page, size],
    queryFn: () =>
      poolShares({
        address,
        status: status === "all" ? undefined : status,
        page,
        pageSize: size,
      }),
    enabled: address.length > 0,
  });

  const rows = sharesQ.data ?? [];
  const loading = sharesQ.isFetching;
  const error = sharesQ.error ? errMsg(sharesQ.error) : null;

  const totalCount =
    rows.length < size ? (page - 1) * size + rows.length : page * size + 1;

  const columns: Column<ShareRow>[] = [
    {
      key: "block_height",
      header: "区块高度",
      className: "tabular-num text-right",
      cell: (r) => r.block_height,
    },
    {
      key: "created_at",
      header: "时间",
      cell: (r) => <span className="whitespace-nowrap">{formatTime(r.created_at)}</span>,
    },
    {
      key: "shares",
      header: "份额",
      className: "tabular-num text-right",
      cell: (r) => r.shares,
    },
    {
      key: "total_shares",
      header: "总份额",
      className: "tabular-num text-right text-muted",
      cell: (r) => r.total_shares,
    },
    {
      key: "ratio",
      header: "占比",
      className: "tabular-num text-right",
      cell: (r) => `${(r.ratio * 100).toFixed(4)}%`,
    },
    {
      key: "submit_status",
      header: "提交状态",
      cell: (r) => (
        <Badge variant={submitStatusVariant(r.submit_status)}>{r.submit_status}</Badge>
      ),
    },
  ];

  if (status === "credited") {
    columns.push({
      key: "credit_amount",
      header: "入账金额",
      className: "tabular-num text-right",
      cell: (r) => (r.credit_amount != null ? <Amount atoms={r.credit_amount} /> : "—"),
    });
  } else if (status === "pending") {
    columns.push({
      key: "pending_estimate_atomic",
      header: "预估收益",
      className: "tabular-num text-right text-muted",
      cell: (r) =>
        r.pending_estimate_atomic != null ? <Amount atoms={r.pending_estimate_atomic} /> : "—",
    });
  }

  if (!address) {
    return (
      <div className="py-8 text-center text-xs text-muted">
        请选择或输入矿工地址
      </div>
    );
  }

  return (
    <div className="space-y-3">
      <div className="flex items-center justify-between">
        <Tabs
          value={status}
          onValueChange={(v) => {
            setPage(1);
            setStatus(v as StatusFilter);
          }}
        >
          <TabsList className="h-7">
            <TabsTrigger value="all" className="text-[10px]">全部</TabsTrigger>
            <TabsTrigger value="credited" className="text-[10px]">已入账</TabsTrigger>
            <TabsTrigger value="pending" className="text-[10px]">待入账</TabsTrigger>
            <TabsTrigger value="error" className="text-[10px]">异常</TabsTrigger>
          </TabsList>
        </Tabs>
        <span className="text-[10px] text-muted">第 {page} 页</span>
      </div>

      {error && <p className="text-xs text-destructive">{error}</p>}

      <DataTable
        columns={columns}
        rows={rows}
        totalCount={totalCount}
        page={page}
        pageSize={size}
        onPageChange={setPage}
        getRowKey={(r) => `${r.block_hash}-${r.created_at}`}
        emptyMessage={loading ? "加载中…" : "暂无数据"}
      />
    </div>
  );
}
