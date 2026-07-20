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
import {
  exchangeBalancesSpot,
  exchangeMarket,
  exchangePlaceOrder,
  type Market,
} from "@/api/exchange";
import { splitMarket } from "@/api/coin";
import { useOrderFormStore } from "@/store/orderForm";
import { useListen } from "@/hooks/useListen";
import { cn, errMsg } from "@/lib/utils";
import {
  compareDecimals,
  decimalStep,
  percentOfDecimal,
  productExceeds,
  quoteToBaseAmount,
  truncateDecimal,
} from "@/lib/marketPrecision";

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

interface SideFormProps {
  side: Side;
  market: string;
  baseAvail: string;
  quoteAvail: string;
  base: string;
  quote: string;
  rules?: Market;
}

function SideForm({
  side,
  market,
  baseAvail,
  quoteAvail,
  base,
  quote,
  rules,
}: SideFormProps) {
  const qc = useQueryClient();
  const selectedPrice = useOrderFormStore((s) => s.selectedPrice);
  const [orderType, setOrderType] = useState<OrderType>("limit");
  const [form, setForm] = useState<FormState>(emptyForm);
  const [percent, setPercent] = useState<string>("");

  const isBuy = side === "buy";
  const amountPrecision = rules?.amount_precision ?? 4;
  const pricePrecision = rules?.price_precision ?? 2;
  const totalPrecision = rules?.total_precision ?? pricePrecision;
  const valuePrecision =
    orderType === "market" && isBuy ? totalPrecision : amountPrecision;

  useEffect(() => {
    if (orderType === "limit" && selectedPrice) {
      setForm((f) => ({
        ...f,
        price: truncateDecimal(selectedPrice, pricePrecision) ?? selectedPrice,
      }));
    }
  }, [selectedPrice, orderType, pricePrecision]);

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
    if (!rules) {
      toast.error("交易规则尚未加载，请稍后再试");
      setPercent("");
      return;
    }
    const pct = parseInt(v, 10);
    if (!Number.isFinite(pct) || pct <= 0) return;

    if (isBuy) {
      if (orderType === "limit") {
        const price = truncateDecimal(form.price, pricePrecision);
        if (!price || compareDecimals(price, "0") !== 1) {
          toast.error("请先输入价格");
          setPercent("");
          return;
        }
        const amount = quoteToBaseAmount(
          quoteAvail,
          pct,
          price,
          amountPrecision,
        );
        if (amount) {
          setForm((f) => ({ ...f, price, amount }));
        }
      } else {
        const total = percentOfDecimal(quoteAvail, pct, totalPrecision);
        if (total) {
          setForm((f) => ({ ...f, amount: total }));
        }
      }
    } else {
      const amount = percentOfDecimal(baseAvail, pct, amountPrecision);
      if (amount) {
        setForm((f) => ({ ...f, amount }));
      }
    }
  };

  const handleSubmit = () => {
    if (!rules) {
      toast.error("交易规则尚未加载，请稍后再试");
      return;
    }
    const params: Parameters<typeof exchangePlaceOrder>[0] = { market, side };

    const price = truncateDecimal(form.price, pricePrecision);
    const amount = truncateDecimal(form.amount, valuePrecision);

    if (orderType === "limit") {
      if (!price || compareDecimals(price, "0") !== 1) {
        toast.error("请输入有效的价格");
        return;
      }
      if (!amount || compareDecimals(amount, "0") !== 1) {
        toast.error("请输入有效的数量");
        return;
      }
      if (
        compareDecimals(rules.min_price, "0") === 1 &&
        compareDecimals(price, rules.min_price) === -1
      ) {
        toast.error(`价格不能低于 ${rules.min_price}`);
        return;
      }
      if (
        compareDecimals(rules.max_price, "0") === 1 &&
        compareDecimals(price, rules.max_price) === 1
      ) {
        toast.error(`价格不能高于 ${rules.max_price}`);
        return;
      }
      if (
        compareDecimals(rules.min_amount, "0") === 1 &&
        compareDecimals(amount, rules.min_amount) === -1
      ) {
        toast.error(`数量不能低于 ${rules.min_amount}`);
        return;
      }
      if (isBuy) {
        if (productExceeds(price, amount, quoteAvail)) {
          toast.error(`余额不足：可用 ${formatBalance(quoteAvail)} ${quote.toUpperCase()}`);
          return;
        }
      } else {
        if (compareDecimals(amount, baseAvail) === 1) {
          toast.error(`余额不足：可用 ${formatBalance(baseAvail)} ${base.toUpperCase()}`);
          return;
        }
      }
      params.price = price;
      params.amount = amount;
    } else {
      if (!amount || compareDecimals(amount, "0") !== 1) {
        toast.error("请输入有效的数量");
        return;
      }
      if (
        !isBuy &&
        compareDecimals(rules.min_amount, "0") === 1 &&
        compareDecimals(amount, rules.min_amount) === -1
      ) {
        toast.error(`数量不能低于 ${rules.min_amount}`);
        return;
      }
      if (isBuy) {
        if (compareDecimals(amount, quoteAvail) === 1) {
          toast.error(`余额不足：可用 ${formatBalance(quoteAvail)} ${quote.toUpperCase()}`);
          return;
        }
      } else {
        if (compareDecimals(amount, baseAvail) === 1) {
          toast.error(`余额不足：可用 ${formatBalance(baseAvail)} ${base.toUpperCase()}`);
          return;
        }
      }
      if (isBuy) {
        params.total = amount;
      } else {
        params.amount = amount;
      }
    }
    setForm({ price: price ?? form.price, amount: amount ?? form.amount });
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
            step={decimalStep(pricePrecision)}
            min={rules?.min_price ?? "0"}
            value={form.price}
            onChange={(e) => setForm((f) => ({ ...f, price: e.target.value }))}
            onBlur={() => {
              const price = truncateDecimal(form.price, pricePrecision);
              if (price) setForm((f) => ({ ...f, price }));
            }}
            placeholder="价格"
            className="h-7 flex-1 font-mono text-xs tabular-nums"
          />
        )}
      </div>
      <Input
        type="number"
        step={decimalStep(valuePrecision)}
        min={orderType === "market" && isBuy ? "0" : (rules?.min_amount ?? "0")}
        value={form.amount}
        onChange={(e) => setForm((f) => ({ ...f, amount: e.target.value }))}
        onBlur={() => {
          const amount = truncateDecimal(form.amount, valuePrecision);
          if (amount) setForm((f) => ({ ...f, amount }));
        }}
        placeholder={orderType === "market" && isBuy ? `${quote.toUpperCase()} 总额` : "数量"}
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

  const marketQ = useQuery({
    queryKey: ["exchange", "market", market],
    queryFn: () => exchangeMarket(market),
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
          rules={marketQ.data}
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
          rules={marketQ.data}
        />
      </div>
    </div>
  );
}
