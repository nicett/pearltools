import { useMemo, useState } from "react";
import { toast } from "sonner";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Badge } from "@/components/ui/badge";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { DataTable, type Column } from "@/components/DataTable";
import {
  exchangeBalancesSpot,
  exchangeBeneficiaries,
  exchangeWithdrawCreate,
  exchangeWithdrawsList,
  type Beneficiary,
  type Withdraw,
} from "@/api/exchange";
import { errMsg } from "@/lib/utils";

type Currency = "prl" | "mdl" | "usdt";

const CURRENCY_OPTIONS: { value: Currency; label: string }[] = [
  { value: "prl", label: "PRL" },
  { value: "mdl", label: "MDL" },
  { value: "usdt", label: "USDT" },
];

/**
 * 币种 → 默认 blockchain_key 映射。
 * - PRL：原生链 `pearl`。
 * - MDL：原生链 `modelos`。
 * - USDT：本工具仅支持 Solana 上的 USDT（SPL），key 用 `spl-key`。
 */
const BLOCKCHAIN_KEY: Record<Currency, string> = {
  prl: "pearl",
  mdl: "modelos",
  usdt: "spl-key",
};

function formatAmount(s: string | undefined, digits = 4): string {
  if (!s) return "0.00";
  const n = parseFloat(s);
  if (!Number.isFinite(n)) return s;
  return n.toLocaleString(undefined, {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  });
}

/**
 * 提现 Tab：硬编码币种 PRL/USDT，加载活跃白名单地址，提交提现并展示历史。
 */
