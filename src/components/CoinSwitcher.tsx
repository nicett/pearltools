import { useRef } from "react";
import { useCoinStore } from "@/store/coin";
import { coinSwitch } from "@/api/wallet";
import { useQueryClient } from "@tanstack/react-query";
import { cn, errMsg } from "@/lib/utils";
import { LoaderCircle } from "lucide-react";
import { toast } from "sonner";

const COINS = ["prl", "mdl"] as const;

export function CoinSwitcher() {
  const activeCoin = useCoinStore((s) => s.activeCoin);
  const isSwitching = useCoinStore((s) => s.isSwitching);
  const setActiveCoin = useCoinStore((s) => s.setActiveCoin);
  const setSwitching = useCoinStore((s) => s.setSwitching);
  const qc = useQueryClient();
  const switchingRef = useRef(false);

  const switchTo = async (coin: "prl" | "mdl") => {
    if (coin === activeCoin || isSwitching || switchingRef.current) return;
    switchingRef.current = true;
    setSwitching(true);
    try {
      await qc.cancelQueries({ queryKey: ["wallet"] });
      await coinSwitch({ coin });
      qc.removeQueries({ queryKey: ["wallet"] });
      setActiveCoin(coin);
      void qc.invalidateQueries({ queryKey: ["wallet"] }).catch(() => {});
      toast.success(`已切换至 ${coin.toUpperCase()}`);
    } catch (error) {
      void qc.invalidateQueries({ queryKey: ["wallet"] }).catch(() => {});
      toast.error("币种切换失败", { description: errMsg(error) });
    } finally {
      switchingRef.current = false;
      setSwitching(false);
    }
  };

  return (
    <div className="flex items-center gap-0.5">
      {COINS.map((c) => (
        <button
          key={c}
          onClick={() => switchTo(c)}
          disabled={isSwitching}
          className={cn(
            "relative px-2 py-1 text-[10px] tracking-wider uppercase transition-colors disabled:cursor-not-allowed",
            c === activeCoin
              ? "bg-primary/10 text-primary font-semibold"
              : "text-muted hover:text-foreground"
          )}
        >
          <span className={cn(c === activeCoin && isSwitching && "invisible")}>{c}</span>
          {c === activeCoin && isSwitching && (
            <LoaderCircle className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 h-3 w-3 animate-spin" />
          )}
        </button>
      ))}
    </div>
  );
}
