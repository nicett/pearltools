import { useMemo, useState, useEffect, useRef, memo } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { HoverCard, HoverCardTrigger, HoverCardContent } from "@/components/ui/hover-card";
import { Amount } from "@/components/Amount";
import { poolBlocks, poolShares, type PoolBlock, type PoolBlockPage, type ShareRow } from "@/api/mining";
import { cn, formatTime, truncate } from "@/lib/utils";
import { useListen } from "@/hooks/useListen";
import { X } from "lucide-react";

type BlockStatus = "credited" | "pending" | "miss";
type FilterMode = "all" | "hit" | "pending" | "miss";

interface BlockCell {
  block: PoolBlock;
  status: BlockStatus;
  share?: ShareRow;
  earningsLevel: number;
}

interface Props {
  address: string;
}

const CREDITED_COLORS: Record<number, string> = {
  1: "bg-[#9be9a8] dark:bg-[#0e4429]",
  2: "bg-[#40c463] dark:bg-[#006d32]",
  3: "bg-[#30a14e] dark:bg-[#26a641]",
  4: "bg-[#216e39] dark:bg-[#39d353]",
};

const PENDING_COLORS: Record<number, string> = {
  1: "bg-[#fcf0a5] dark:bg-[#5c4b1a]",
  2: "bg-[#f7d769] dark:bg-[#8b6914]",
  3: "bg-[#f0b429] dark:bg-[#b68b1e]",
  4: "bg-[#d4940a] dark:bg-[#e5a820]",
};

const MISS_COLOR = "bg-[#f0acac] dark:bg-[#5c2020]";

const STATUS_COLORS: Record<BlockStatus, string> = {
  credited: "text-green-500 dark:text-green-400",
  pending: "text-yellow-500 dark:text-yellow-400",
  miss: "text-red-400 dark:text-red-500",
};

const STATUS_LABELS: Record<BlockStatus, string> = {
  credited: "命中",
  pending: "待入账",
  miss: "未命中",
};

