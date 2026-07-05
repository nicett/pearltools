import { toast } from "sonner";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { DataTable, type Column } from "@/components/DataTable";
import { useListen } from "@/hooks/useListen";
import {
  exchangeCancelOrder,
  exchangeOrdersList,
  type Order,
} from "@/api/exchange";
import { errMsg } from "@/lib/utils";

interface Props {
  market: string;
}

function formatNum(s: string | undefined): string {
  if (!s) return "—";
  const n = parseFloat(s);
  if (!Number.isFinite(n)) return s;
  return n.toLocaleString(undefined, {
    minimumFractionDigits: 2,
    maximumFractionDigits: 8,
  });
}

/**
 * 活跃订单 Tab：REST 拉取，监听 `exchange:order` 实时更新（invalidate 触发重取）。
 */
export function OrdersTab({ market }: Props) {
  const qc = useQueryClient();

  const ordersQ = useQuery({
    queryKey: ["exchange", "orders", market],
    queryFn: () => exchangeOrdersList({ market, limit: 50 }),
  });

  useListen<unknown>("exchange:order", () => {
    qc.invalidateQueries({ queryKey: ["exchange", "orders"] });
    qc.invalidateQueries({ queryKey: ["exchange", "balances"] });
  });

  const cancelMut = useMutation({
    mutationFn: exchangeCancelOrder,
    onSuccess: (_data, orderId) => {
      toast.success(`订单 ${orderId} 已取消`);
      qc.invalidateQueries({ queryKey: ["exchange", "orders"] });
      qc.invalidateQueries({ queryKey: ["exchange", "balances"] });
    },
    onError: (e) => toast.error(errMsg(e)),
  });

  const orders = ordersQ.data ?? [];

  const columns: Column<Order>[] = [
    {
      key: "id",
      header: "#",
      cell: (r) => <span className="font-mono text-xs">{r.id}</span>,
    },
    {
      key: "side",
      header: "方向",
      cell: (r) => (
        <Badge
          variant={r.side === "buy" ? "default" : "secondary"}
          className={
            r.side === "buy"
              ? "bg-success text-success-foreground"
              : "bg-destructive text-destructive-foreground"
          }
        >
          {r.side === "buy" ? "买入" : "卖出"}
        </Badge>
      ),
    },
    {
      key: "type",
      header: "类型",
      cell: (r) => <span className="text-xs">{r.type ?? "—"}</span>,
    },
    {
      key: "price",
      header: "价格",
      cell: (r) => <span className="font-mono">{formatNum(r.price)}</span>,
      className: "text-right",
    },
    {
      key: "amount",
      header: "已成交 / 总量",
      cell: (r) => (
        <span className="font-mono text-xs">
          {formatNum(r.filled_amount)} / {formatNum(r.origin_amount)}
        </span>
      ),
      className: "text-right",
    },
    {
      key: "state",
      header: "状态",
      cell: (r) => {
        const isActive = r.state === "wait" || r.state === "pending";
        return (
          <div className="flex items-center gap-2">
            <Badge variant={isActive ? "secondary" : "outline"}>
              {r.state === "wait" ? "挂单中" : r.state === "pending" ? "处理中" : r.state === "done" ? "已完成" : r.state === "cancel" ? "已取消" : r.state}
            </Badge>
            {isActive && (
              <Button
                size="sm"
                variant="destructive"
                className="h-6 px-2 text-[10px]"
                disabled={cancelMut.isPending && cancelMut.variables === r.id}
                onClick={() => cancelMut.mutate(r.id)}
              >
                {cancelMut.isPending && cancelMut.variables === r.id ? "…" : "撤单"}
              </Button>
            )}
          </div>
        );
      },
    },
  ];

  return (
    <DataTable
      columns={columns}
      rows={orders}
      totalCount={orders.length}
      page={1}
      pageSize={Math.max(orders.length, 1)}
      onPageChange={() => {}}
      getRowKey={(r) => r.id}
      emptyMessage="无活跃订单"
    />
  );
}
