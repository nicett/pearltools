import { useEffect, useState } from "react";
import { toast } from "sonner";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { exchangeBalancesSpot, exchangePlaceOrder } from "@/api/exchange";
import { useOrderFormStore } from "@/store/orderForm";
import { useListen } from "@/hooks/useListen";
import { cn, errMsg } from "@/lib/utils";

interface Props {
  market: string;
}

type OrderType = "limit" | "market";
type Side = "buy" | "sell";

interface FormState {
  price: string;
  amount: string;
}

const emptyForm: FormState = { price: "", amount: "" };

function formatBalance(s: string | undefined): string {
  if (!s) return "0.00";
  const n = parseFloat(s);
  if (!Number.isFinite(n)) return s;
  return n.toLocaleString(undefined, {
    minimumFractionDigits: 2,
    maximumFractionDigits: 6,
  });
}

function splitMarket(market: string): { base: string; quote: string } {
  const m = market.toLowerCase();
  const quotes = ["usdt", "usdc", "btc", "eth", "bnb"];
  for (const q of quotes) {
    if (m.endsWith(q) && m.length > q.length) {
      return { base: m.slice(0, m.length - q.length), quote: q };
    }
  }
  return { base: m, quote: "" };
}

interface SideFormProps {
  side: Side;
  market: string;
  baseAvail: string;
  quoteAvail: string;
  base: string;
  quote: string;
}