export function BlockHitRate({ address }: Props) {
  const qc = useQueryClient();
  const [filter, setFilter] = useState<FilterMode>("all");
  const [animPhase, setAnimPhase] = useState<"idle" | "stagger" | "color" | "count" | "done">("idle");
  const [locked, setLocked] = useState<BlockCell | null>(null);

  const blocksQ = useQuery({
    queryKey: ["mining", "blocks", 1, 100],
    queryFn: () => poolBlocks({ page: 1, pageSize: 100 }),
    enabled: address.length > 0,
  });

  const pendingQ = useQuery({
    queryKey: ["mining", "shares", address, "pending"],
    queryFn: () => poolShares({ address, status: "pending", pageSize: 100 }),
    enabled: address.length > 0,
    refetchInterval: 15_000,
  });

  const creditedQ = useQuery({
    queryKey: ["mining", "shares", address, "credited"],
    queryFn: () => poolShares({ address, status: "credited", pageSize: 100 }),
    enabled: address.length > 0,
    refetchInterval: 15_000,
  });

  useListen<PoolBlockPage>("mining:blocks", (payload) => {
    qc.setQueryData(["mining", "blocks", 1, 100], payload);
  });

  const cells: BlockCell[] = useMemo(() => {
    const blocks = blocksQ.data?.blocks ?? [];
    const pending = pendingQ.data ?? [];
    const credited = creditedQ.data ?? [];
    const pendingSet = new Set(pending.map((s) => s.block_hash));
    const creditedSet = new Set(credited.map((s) => s.block_hash));
    const shareByHash = new Map<string, ShareRow>();
    for (const s of [...pending, ...credited]) {
      shareByHash.set(s.block_hash, s);
    }
    return blocks.map((b) => {
      let status: BlockStatus = "miss";
      if (creditedSet.has(b.block_hash)) status = "credited";
      else if (pendingSet.has(b.block_hash)) status = "pending";
      return { block: b, status, share: shareByHash.get(b.block_hash), earningsLevel: 0 };
    });
  }, [blocksQ.data, pendingQ.data, creditedQ.data]);

  const leveledCells: BlockCell[] = useMemo(() => {
    const creditAmounts = cells
      .filter((c) => c.status === "credited")
      .map((c) => c.share?.credit_amount ?? 0)
      .sort((a, b) => a - b);
    const pendingAmounts = cells
      .filter((c) => c.status === "pending")
      .map((c) => c.share?.pending_estimate_atomic ?? 0)
      .sort((a, b) => a - b);

    const getLevel = (value: number, sorted: number[]): number => {
      if (sorted.length === 0 || value <= 0) return 0;
      const len = sorted.length;
      if (value >= (sorted[Math.floor(len * 0.75)] ?? 0)) return 4;
      if (value >= (sorted[Math.floor(len * 0.5)] ?? 0)) return 3;
      if (value >= (sorted[Math.floor(len * 0.25)] ?? 0)) return 2;
      return 1;
    };

    return cells.map((c) => {
      if (c.status === "credited") return { ...c, earningsLevel: getLevel(c.share?.credit_amount ?? 0, creditAmounts) };
      if (c.status === "pending") return { ...c, earningsLevel: getLevel(c.share?.pending_estimate_atomic ?? 0, pendingAmounts) };
      return { ...c, earningsLevel: 0 };
    });
  }, [cells]);

  const loaded = blocksQ.data && blocksQ.data.blocks.length > 0;

  const stats = useMemo(() => {
    let credited = 0, pending = 0;
    for (const c of leveledCells) {
      if (c.status === "credited") credited++;
      else if (c.status === "pending") pending++;
    }
    const total = leveledCells.length;
    const hit = credited + pending;
    return { total, hit, credited, pending, miss: total - hit, rate: total > 0 ? (hit / total * 100) : 0 };
  }, [leveledCells]);

  useEffect(() => {
    if (loaded) {
      setAnimPhase("stagger");
      const t2 = setTimeout(() => setAnimPhase("color"), 1100);
      const t3 = setTimeout(() => setAnimPhase("count"), 1900);
      const t4 = setTimeout(() => setAnimPhase("done"), 2700);
      return () => { clearTimeout(t2); clearTimeout(t3); clearTimeout(t4); };
    }
  }, [loaded]);

  const [animCount, setAnimCount] = useState({ rate: 0, hit: 0, pending: 0, miss: 0 });
  const statsRef = useRef(stats);
  statsRef.current = stats;
  useEffect(() => {
    if (animPhase === "count") {
      const snapshot = statsRef.current;
      const duration = 600;
      const start = performance.now();
      const from = { rate: 0, hit: 0, pending: 0, miss: 0 };
      const to = { rate: snapshot.rate, hit: snapshot.hit, pending: snapshot.pending, miss: snapshot.miss };
      let rafId: number;
      const raf = () => {
        const t = Math.min((performance.now() - start) / duration, 1);
        const ease = 1 - Math.pow(1 - t, 3);
        setAnimCount({
          rate: Math.round(from.rate + (to.rate - from.rate) * ease),
          hit: Math.round(from.hit + (to.hit - from.hit) * ease),
          pending: Math.round(from.pending + (to.pending - from.pending) * ease),
          miss: Math.round(from.miss + (to.miss - from.miss) * ease),
        });
        if (t < 1) rafId = requestAnimationFrame(raf);
      };
      rafId = requestAnimationFrame(raf);
      return () => cancelAnimationFrame(rafId);
    } else if (animPhase === "done") {
      setAnimCount({ rate: statsRef.current.rate, hit: statsRef.current.hit, pending: statsRef.current.pending, miss: statsRef.current.miss });
    }
  }, [animPhase]);

  const visibleSet: Set<string> | null = useMemo(() => {
    if (filter === "all") return null;
    const set = new Set<string>();
    for (const c of leveledCells) {
      if (filter === "hit" && c.status !== "miss") set.add(c.block.block_hash);
      else if (filter === "pending" && c.status === "pending") set.add(c.block.block_hash);
      else if (filter === "miss" && c.status === "miss") set.add(c.block.block_hash);
    }
    return set;
  }, [leveledCells, filter]);

  if (!address) {
    return (
      <div className="py-4 text-center text-xs text-muted">
        请选择或输入矿工地址
      </div>
    );
  }

  const filterOptions = [
    { key: "all" as const, label: "命中率", value: animCount.rate, cls: "text-primary", borderCls: "border-primary", large: true },
    { key: "hit" as const, label: "命中", value: animCount.hit, cls: "text-green-500 dark:text-green-400", borderCls: "border-green-500 dark:border-green-400" },
    { key: "pending" as const, label: "待入账", value: animCount.pending, cls: "text-yellow-500", borderCls: "border-yellow-500" },
    { key: "miss" as const, label: "未命中", value: animCount.miss, cls: "text-red-400", borderCls: "border-red-400 dark:border-red-500" },
  ];

  return (
    <div className="space-y-3">
      <div className="flex items-end justify-center gap-1">
        {filterOptions.map((opt) => (
          <button
            key={opt.key}
            onClick={() => setFilter(opt.key)}
            className={cn(
              "flex flex-col items-center px-2 py-1 rounded border-b-2 transition-colors cursor-pointer",
              filter === opt.key
                ? cn("bg-accent/40", opt.borderCls)
                : "border-transparent hover:bg-accent/20",
            )}
          >
            <span className="text-[9px] leading-none text-muted">{opt.label}</span>
            <span className={cn(
              "tabular-nums font-semibold",
              opt.large ? "text-lg font-bold" : "text-[13px]",
              opt.cls,
            )}>
              {opt.value}
              {opt.large && <span className="text-[14px] font-bold">%</span>}
            </span>
          </button>
        ))}
      </div>

      {loaded && (
        <div className="text-center text-[9px] text-muted">
          最近 100 个区块的命中情况
        </div>
      )}

      {!loaded && (
        <div className="py-4 text-center text-xs text-muted">
          {blocksQ.isFetching ? "加载中…" : "暂无数据"}
        </div>
      )}

      <Grid
        cells={leveledCells}
        animPhase={animPhase}
        visibleSet={visibleSet}
        locked={locked}
        onLock={setLocked}
      />
    </div>
  );
}

