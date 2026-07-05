import { useQuery } from "@tanstack/react-query";
import { Badge } from "@/components/ui/badge";
import { DataTable, type Column } from "@/components/DataTable";
import { HashRate } from "@/components/HashRate";
import { poolConnections, type Worker } from "@/api/mining";
import { errMsg, formatTime, truncate } from "@/lib/utils";

interface Props {
  address: string;
}

function formatDuration(fromIso: string) {
  if (!fromIso) return "—";
  const start = new Date(fromIso).getTime();
  if (Number.isNaN(start)) return "—";
  const ms = Date.now() - start;
  if (ms < 0) return "—";
  const sec = Math.floor(ms / 1000);
  const days = Math.floor(sec / 86400);
  const hours = Math.floor((sec % 86400) / 3600);
  const mins = Math.floor((sec % 3600) / 60);
  if (days > 0) return `${days}d ${hours}h`;
  if (hours > 0) return `${hours}h ${mins}m`;
  return `${mins}m`;
}

const columns: Column<Worker>[] = [
  {
    key: "worker",
    header: "矿工",
    cell: (w) => <span className="font-medium">{w.worker || "—"}</span>,
  },
  {
    key: "hashrate",
    header: "算力",
    className: "text-right font-mono tabular-nums",
    cell: (w) => <HashRate hps={w.reported_hashrate} />,
  },
  {
    key: "gpus",
    header: "GPU",
    className: "text-right font-mono tabular-nums",
    cell: (w) => w.reported_gpus,
  },
  {
    key: "status",
    header: "状态",
    cell: (w) =>
      w.stale ? (
        <Badge variant="destructive">失效</Badge>
      ) : (
        <Badge variant="default">正常</Badge>
      ),
  },
  {
    key: "version",
    header: "版本",
    className: "font-mono text-[10px]",
    cell: (w) => (
      <>
        {w.client_info.version || "—"}
        {w.client_info.os ? ` · ${w.client_info.os}` : ""}
      </>
    ),
  },
  {
    key: "uptime",
    header: "在线时长",
    className: "whitespace-nowrap",
    cell: (w) => formatDuration(w.connected_at),
  },
  {
    key: "last_stats",
    header: "最近统计",
    className: "whitespace-nowrap text-muted",
    cell: (w) => formatTime(w.last_stats_at),
  },
  {
    key: "remote",
    header: "远端",
    className: "font-mono text-[10px]",
    cell: (w) => <span title={w.remote}>{truncate(w.remote, 8) || "—"}</span>,
  },
];

export function ConnectionsTab({ address }: Props) {
  const q = useQuery({
    queryKey: ["mining", "connections", address],
    queryFn: () => poolConnections(address),
    enabled: address.length > 0,
  });

  const data = q.data ?? null;
  const error = address ? (q.error ? errMsg(q.error) : null) : null;

  if (!address) {
    return (
      <div className="py-8 text-center text-xs text-muted">
        请选择或输入矿工地址
      </div>
    );
  }

  if (error) {
    return <p className="text-xs text-destructive">{error}</p>;
  }

  if (data && !data.configured) {
    return (
      <div className="py-8 text-center text-xs text-muted">
        矿池未配置。请前往设置页面添加矿池 API。
      </div>
    );
  }

  if (data && data.configured && !data.online) {
    return (
      <div className="py-8 text-center text-xs text-muted">
        当前无在线矿机。
      </div>
    );
  }

  if (!data || data.workers.length === 0) {
    return (
      <div className="py-8 text-center text-xs text-muted">
        {q.isFetching ? "加载中…" : "暂无矿机"}
      </div>
    );
  }

  return (
    <div>
      <div className="mb-2 text-[10px] text-muted">
        矿机列表（{data.workers.length}）· 更新时间 {formatTime(data.summary.generated_at)} · 失效阈值 {data.summary.stale_after_s}s
      </div>
      <DataTable
        columns={columns}
        rows={data.workers}
        totalCount={data.workers.length}
        page={1}
        pageSize={Math.max(data.workers.length, 1)}
        onPageChange={() => {}}
        getRowKey={(w) => w.session_id}
        emptyMessage="暂无矿机"
      />
    </div>
  );
}
