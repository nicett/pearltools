import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Badge } from "@/components/ui/badge";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { DataTable, type Column } from "@/components/DataTable";
import { useUrlPage } from "@/hooks/useUrlPage";
import { poolLedger, type LedgerEntry } from "@/api/mining";
import { errMsg, formatTime, truncate } from "@/lib/utils";

type EntryFilter = "all" | "credit" | "payout" | "manual_migration";

interface Props {
  address: string;
}

function formatCoin(s: string): string {
  const n = parseFloat(s);
  if (!Number.isFinite(n)) return s;
  return n.toLocaleString("en-US", {
    minimumFractionDigits: 8,
    maximumFractionDigits: 8,
  });
}

function entryTypeLabel(t: string): string {
  switch (t.toLowerCase()) {
    case "credit":
      return "入账";
    case "payout":
      return "转账";
    case "manual_migration":
      return "迁移";
    default:
      return t;
  }
}

function entryTypeVariant(t: string): "default" | "secondary" | "outline" {
  switch (t.toLowerCase()) {
    case "credit":
      return "default";
    case "payout":
      return "secondary";
    default:
      return "outline";
  }
}

export function LedgerTab({ address }: Props) {
  const [filter, setFilter] = useState<EntryFilter>("all");
  const { page, size, setPage } = useUrlPage({ size: 50 });

  const ledgerQ = useQuery({
    queryKey: ["mining", "ledger", address, page, size],
    queryFn: () => poolLedger({ address, page, pageSize: size }),
    enabled: address.length > 0,
  });

  const rows = ledgerQ.data ?? [];
  const loading = ledgerQ.isFetching;
  const error = ledgerQ.error ? errMsg(ledgerQ.error) : null;

  const filtered = useMemo(() => {
    if (filter === "all") return rows;
    return rows.filter((r) => r.entry_type.toLowerCase() === filter);
  }, [rows, filter]);

  const totalCount =
    filtered.length < size ? (page - 1) * size + filtered.length : page * size + 1;

  const columns: Column<LedgerEntry>[] = [
    {
      key: "event_time",
      header: "时间",
      cell: (r) => <span className="whitespace-nowrap">{formatTime(r.event_time)}</span>,
    },
    {
      key: "entry_type",
      header: "类型",
      cell: (r) => (
        <Badge variant={entryTypeVariant(r.entry_type)}>{entryTypeLabel(r.entry_type)}</Badge>
      ),
    },
    {
      key: "direction",
      header: "方向",
      cell: (r) => {
        const isOut = r.direction.toLowerCase() === "out";
        return (
          <span className={isOut ? "text-destructive" : "text-success"}>
            {isOut ? "转出" : "转入"}
          </span>
        );
      },
    },
    {
      key: "amount_coin",
      header: "金额 (PRL)",
      className: "tabular-num text-right",
      cell: (r) => formatCoin(r.amount_coin),
    },
    {
      key: "tx_hash",
      header: "TxHash",
      className: "font-mono text-xs",
      cell: (r) =>
        r.entry_type.toLowerCase() === "payout" ? (
          <span title={r.tx_hash ?? ""}>{truncate(r.tx_hash, 10) || "—"}</span>
        ) : (
          "—"
        ),
    },
    {
      key: "source_id",
      header: "Source ID",
      className: "tabular-num text-right text-muted",
      cell: (r) => r.source_id,
    },
  ];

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
        <Tabs value={filter} onValueChange={(v) => setFilter(v as EntryFilter)}>
          <TabsList className="h-7">
            <TabsTrigger value="all" className="text-[10px]">全部</TabsTrigger>
            <TabsTrigger value="credit" className="text-[10px]">入账</TabsTrigger>
            <TabsTrigger value="payout" className="text-[10px]">转账</TabsTrigger>
            <TabsTrigger value="manual_migration" className="text-[10px]">迁移</TabsTrigger>
          </TabsList>
        </Tabs>
        <span className="text-[10px] text-muted">第 {page} 页</span>
      </div>

      {error && <p className="text-xs text-destructive">{error}</p>}

      <DataTable
        columns={columns}
        rows={filtered}
        totalCount={totalCount}
        page={page}
        pageSize={size}
        onPageChange={setPage}
        getRowKey={(r) => r.entry_id}
        emptyMessage={loading ? "加载中…" : "暂无数据"}
      />
    </div>
  );
}
