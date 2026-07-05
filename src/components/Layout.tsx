import { type ReactNode, useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { NavLink } from "react-router-dom";
import { Wallet, ArrowLeftRight, Pickaxe, LayoutDashboard, Settings } from "lucide-react";
import { cn } from "@/lib/utils";
import { ThemeToggle } from "@/components/ThemeToggle";
import { CoinSwitcher } from "@/components/CoinSwitcher";
import { useGlobalSync } from "@/hooks/useGlobalSync";
import { useUpdateChecker } from "@/hooks/useUpdateChecker";

const navItems = [
  { to: "/dashboard", label: "总览", icon: LayoutDashboard },
  { to: "/wallet", label: "钱包", icon: Wallet },
  { to: "/exchange", label: "交易所", icon: ArrowLeftRight },
  { to: "/mining", label: "矿池", icon: Pickaxe },
  { to: "/settings", label: "设置", icon: Settings },
];

export function Layout({ children }: { children: ReactNode }) {
  const [ver, setVer] = useState("");
  const { latestVersion } = useUpdateChecker();

  useEffect(() => {
    getVersion().then(v => setVer("v" + v)).catch(() => setVer("v0.3.0"));
  }, []);

  // 全局数据同步：每 15 秒静默拉取所有数据写入缓存
  useGlobalSync();

  const hasUpdate = latestVersion && latestVersion !== ver;

  return (
    <div className="flex h-screen flex-col overflow-hidden bg-background">
      <header className="shrink-0 border-b border-border bg-surface">
        <div className="mx-auto flex h-10 max-w-[1600px] items-center justify-between px-3 sm:px-4 lg:px-6">
          <div className="flex items-center gap-2 sm:gap-3 shrink-0">
            <span className="text-sm font-bold tracking-[0.2em] uppercase text-primary">
              PRL
            </span>
            <span className="hidden text-xs text-muted/30 sm:inline">
              TOOLS
            </span>
          </div>

          <nav className="flex items-center gap-0.5">
            {navItems.map(({ to, label, icon: Icon }) => (
              <NavLink
                key={to}
                to={to}
                className={({ isActive }) =>
                  cn(
                    "flex items-center gap-1.5 px-3 py-1.5 text-[11px] tracking-wider uppercase transition-colors",
                    isActive
                      ? "bg-primary/10 text-primary font-semibold"
                      : "text-muted hover:text-foreground hover:bg-surface-dark"
                  )
                }
              >
                <Icon className="h-3.5 w-3.5" />
                <span className="hidden sm:inline">{label}</span>
              </NavLink>
            ))}
          </nav>

          <div className="flex items-center gap-2 sm:gap-3 shrink-0">
            <CoinSwitcher />
            <span className={`hidden text-[10px] sm:inline ${hasUpdate ? "text-yellow-400" : "text-muted/30"}`}>
              {ver}{hasUpdate ? ` → ${latestVersion}` : ""}
            </span>
            {hasUpdate && (
              <span className="hidden text-[10px] text-yellow-400/50 sm:inline">更新可用</span>
            )}
            <span className="hidden text-border sm:inline">│</span>
            <ThemeToggle />
          </div>
        </div>
      </header>

      <main className="flex-1 min-h-0 overflow-hidden">
        {children}
      </main>
    </div>
  );
}