function SideForm({
  side,
  market,
  baseAvail,
  quoteAvail,
  base,
  quote,
}: SideFormProps) {
  const qc = useQueryClient();
  const selectedPrice = useOrderFormStore((s) => s.selectedPrice);
  const [orderType, setOrderType] = useState<OrderType>("limit");
  const [form, setForm] = useState<FormState>(emptyForm);
  const [percent, setPercent] = useState<string>("");

  const isBuy = side === "buy";

  useEffect(() => {
    if (orderType === "limit" && selectedPrice) {
      setForm((f) => ({ ...f, price: selectedPrice }));
    }
  }, [selectedPrice, orderType]);

  useEffect(() => {
    setPercent("");
  }, [orderType]);

  const placeMut = useMutation({
    mutationFn: exchangePlaceOrder,
    onSuccess: (order) => {
      toast.success(`下单成功 #${order.id}`);
      setForm(emptyForm);
      setPercent("");
      qc.invalidateQueries({ queryKey: ["exchange", "orders"] });
      qc.invalidateQueries({ queryKey: ["exchange", "balances"] });
    },
    onError: (e) => toast.error(errMsg(e)),
  });

  const handlePercent = (v: string) => {
    setPercent(v);
    if (!v) return;
    const pct = parseInt(v, 10) / 100;
    if (!Number.isFinite(pct) || pct <= 0) return;

    if (isBuy) {
      const quoteAmt = parseFloat(quoteAvail) || 0;
      const usable = quoteAmt * pct;
      if (orderType === "limit") {
        const px = parseFloat(form.price);
        if (!Number.isFinite(px) || px <= 0) {
          toast.error("请先输入价格");
          setPercent("");
          return;
        }
        const amt = usable / px;
        setForm((f) => ({ ...f, amount: amt.toFixed(4) }));
      } else {
        toast.info("市价买单按数量提交，请直接填写数量");
      }
    } else {
      const baseAmt = parseFloat(baseAvail) || 0;
      const amt = baseAmt * pct;
      setForm((f) => ({ ...f, amount: amt.toFixed(4) }));
    }
  };

  const handleSubmit = () => {
    const params: Parameters<typeof exchangePlaceOrder>[0] = { market, side };

    const priceNum = parseFloat(form.price);
    const amountNum = parseFloat(form.amount);

    if (orderType === "limit") {
      if (!Number.isFinite(priceNum) || priceNum <= 0) {
        toast.error("请输入有效的价格");
        return;
      }
      if (!Number.isFinite(amountNum) || amountNum <= 0) {
        toast.error("请输入有效的数量");
        return;
      }
      const total = priceNum * amountNum;
      if (isBuy) {
        const quoteAmt = parseFloat(quoteAvail) || 0;
        if (total > quoteAmt) {
          toast.error(`余额不足：需要 ${total.toFixed(4)} ${quote.toUpperCase()}，可用 ${formatBalance(quoteAvail)}`);
          return;
        }
      } else {
        const baseAmt = parseFloat(baseAvail) || 0;
        if (amountNum > baseAmt) {
          toast.error(`余额不足：需要 ${amountNum.toFixed(4)} ${base.toUpperCase()}，可用 ${formatBalance(baseAvail)}`);
          return;
        }
      }
      params.price = form.price;
      params.amount = form.amount;
    } else {
      if (!Number.isFinite(amountNum) || amountNum <= 0) {
        toast.error("请输入有效的数量");
        return;
      }
      if (isBuy) {
        const quoteAmt = parseFloat(quoteAvail) || 0;
        if (amountNum > quoteAmt) {
          toast.error(`余额不足：需要 ${amountNum.toFixed(4)} ${quote.toUpperCase()}，可用 ${formatBalance(quoteAvail)}`);
          return;
        }
      } else {
        const baseAmt = parseFloat(baseAvail) || 0;
        if (amountNum > baseAmt) {
          toast.error(`余额不足：需要 ${amountNum.toFixed(4)} ${base.toUpperCase()}，可用 ${formatBalance(baseAvail)}`);
          return;
        }
      }
      params.amount = form.amount;
    }
    placeMut.mutate(params);
  };

  const submitting = placeMut.isPending;
  const submitClass = isBuy
    ? "bg-success text-success-foreground hover:bg-success/90"
    : "bg-destructive text-destructive-foreground hover:bg-destructive/90";

  const totalNum =
    orderType === "limit" && form.price && form.amount
      ? parseFloat(form.price) * parseFloat(form.amount)
      : NaN;
  const totalStr = Number.isFinite(totalNum) ? totalNum.toFixed(2) : "—";

  return (
    <div className="p-3 space-y-2">
      <div className="flex items-center justify-between text-xs">
        <span className="text-muted">可用</span>
        <span className="font-mono tabular-nums">
          {isBuy
            ? `${formatBalance(quoteAvail)} ${quote.toUpperCase()}`
            : `${formatBalance(baseAvail)} ${base.toUpperCase()}`}
        </span>
      </div>
      <div className="flex gap-2">
        <Select
          value={orderType}
          onValueChange={(v) => setOrderType(v as OrderType)}
        >
          <SelectTrigger className="h-8 w-[80px] text-xs">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="limit">限价</SelectItem>
            <SelectItem value="market">市价</SelectItem>
          </SelectContent>
        </Select>
        {orderType === "limit" && (
          <Input
            type="number"
            step="0.01"
            min="0"
            value={form.price}
            onChange={(e) => setForm((f) => ({ ...f, price: e.target.value }))}
            placeholder="价格"
            className="h-7 flex-1 font-mono text-xs tabular-nums"
          />
        )}
      </div>
      <Input
        type="number"
        step="0.0001"
        min="0"
        value={form.amount}
        onChange={(e) => setForm((f) => ({ ...f, amount: e.target.value }))}
        placeholder="数量"
        className="h-7 font-mono text-xs tabular-nums"
      />
      <div className="flex gap-1">
        {["25", "50", "75", "100"].map((p) => (
          <Button
            key={p}
            variant={percent === p ? "secondary" : "outline"}
            size="xs"
            className="flex-1"
            onClick={() => handlePercent(percent === p ? "" : p)}
          >
            {p}%
          </Button>
        ))}
      </div>
      <div className="text-xs text-muted flex justify-between">
        <span>总额</span>
        <span className="font-mono tabular-nums">
          {orderType === "limit" ? `${totalStr} ${quote.toUpperCase()}` : "—"}
        </span>
      </div>
      <Button
        className={cn("w-full h-9", submitClass)}
        disabled={submitting}
        onClick={handleSubmit}
      >
        {submitting ? "提交中…" : `${isBuy ? "买入" : "卖出"} ${base.toUpperCase()}`}
      </Button>
    </div>
  );
}

/**
 * Binance 风格双栏下单表单：左侧买入 + 右侧卖出，各自独立限价/市价切换。
 */
export function DualOrderForm({ market }: Props) {
  const qc = useQueryClient();
  const { base, quote } = splitMarket(market);

  // WS 实时更新余额
  useListen<unknown>("exchange:balance", () => {
    qc.invalidateQueries({ queryKey: ["exchange", "balances"] });
  });

  const balancesQ = useQuery({
    queryKey: ["exchange", "balances"],
    queryFn: exchangeBalancesSpot,
  });

  const balances = balancesQ.data ?? [];
  const baseBal = balances.find((b) => b.currency.toLowerCase() === base);
  const quoteBal = balances.find((b) => b.currency.toLowerCase() === quote);
  const baseAvail = baseBal?.balance ?? "0";
  const quoteAvail = quoteBal?.balance ?? "0";

  return (
    <div className="grid grid-cols-2 h-full bg-surface">
      <div className="border-r border-border">
        <SideForm
          side="buy"
          market={market}
          baseAvail={baseAvail}
          quoteAvail={quoteAvail}
          base={base}
          quote={quote}
        />
      </div>
      <div>
        <SideForm
          side="sell"
          market={market}
          baseAvail={baseAvail}
          quoteAvail={quoteAvail}
          base={base}
          quote={quote}
        />
      </div>
    </div>
  );
}
