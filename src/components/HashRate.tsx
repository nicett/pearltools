interface HashRateProps {
  /** Hash rate in H/s (hashes per second). */
  hps: number | bigint | string;
  /** Number of decimals to display; defaults to 2. */
  decimals?: number;
  /** Optional trailing unit suffix override. Leave empty to auto-pick. */
  unit?: string;
  className?: string;
}

const UNITS = ["H/s", "KH/s", "MH/s", "GH/s", "TH/s", "PH/s"] as const;

function formatHashRate(
  hps: number | bigint | string,
  decimals: number,
): { value: string; unit: string } {
  const n = typeof hps === "bigint" ? Number(hps) : Number(hps);
  if (!Number.isFinite(n) || n < 0) return { value: "—", unit: "H/s" };

  let value = n;
  let idx = 0;
  while (value >= 1000 && idx < UNITS.length - 1) {
    value /= 1000;
    idx += 1;
  }
  return {
    value: value.toLocaleString("en-US", {
      minimumFractionDigits: decimals,
      maximumFractionDigits: decimals,
    }),
    unit: UNITS[idx],
  };
}

export function HashRate({
  hps,
  decimals = 2,
  unit,
  className,
}: HashRateProps) {
  const { value, unit: autoUnit } = formatHashRate(hps, decimals);
  const suffix = unit ?? autoUnit;
  return (
    <span className={className}>
      {value} {suffix}
    </span>
  );
}
