import type { RollingHashrate } from "@/api/mining";

interface Props {
  rolling: RollingHashrate[];
}

const TARGETS = [1, 8, 24] as const;

export function RollingHashrates({ rolling }: Props) {
  const byHours = new Map<number, RollingHashrate>();
  for (const r of rolling) byHours.set(r.hours, r);

  return (
    <div className="flex flex-wrap items-center gap-x-5 gap-y-1 text-xs">
      {TARGETS.map((h) => {
        const row = byHours.get(h);
        const label = `${h}h`;
        const value = row?.hashrate_str ?? "—";
        return (
          <div key={h} className="flex items-baseline gap-1.5">
            <span className="text-muted">{label}</span>
            <span className="font-mono font-medium">{value}</span>
          </div>
        );
      })}
    </div>
  );
}
