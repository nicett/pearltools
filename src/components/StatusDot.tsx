import { cn } from "@/lib/utils";

interface StatusDotProps {
  kind: "online" | "offline" | "reconnecting" | "error";
  className?: string;
}

/**
 * WS / 连接状态指示点。
 *
 * 颜色规范（来自 U1 设计体系）：
 * - online        → bg-success
 * - offline       → bg-muted-foreground
 * - reconnecting  → bg-warning + animate-pulse
 * - error         → bg-destructive
 */
export function StatusDot({ kind, className }: StatusDotProps) {
  const color =
    kind === "online"
      ? "bg-success"
      : kind === "reconnecting"
      ? "bg-warning animate-pulse"
      : kind === "error"
      ? "bg-destructive animate-pulse"
      : "bg-muted-foreground";

  const label =
    kind === "online" ? "在线" : kind === "reconnecting" ? "重连中" : kind === "error" ? "连接错误" : "离线";

  return (
    <span
      role="status"
      aria-label={label}
      title={label}
      className={cn("inline-block size-2 rounded-full", color, className)}
    />
  );
}

export default StatusDot;
