import { useEffect, useState } from "react";
import { useTheme } from "next-themes";
import { cn } from "@/lib/utils";

/**
 * 三态主题切换按钮组：☀ (light) / ☾ (dark) / ◉ (system)。
 *
 * 匹配 pearl-compute.pages.dev 工业风设计：
 * - 三个按钮并排显示在同一个 border 容器内
 * - 当前激活态 bg-accent/10 text-accent
 * - 非激活态 text-muted hover:text-gray-200
 */
export function ThemeToggle() {
  const { theme, setTheme } = useTheme();
  const [mounted, setMounted] = useState(false);

  useEffect(() => {
    setMounted(true);
  }, []);

  if (!mounted) {
    return (
      <div className="flex items-center border border-border">
        <button className="px-2 py-1 text-xs text-muted" disabled>☀</button>
        <button className="px-2 py-1 text-xs border-x border-border text-muted" disabled>☾</button>
        <button className="px-2 py-1 text-xs text-muted" disabled>◉</button>
      </div>
    );
  }

  const items = [
    { value: "light" as const, icon: "☀" },
    { value: "dark" as const, icon: "☾" },
    { value: "system" as const, icon: "◉" },
  ];

  return (
    <div className="flex items-center border border-border">
      {items.map((item, i) => (
        <button
          key={item.value}
          onClick={() => setTheme(item.value)}
          className={cn(
            "px-2 py-1 text-xs transition-colors",
            i > 0 && "border-l border-border",
            theme === item.value
              ? "bg-primary/10 text-primary"
              : "text-muted hover:text-foreground"
          )}
          title={item.value === "light" ? "亮色" : item.value === "dark" ? "暗色" : "跟随系统"}
        >
          {item.icon}
        </button>
      ))}
    </div>
  );
}

export default ThemeToggle;