const CellTooltip = memo(function CellTooltip({ cell, locked, onClose }: {
  cell: BlockCell;
  locked: boolean;
  onClose: () => void;
}) {
  return (
    <div className="space-y-1.5">
      <div className="flex items-center justify-between gap-2">
        <span className="font-semibold">#{cell.block.block_height}</span>
        <span className={cn("text-[10px] px-1", STATUS_COLORS[cell.status])}>
          {STATUS_LABELS[cell.status]}
        </span>
        {locked && (
          <button className="text-muted hover:text-foreground cursor-pointer" onClick={onClose}>
            <X className="size-3" />
          </button>
        )}
      </div>
      <div className="text-muted-foreground">{formatTime(cell.block.created_at)}</div>
      <div className={STATUS_COLORS[cell.status]}>
        Effort: {cell.block.effort.toFixed(2)}
        {cell.share && <span> | 占比: {(cell.share.ratio * 100).toFixed(4)}%</span>}
      </div>
      {cell.share?.credit_amount != null && (
        <div className="text-green-500 dark:text-green-400">
          入账: <Amount atoms={cell.share.credit_amount} />
        </div>
      )}
      {cell.share?.pending_estimate_atomic != null && (
        <div className="text-yellow-500 dark:text-yellow-400">
          预估: <Amount atoms={cell.share.pending_estimate_atomic} />
        </div>
      )}
      <div className="text-[9px] text-muted-foreground truncate">
        {truncate(cell.block.block_hash, 10, 8)}
      </div>
    </div>
  );
});

const Grid = memo(function Grid({ cells, animPhase, visibleSet, locked, onLock }: {
  cells: BlockCell[];
  animPhase: string;
  visibleSet: Set<string> | null;
  locked: BlockCell | null;
  onLock: (c: BlockCell | null) => void;
}) {
  return (
    <div className="flex justify-center">
      <div className="grid" style={{ gridTemplateColumns: "repeat(20, 1fr)", gap: "3px" }}>
      {cells.map((cell, idx) => {
        const row = Math.floor(idx / 20);
        const col = idx % 20;
        const staggerDelay = row * 10 * 20 + col * 20;
        const show = visibleSet === null || visibleSet.has(cell.block.block_hash);
        const visible = animPhase === "idle" ? false : animPhase === "stagger" ? false : show;
        const isLocked = locked?.block.block_hash === cell.block.block_hash;

        return (
          <HoverCard key={cell.block.block_hash} openDelay={0} closeDelay={0} open={isLocked ? true : locked ? false : undefined}>
            <HoverCardTrigger asChild>
              <div
                className={cn(
                  "size-3.5 rounded-[3px] transition-all duration-300",
                  !visible && "pointer-events-none",
                )}
                style={{
                  opacity: visible ? undefined : animPhase === "stagger" || animPhase === "idle" ? 0 : 0.15,
                  scale: visible ? undefined : animPhase === "idle" || animPhase === "stagger" ? "0.8" : "1",
                  transitionDelay: animPhase === "stagger" ? `${staggerDelay}ms` : animPhase === "color" ? `${idx * 10}ms` : undefined,
                }}
                onClick={() => { if (isLocked) { onLock(null); } else { onLock(cell); } }}
              >
                <div
                  className={cn(
                    "h-full w-full rounded-[3px] transition-all duration-[400ms] ease-in-out",
                    !visible && "bg-transparent",
                    isLocked && "translate-y-[-2px] shadow-sm brightness-110",
                    visible && cell.status === "credited" && CREDITED_COLORS[cell.earningsLevel],
                    visible && cell.status === "pending" && PENDING_COLORS[cell.earningsLevel],
                    visible && cell.status === "miss" && MISS_COLOR,
                  )}
                  style={{
                    transitionDelay: animPhase === "count" ? `${idx * 10}ms` : undefined,
                  }}
                />
              </div>
            </HoverCardTrigger>
            <HoverCardContent side="top" align="center" className="w-56 p-3">
              <CellTooltip cell={cell} locked={isLocked} onClose={() => onLock(null)} />
            </HoverCardContent>
          </HoverCard>
        );
      })}
      </div>
    </div>
  );
});
