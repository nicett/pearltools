import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { useConfig } from "@/hooks/useConfig";
import { configSave, configPath, secretSet, secretGet, type AppConfig } from "@/api/system";
import { toast } from "sonner";
import { useUpdateChecker } from "@/hooks/useUpdateChecker";

export function SettingsPage() {
  const { config, loading, load, save } = useConfig();
  const [draft, setDraft] = useState<AppConfig | null>(null);
  const [safetradeApiKey, setSafetradeApiKey] = useState("");
  const [safetradeApiSecret, setSafetradeApiSecret] = useState("");
  const [ver, setVer] = useState("");
  const [cfgDir, setCfgDir] = useState("");
  const {
    status: updateStatus,
    latestVersion,
    updateInfo,
    progress,
    updateError,
    checkForUpdates,
    startUpdate,
    restart,
  } = useUpdateChecker();
  const [updateDialogOpen, setUpdateDialogOpen] = useState(false);

  useEffect(() => {
    getVersion().then(v => setVer("v" + v)).catch(() => setVer("v0.3.0"));
    configPath().then(p => setCfgDir(p.replace(/[/\\][^/\\]+$/, ""))).catch(() => {});
  }, []);

  useEffect(() => {
    load();
  }, [load]);

  useEffect(() => {
    if (config) setDraft(config);
  }, [config]);

  useEffect(() => {
    secretGet("safetrade_api_key").then((v) => v && setSafetradeApiKey(v)).catch(() => {});
    secretGet("safetrade_api_secret").then((v) => v && setSafetradeApiSecret(v)).catch(() => {});
  }, []);

  if (!draft) return <div className="p-4 text-xs text-muted">加载中…</div>;

  const update = (fn: (d: AppConfig) => AppConfig) => setDraft(fn(draft));

  const handleSave = async () => {
    const ok = await save(draft);
    if (!ok) {
      toast.error("保存失败");
      return;
    }
    if (safetradeApiKey) await secretSet("safetrade_api_key", safetradeApiKey);
    if (safetradeApiSecret) await secretSet("safetrade_api_secret", safetradeApiSecret);
    toast.success("设置已保存");
  };

  const resetSetup = async () => {
    const updated = { ...draft, setup_completed: false };
    try {
      await configSave(updated);
      toast.success("引导已重置，重新加载中…");
      setTimeout(() => window.location.assign("/dashboard"), 300);
    } catch {
      toast.error("操作失败");
    }
  };

  return (
    <div className="flex h-full flex-col overflow-hidden bg-background">
      {/* 顶部操作栏 */}
      <div className="flex items-center justify-between shrink-0 border-b border-border bg-surface px-4 py-2">
        <div className="flex items-center gap-3">
          <span className="text-[10px] font-semibold tracking-wider uppercase text-muted">
            SETTINGS
          </span>
          <span className="text-border">│</span>
          <span className="text-[10px] text-muted">系统配置</span>
        </div>
        <Button size="sm" onClick={handleSave} disabled={loading}>
          {loading ? "保存中…" : "保存设置"}
        </Button>
      </div>

      {/* 内容区 */}
      <div className="flex-1 min-h-0 overflow-y-auto">
        <div className="p-4">
          <Card>
            <CardContent className="pt-4">
              <Tabs defaultValue="wallet">
                <TabsList>
                  <TabsTrigger value="wallet">冷钱包</TabsTrigger>
                  <TabsTrigger value="exchange">交易所</TabsTrigger>
                  <TabsTrigger value="mining">矿池</TabsTrigger>
                  <TabsTrigger value="general">通用</TabsTrigger>
                </TabsList>

                <TabsContent value="wallet" className="space-y-4 pt-4">
                  <div className="space-y-1">
                    <Label className="text-[10px] text-muted uppercase tracking-wider">Blockbook 主网 URL</Label>
                    <Input
                      value={draft.blockbook.mainnet_url}
                      onChange={(e) => update((d) => ({ ...d, blockbook: { ...d.blockbook, mainnet_url: e.target.value } }))}
                    />
                  </div>
                  <div className="space-y-1">
                    <Label className="text-[10px] text-muted uppercase tracking-wider">Blockbook 测试网 URL</Label>
                    <Input
                      value={draft.blockbook.testnet_url}
                      onChange={(e) => update((d) => ({ ...d, blockbook: { ...d.blockbook, testnet_url: e.target.value } }))}
                    />
                  </div>

                  <div className="mt-6 border-t border-border pt-4">
                    <span className="text-[10px] font-semibold tracking-wider uppercase text-muted">MDL 配置</span>
                    <div className="mt-3 space-y-1">
                      <Label className="text-[10px] text-muted uppercase tracking-wider">MDL Blockbook 主网 URL</Label>
                      <Input
                        value={draft.mdl.blockbook.mainnet_url}
                        onChange={(e) => update((d) => ({ ...d, mdl: { blockbook: { ...d.mdl.blockbook, mainnet_url: e.target.value } } }))}
                      />
                    </div>
                    <div className="mt-3 space-y-1">
                      <Label className="text-[10px] text-muted uppercase tracking-wider">MDL Blockbook 测试网 URL</Label>
                      <Input
                        value={draft.mdl.blockbook.testnet_url}
                        onChange={(e) => update((d) => ({ ...d, mdl: { blockbook: { ...d.mdl.blockbook, testnet_url: e.target.value } } }))}
                      />
                    </div>
                  </div>
                </TabsContent>

                <TabsContent value="exchange" className="space-y-4 pt-4">
                  <div className="flex items-center gap-2">
                    <input
                      type="checkbox"
                      checked={draft.exchange.safetrade.enabled}
                      onChange={(e) => update((d) => ({ ...d, exchange: { safetrade: { ...d.exchange.safetrade, enabled: e.target.checked } } }))}
                    />
                    <Label className="text-[10px] text-muted uppercase tracking-wider">启用 SafeTrade</Label>
                  </div>
                  <div className="space-y-1">
                    <Label className="text-[10px] text-muted uppercase tracking-wider">REST URL</Label>
                    <Input
                      value={draft.exchange.safetrade.rest_url}
                      onChange={(e) => update((d) => ({ ...d, exchange: { safetrade: { ...d.exchange.safetrade, rest_url: e.target.value } } }))}
                    />
                  </div>
                  <div className="space-y-1">
                    <Label className="text-[10px] text-muted uppercase tracking-wider">WebSocket URL</Label>
                    <Input
                      value={draft.exchange.safetrade.ws_url}
                      onChange={(e) => update((d) => ({ ...d, exchange: { safetrade: { ...d.exchange.safetrade, ws_url: e.target.value } } }))}
                    />
                  </div>
                  <div className="space-y-1">
                    <Label className="text-[10px] text-muted uppercase tracking-wider">默认市场</Label>
                    <Input
                      value={draft.exchange.safetrade.default_market}
                      onChange={(e) => update((d) => ({ ...d, exchange: { safetrade: { ...d.exchange.safetrade, default_market: e.target.value } } }))}
                    />
                  </div>
                  <div className="space-y-1">
                    <Label className="text-[10px] text-muted uppercase tracking-wider">API Key</Label>
                    <Input value={safetradeApiKey} onChange={(e) => setSafetradeApiKey(e.target.value)} />
                  </div>
                  <div className="space-y-1">
                    <Label className="text-[10px] text-muted uppercase tracking-wider">API Secret</Label>
                    <Input type="password" value={safetradeApiSecret} onChange={(e) => setSafetradeApiSecret(e.target.value)} />
                  </div>
                </TabsContent>

                <TabsContent value="mining" className="space-y-4 pt-4">
                  {draft.mining.pools.map((pool, i) => (
                    <Card key={pool.id}>
                      <CardHeader><CardTitle>{pool.label}</CardTitle></CardHeader>
                      <CardContent className="space-y-3">
                        <div className="space-y-1">
                          <Label className="text-[10px] text-muted uppercase tracking-wider">Base URL</Label>
                          <Input
                            value={pool.base_url}
                            onChange={(e) => update((d) => {
                              const pools = [...d.mining.pools];
                              pools[i] = { ...pool, base_url: e.target.value };
                              return { ...d, mining: { pools } };
                            })}
                          />
                        </div>
                        <div className="grid grid-cols-2 gap-4">
                          <div className="space-y-1">
                            <Label className="text-[10px] text-muted uppercase tracking-wider">轮询间隔（秒）</Label>
                            <Input
                              type="number"
                              value={pool.poll_interval_sec}
                              onChange={(e) => update((d) => {
                                const pools = [...d.mining.pools];
                                pools[i] = { ...pool, poll_interval_sec: Number(e.target.value) };
                                return { ...d, mining: { pools } };
                              })}
                            />
                          </div>
                          <div className="space-y-1">
                            <Label className="text-[10px] text-muted uppercase tracking-wider">默认监控地址</Label>
                            <Input
                              value={pool.default_address}
                              onChange={(e) => update((d) => {
                                const pools = [...d.mining.pools];
                                pools[i] = { ...pool, default_address: e.target.value };
                                return { ...d, mining: { pools } };
                              })}
                            />
                          </div>
                        </div>
                      </CardContent>
                    </Card>
                  ))}
                </TabsContent>

                <TabsContent value="general" className="pt-4 space-y-4">
                  <div className="space-y-1">
                    <Label className="text-[10px] text-muted uppercase tracking-wider">数据目录</Label>
                    <Input value={cfgDir} disabled />
                    <p className="text-xs text-muted">config.toml / wallets.json 存放路径</p>
                  </div>
                  <div className="flex items-center gap-3">
                    <p className="text-xs text-muted">PearlTools {ver}</p>
                    {latestVersion && latestVersion !== ver ? (
                      <span className="text-xs text-yellow-400">最新: {latestVersion}</span>
                    ) : updateStatus === "checking" ? (
                      <span className="text-xs text-muted">检查中...</span>
                    ) : (
                      <span className="text-xs text-muted">已是最新</span>
                    )}
                    {latestVersion && latestVersion !== ver ? (
                      <Button
                        variant="outline"
                        size="sm"
                        onClick={() => setUpdateDialogOpen(true)}
                      >
                        立即更新
                      </Button>
                    ) : (
                      <Button
                        variant="outline"
                        size="sm"
                        onClick={() => checkForUpdates()}
                        disabled={updateStatus === "checking"}
                      >
                        {updateStatus === "checking" ? "检查中..." : "检查更新"}
                      </Button>
                    )}
                  </div>
                  <div className="flex items-center gap-3 pt-2 border-t border-border">
                    <p className="text-xs text-muted">首次引导</p>
                    <Button variant="outline" size="sm" onClick={resetSetup}>重新查看引导</Button>
                  </div>
                </TabsContent>
              </Tabs>
            </CardContent>
          </Card>
        </div>
      </div>

      <Dialog open={updateDialogOpen} onOpenChange={setUpdateDialogOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>发现新版本 {latestVersion}</DialogTitle>
            <DialogDescription>
              当前 {ver} → 最新 {latestVersion}
            </DialogDescription>
          </DialogHeader>
          {updateInfo?.notes && (
            <div className="max-h-60 overflow-y-auto rounded border border-border bg-surface p-3">
              <div className="whitespace-pre-wrap text-xs text-muted-foreground">
                {updateInfo.notes}
              </div>
            </div>
          )}
          {updateStatus === "downloading" && (
            <div className="space-y-1">
              <div className="flex justify-between text-xs text-muted">
                <span>下载中...</span>
                <span>{progress}%</span>
              </div>
              <div className="h-1.5 w-full overflow-hidden rounded bg-border">
                <div
                  className="h-full bg-primary transition-all"
                  style={{ width: `${progress}%` }}
                />
              </div>
            </div>
          )}
          {updateError && (
            <p className="text-xs text-red-500">{updateError}</p>
          )}
          <DialogFooter>
            {progress === 100 && !updateError ? (
              <Button onClick={restart}>立即重启</Button>
            ) : updateStatus === "downloading" ? (
              <Button disabled>下载中 {progress}%</Button>
            ) : (
              <>
                <Button variant="outline" onClick={() => setUpdateDialogOpen(false)}>
                  稍后
                </Button>
                <Button onClick={() => startUpdate()}>开始更新</Button>
              </>
            )}
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}