export function WithdrawTab() {
  const qc = useQueryClient();
  const [currency, setCurrency] = useState<Currency>("prl");
  const [beneficiaryId, setBeneficiaryId] = useState<string>("");
  const [amount, setAmount] = useState("");

  const balancesQ = useQuery({
    queryKey: ["exchange", "balances"],
    queryFn: exchangeBalancesSpot,
  });

  const beneficiariesQ = useQuery({
    queryKey: ["exchange", "beneficiaries", currency],
    queryFn: () =>
      exchangeBeneficiaries({ currencyId: currency, stateFilter: "active" }),
  });

  const withdrawsQ = useQuery({
    queryKey: ["exchange", "withdraws", currency],
    queryFn: () => exchangeWithdrawsList({ currency, limit: 20 }),
  });

  const balances = balancesQ.data ?? [];
  const beneficiaries = beneficiariesQ.data ?? [];
  const withdraws = withdrawsQ.data ?? [];

  const currentBalance = balances.find((b) => b.currency === currency);
  const availableBalance = currentBalance?.balance ?? "0";
  const lockedBalance = currentBalance?.locked ?? "0";

  const selected: Beneficiary | undefined = useMemo(
    () => beneficiaries.find((b) => String(b.id) === beneficiaryId),
    [beneficiaries, beneficiaryId],
  );

  const submitMut = useMutation({
    mutationFn: exchangeWithdrawCreate,
    onSuccess: (w) => {
      toast.success(`提现请求已提交 #${w.id}`);
      setAmount("");
      setBeneficiaryId("");
      qc.invalidateQueries({ queryKey: ["exchange", "withdraws", currency] });
      qc.invalidateQueries({ queryKey: ["exchange", "balances"] });
    },
    onError: (e) => toast.error(errMsg(e)),
  });

  const handleSubmit = () => {
    if (!selected) {
      toast.error("请选择白名单地址");
      return;
    }
    const amtNum = parseFloat(amount);
    if (!Number.isFinite(amtNum) || amtNum <= 0) {
      toast.error("请输入有效金额");
      return;
    }
    const availNum = parseFloat(availableBalance) || 0;
    if (amtNum > availNum) {
      toast.error(`余额不足：需要 ${amtNum} ${currency.toUpperCase()}，可用 ${formatAmount(availableBalance, 2)}`);
      return;
    }
    submitMut.mutate({
      currency,
      blockchainKey: selected.blockchain_key ?? BLOCKCHAIN_KEY[currency],
      amount,
      beneficiaryId: selected.id,
    });
  };

  const handleMax = () => {
    setAmount(availableBalance);
  };

  const submitting = submitMut.isPending;

  const historyColumns: Column<Withdraw>[] = [
    {
      key: "id",
      header: "#",
      cell: (w) => <span className="font-mono text-xs">{w.id}</span>,
    },
    {
      key: "amount",
      header: "金额",
      cell: (w) => <span className="font-mono">{w.amount}</span>,
    },
    {
      key: "fee",
      header: "手续费",
      cell: (w) => <span className="font-mono text-muted">{w.fee}</span>,
    },
    {
      key: "status",
      header: "状态",
      cell: (w) => <Badge variant="outline">{w.status}</Badge>,
    },
    {
      key: "txid",
      header: "TXID",
      cell: (w) => (
        <span className="font-mono text-xs max-w-[160px] truncate inline-block align-bottom">
          {w.txid ?? "—"}
        </span>
      ),
    },
    {
      key: "time",
      header: "时间",
      cell: (w) => (
        <span className="text-xs text-muted">{w.created_at ?? "—"}</span>
      ),
    },
  ];

  return (
    <div className="space-y-4">
      <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="text-sm">提现表单</CardTitle>
          </CardHeader>
          <CardContent className="space-y-3">
            {/* 余额显示 */}
            <div className="border border-border p-3">
              <div className="flex justify-between text-[10px] text-muted uppercase tracking-wider mb-1">
                <span>可用余额</span>
                <span>冻结</span>
              </div>
              <div className="flex justify-between">
                <span className="text-lg font-bold font-mono tabular-nums">
                  {formatAmount(availableBalance)} {currency.toUpperCase()}
                </span>
                <span className="text-sm font-mono tabular-nums text-muted">
                  {formatAmount(lockedBalance)}
                </span>
              </div>
            </div>

            <div className="space-y-1">
              <Label className="text-[10px] text-muted uppercase tracking-wider">币种</Label>
              <Select
                value={currency}
                onValueChange={(v) => {
                  setCurrency(v as Currency);
                  setBeneficiaryId("");
                  setAmount("");
                }}
              >
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {CURRENCY_OPTIONS.map((c) => (
                    <SelectItem key={c.value} value={c.value}>
                      {c.label}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>

            <div className="space-y-1">
              <Label className="text-[10px] text-muted uppercase tracking-wider">白名单地址</Label>
              <Select
                value={beneficiaryId}
                onValueChange={setBeneficiaryId}
                disabled={beneficiaries.length === 0}
              >
                <SelectTrigger>
                  <SelectValue
                    placeholder={
                      beneficiariesQ.isLoading
                        ? "加载中…"
                        : beneficiaries.length === 0
                        ? "暂无活跃白名单地址"
                        : "选择地址"
                    }
                  />
                </SelectTrigger>
                <SelectContent>
                  {beneficiaries.map((b) => (
                    <SelectItem key={b.id} value={String(b.id)}>
                      <span className="font-medium">{b.label ?? `#${b.id}`}</span>
                      <span className="ml-2 text-xs text-muted font-mono">
                        {b.address ? `${b.address.slice(0, 8)}…${b.address.slice(-6)}` : ""}
                      </span>
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>

            <div className="space-y-1">
              <Label className="text-[10px] text-muted uppercase tracking-wider">金额</Label>
              <div className="flex gap-2">
                <Input
                  type="number"
                  step="any"
                  min="0"
                  value={amount}
                  onChange={(e) => setAmount(e.target.value)}
                  placeholder="0.00"
                  className="flex-1 font-mono"
                />
                <Button
                  variant="outline"
                  size="sm"
                  onClick={handleMax}
                  disabled={parseFloat(availableBalance) <= 0}
                  className="shrink-0"
                >
                  MAX
                </Button>
              </div>
            </div>

            <Button
              className="w-full"
              disabled={submitting || !selected || !amount}
              onClick={handleSubmit}
            >
              {submitting ? "提交中…" : `提交提现 ${currency.toUpperCase()}`}
            </Button>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="text-sm">提现预览</CardTitle>
          </CardHeader>
          <CardContent className="space-y-2 text-xs">
            <div className="flex justify-between">
              <span className="text-muted">币种</span>
              <span className="font-medium">{currency.toUpperCase()}</span>
            </div>
            <div className="flex justify-between">
              <span className="text-muted">链</span>
              <span className="font-mono">{selected?.blockchain_key ?? BLOCKCHAIN_KEY[currency]}</span>
            </div>
            <div className="flex justify-between gap-3">
              <span className="text-muted shrink-0">地址</span>
              <span className="font-mono break-all text-right">
                {selected?.address ?? "—"}
              </span>
            </div>
            <div className="flex justify-between">
              <span className="text-muted">标签</span>
              <span>{selected?.label ?? "—"}</span>
            </div>
            <div className="flex justify-between">
              <span className="text-muted">金额</span>
              <span className="font-mono">
                {amount ? `${amount} ${currency.toUpperCase()}` : "—"}
              </span>
            </div>
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader>
          <CardTitle className="text-sm">提现记录</CardTitle>
        </CardHeader>
        <CardContent>
          <DataTable
            columns={historyColumns}
            rows={withdraws}
            totalCount={withdraws.length}
            page={1}
            pageSize={Math.max(withdraws.length, 1)}
            onPageChange={() => {}}
            getRowKey={(w) => w.id}
            emptyMessage="暂无提现记录"
          />
        </CardContent>
      </Card>
    </div>
  );
}
