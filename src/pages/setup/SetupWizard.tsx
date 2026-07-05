import { useEffect, useState } from "react";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Button } from "@/components/ui/button";
import { useConfig } from "@/hooks/useConfig";
import { configSave, type AppConfig } from "@/api/system";
import { toast } from "sonner";

const tips = [
  {
    icon: "🔐",
    title: "钱包",
    desc: "前往「设置 → 钱包管理」，创建新钱包或导入已有的助记词 / WIF 私钥",
  },
  {
    icon: "📈",
    title: "交易所",
    desc: "前往 SafeTrade 创建 API Key（创建时需绑定当前 IP 地址），完成后在设置页填写 Key 即可使用",
  },
  {
    icon: "⛏",
    title: "矿池",
    desc: "前往「设置 → 矿池」填写监控地址，即可追踪矿机状态和 24h 收益",
  },
  {
    icon: "🌐",
    title: "网络环境",
    desc: "本应用依赖境外网络服务（SafeTrade、Blockbook 浏览器、Pearl Fortune 矿池等），需要能够正常访问以上服务的网络环境",
  },
];

export function SetupWizard() {
  const { load } = useConfig();
  const [defaults, setDefaults] = useState<AppConfig | null>(null);

  useEffect(() => {
    load().then((cfg) => cfg && setDefaults(cfg));
  }, [load]);

  if (!defaults) return <div className="text-muted">加载中…</div>;

  const start = () => {
    configSave({ ...defaults, setup_completed: true })
      .then(() => {
        toast.success("配置已保存，所有设置可随时在设置页修改");
        window.location.assign("/dashboard");
      })
      .catch(() => toast.error("保存失败"));
  };

  return (
    <div className="flex h-screen items-center justify-center">
      <Card className="w-full max-w-lg">
        <CardHeader className="text-center">
          <img src="/logo.png" alt="PearlTools" className="mx-auto mb-2" width="64" height="64" />
          <CardTitle className="text-xl font-bold">欢迎使用 PearlTools</CardTitle>
          <p className="text-sm text-muted mt-1">PEARL 币一站式桌面应用</p>
        </CardHeader>
        <CardContent className="space-y-4">
          <p className="text-sm text-muted font-medium">开始之前：</p>
          {tips.map((tip) => (
            <div key={tip.title} className="flex gap-3 rounded-md border border-border p-3">
              <span className="text-xl shrink-0">{tip.icon}</span>
              <div>
                <p className="text-sm font-medium">{tip.title}</p>
                <p className="text-sm text-muted">{tip.desc}</p>
              </div>
            </div>
          ))}
          <div className="text-center pt-2 space-y-2">
            <Button onClick={start} size="lg">
              开始使用 →
            </Button>
            <p className="text-xs text-muted">
              所有设置均可随时修改 · v0.3.7
            </p>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
