import { useCoinStore } from "@/store/coin";
import { COIN_META } from "@/api/coin";

interface AmountProps {
  /** Value in atoms (1 PRL/MDL = 1e8 atoms). */
  atoms: number | bigint | string;
  decimals?: number;
  unit?: string;
  className?: string;
}

const ATOMS_PER_COIN = 100_000_000;

function formatCoin(atoms: number | bigint | string, decimals: number): string {
  const n = typeof atoms === "bigint" ? Number(atoms) : Number(atoms);
  const v = n / ATOMS_PER_COIN;
  if (!Number.isFinite(v)) return "—";
  return v.toLocaleString("en-US", {
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  });
}

export function Amount({ atoms, decimals, unit, className }: AmountProps) {
  const activeCoin = useCoinStore((s) => s.activeCoin);
  const d = decimals ?? COIN_META[activeCoin].decimals;
  const u = unit ?? COIN_META[activeCoin].symbol;
  const text = formatCoin(atoms, d);
  return (
    <span className={className}>
      {text}
      {u ? ` ${u}` : ""}
    </span>
  );
}