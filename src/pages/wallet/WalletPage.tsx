import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { toast } from "sonner";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { QRCodeSVG } from "qrcode.react";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Badge } from "@/components/ui/badge";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
  DialogFooter,
  DialogClose,
} from "@/components/ui/dialog";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Amount } from "@/components/Amount";
import { useCoinStore } from "@/store/coin";
import { usePendingSendStore } from "@/store/pendingSend";
import { COIN_META } from "@/api/coin";
import { DataTable, type Column } from "@/components/DataTable";
import { useUrlPage } from "@/hooks/useUrlPage";
import {
  walletList,
  walletCreate,
  walletImport,
  walletRescan,
  walletImportKey,
  walletExport,
  walletSwitch,
  walletDelete,
  addressList,
  balanceGet,
  transactionsGet,
  type TransactionResponse,
  type ExportWalletResponse,
  type WalletInfoResponse,
} from "@/api/wallet";
import { RefreshCw, Trash2 } from "lucide-react";
import { errMsg, truncate, formatTime } from "@/lib/utils";

async function copyToClipboard(text: string, label = "已复制") {
  try {
    await navigator.clipboard.writeText(text);
    toast.success(label);
  } catch {
    toast.error("复制失败");
  }
}

export function WalletPage() {
    const navigate = useNavigate();
    const qc = useQueryClient();
    const activeCoin = useCoinStore((s) => s.activeCoin);
    const isSwitching = useCoinStore((s) => s.isSwitching);
    const coinMeta = COIN_META[activeCoin];
    const { page, size, setPage } = useUrlPage({ size: 15 });

  const walletsQ = useQuery({
    queryKey: ["wallet", "list"],
    queryFn: walletList,
  });
  const balanceQ = useQuery({
    queryKey: ["wallet", "balance"],
    queryFn: balanceGet,
  });
  const addressesQ = useQuery({
    queryKey: ["wallet", "addresses"],
    queryFn: addressList,
  });
  const txQ = useQuery({
    queryKey: ["wallet", "transactions", page, size],
    queryFn: () => transactionsGet({ count: size, skip: (page - 1) * size }),
  });

  const totalDeduction = usePendingSendStore((s) => s.pending.filter((p) => (p.coin ?? "prl") === activeCoin).reduce((sum, p) => sum + p.amountSats, 0));

  const wallets = walletsQ.data?.wallets ?? [];
  const activeId = walletsQ.data?.active_wallet_id ?? null;
  const activeWallet: WalletInfoResponse | undefined =
    wallets.find((w) => w.id === activeId) ?? wallets[0];
  const currentAddress =
    activeWallet?.first_address ??
    addressesQ.data?.addresses?.[0]?.address ??
    "";
  const canRepairWallet = activeWallet?.kind === "mnemonic";
  const walletNeedsRepair =
    canRepairWallet && activeWallet.discovery_complete === false;

  const invalidateAll = () => {
    qc.invalidateQueries({ queryKey: ["wallet"] });
  };

  const switchMut = useMutation({
    mutationFn: (walletId: string) => walletSwitch({ walletId }),
    onSuccess: () => {
      toast.success("已切换钱包");
      invalidateAll();
    },
    onError: (e) => toast.error(errMsg(e)),
  });

  const [createOpen, setCreateOpen] = useState(false);
  const [createName, setCreateName] = useState("");
  const [createdMnemonic, setCreatedMnemonic] = useState<string | null>(null);
  const [createdBackedUp, setCreatedBackedUp] = useState(false);

  const resetCreateDialog = () => {
    setCreateName("");
    setCreatedMnemonic(null);
    setCreatedBackedUp(false);
  };

  const createMut = useMutation({
    mutationFn: walletCreate,
    onSuccess: (resp) => {
      toast.success("钱包已创建");
      invalidateAll();
      if (resp.mnemonic) {
        setCreatedMnemonic(resp.mnemonic);
      } else {
        setCreateOpen(false);
        resetCreateDialog();
      }
    },
    onError: (e) => toast.error(errMsg(e)),
  });

  const [importOpen, setImportOpen] = useState(false);
  const [importTab, setImportTab] = useState<"mnemonic" | "wif">("mnemonic");
  const [impName, setImpName] = useState("");
  const [impMnemonic, setImpMnemonic] = useState("");
  const [impWif, setImpWif] = useState("");

  const resetImportDialog = () => {
    setImpName("");
    setImpMnemonic("");
    setImpWif("");
    setImportTab("mnemonic");
  };

  const importMnemonicMut = useMutation({
    mutationFn: walletImport,
    onSuccess: (response) => {
      if (response.discovery_complete) {
        toast.success("钱包已导入，钱包数据已恢复");
      } else {
        toast.warning("钱包已导入，但余额和交易记录可能未完整同步");
      }
      setImportOpen(false);
      resetImportDialog();
      invalidateAll();
    },
    onError: (e) => toast.error(errMsg(e)),
  });

  const importWifMut = useMutation({
    mutationFn: walletImportKey,
    onSuccess: () => {
      toast.success("钱包已导入");
      setImportOpen(false);
      resetImportDialog();
      invalidateAll();
    },
    onError: (e) => toast.error(errMsg(e)),
  });

  const [exportOpen, setExportOpen] = useState(false);
  const [exportAck, setExportAck] = useState(false);
  const [exportConfirm, setExportConfirm] = useState("");
  const [exportResult, setExportResult] = useState<ExportWalletResponse | null>(
    null
  );

  const resetExportDialog = () => {
    setExportAck(false);
    setExportConfirm("");
    setExportResult(null);
  };

  const exportMut = useMutation({
    mutationFn: (walletId: string) => walletExport(walletId),
    onSuccess: (resp) => {
      setExportResult(resp);
      toast.success("已导出");
    },
    onError: (e) => toast.error(errMsg(e)),
  });

  const [deleteOpen, setDeleteOpen] = useState(false);
  const [deleteConfirmName, setDeleteConfirmName] = useState("");

  const resetDeleteDialog = () => {
    setDeleteConfirmName("");
  };

  const deleteMut = useMutation({
    mutationFn: (walletId: string) => walletDelete({ walletId }),
    onSuccess: () => {
      toast.success("钱包已删除");
      setDeleteOpen(false);
      resetDeleteDialog();
      invalidateAll();
    },
    onError: (e) => toast.error(errMsg(e)),
  });

  const rescanMut = useMutation({
    mutationFn: (walletId: string) => walletRescan({ walletId }),
    onSuccess: (response) => {
      if (response.discovery_complete) {
        toast.success("余额和交易记录已修复");
      } else {
        toast.warning("修复未完成，请检查节点连接后重试");
      }
      invalidateAll();
    },
    onError: (error) => toast.error(errMsg(error)),
  });

  const deleteEnabled =
    activeWallet !== undefined &&
    deleteConfirmName.trim() === activeWallet.name;

  const [qrOpen, setQrOpen] = useState(false);

  const txs = txQ.data?.transactions ?? [];
  const isLastPage = txs.length < size;
  const totalCount = isLastPage
    ? (page - 1) * size + txs.length
    : page * size + 1;

  const columns: Column<TransactionResponse>[] = [
    {
      key: "time",
      header: "时间",
      cell: (tx) => (
        <span className="whitespace-nowrap">{formatTime(tx.time)}</span>
      ),
    },
    {
      key: "type",
      header: "类型",
      cell: (tx) => {
        const isReceive = tx.category === "receive" || tx.amount > 0;
        return (
          <span
            className={
              isReceive
                ? "text-success font-medium"
                : "text-destructive font-medium"
            }
          >
            {isReceive ? "↓ 收" : "↑ 发"}
          </span>
        );
      },
    },
    {
      key: "amount",
      header: "金额",
      className: "tabular-num text-right",
      cell: (tx) => {
        const isReceive = tx.category === "receive" || tx.amount > 0;
        return (
          <span className={isReceive ? "text-success" : "text-destructive"}>
            <Amount atoms={Math.round(Math.abs(tx.amount) * 1e8)} />
          </span>
        );
      },
    },
    {
      key: "fee",
      header: "手续费",
      className: "tabular-num text-right text-muted",
      cell: (tx) => (tx.fee ? <Amount atoms={Math.round(tx.fee * 1e8)} /> : "—"),
    },
    {
      key: "confirmations",
      header: "确认数",
      className: "text-right",
      cell: (tx) =>
        tx.confirmations > 0 ? (
          <span className="tabular-num">{tx.confirmations}</span>
        ) : (
          <Badge variant="secondary">待确认</Badge>
        ),
    },
    {
      key: "txid",
      header: "TXID",
      className: "font-mono text-xs",
      cell: (tx) => (
        <span className="inline-flex items-center gap-2">
          <span title={tx.txid}>{truncate(tx.txid, 10, 6)}</span>
          <Button
            size="sm"
            variant="ghost"
            className="h-6 px-1 text-xs"
            onClick={() => copyToClipboard(tx.txid, "TXID 已复制")}
          >
            复制
          </Button>
        </span>
      ),
    },
  ];

  const txErr = txQ.error ? errMsg(txQ.error) : null;
  const balErr = balanceQ.error ? errMsg(balanceQ.error) : null;
  const exportEnabled = exportAck && exportConfirm.trim() === "确认";

  return (
    <div className="relative flex h-full flex-col overflow-hidden bg-background">
      {/* 顶部操作栏 */}
      <div className="flex items-center justify-between shrink-0 border-b border-border bg-surface px-4 py-2">
        <div className="flex items-center gap-3">
          <span className="text-[10px] font-semibold tracking-wider uppercase text-muted">
            WALLET
          </span>
          <span className="text-border">│</span>
          <span className="text-[10px] text-muted">冷钱包管理</span>
        </div>
        <div className="flex gap-2">
          <Button size="sm" onClick={() => setCreateOpen(true)}>创建钱包</Button>
          <Button size="sm" variant="outline" onClick={() => setImportOpen(true)}>
            导入钱包
          </Button>
          <Button
            size="sm"
            variant="outline"
            onClick={() => setExportOpen(true)}
            disabled={!activeWallet}
          >
            导出钱包
          </Button>
        </div>
      </div>

      {/* 两栏内容 */}
      <div className="grid grid-cols-1 gap-0 lg:grid-cols-[1fr_1.5fr] flex-1 min-h-0">
        {/* 左栏：余额+钱包信息 */}
        <div className="flex flex-col border-r border-border overflow-y-auto">
          {/* 余额 */}
          <Card className="border-0 border-b rounded-none">
            <CardHeader>
              <CardTitle>BALANCE</CardTitle>
            </CardHeader>
            <CardContent>
              {balErr && !balanceQ.data ? (
                <p className="text-xs text-destructive">{balErr}</p>
              ) : balanceQ.data ? (
                <>
                  <p className="text-2xl font-bold tabular-nums text-primary">
                    <Amount atoms={Math.max(0, balanceQ.data.confirmed - totalDeduction)} />
                  </p>
                  {balanceQ.data.unconfirmed > 0 && (
                    <p className="text-[10px] text-warning mt-1">
                      未确认：
                      <span className="tabular-nums">
                        <Amount atoms={balanceQ.data.unconfirmed} />
                      </span>
                    </p>
                  )}
                  {!balanceQ.data.synced && (
                    <Badge variant="secondary" className="mt-1">同步中</Badge>
                  )}
                </>
              ) : (
                <p className="text-2xl font-bold tabular-nums text-muted animate-pulse select-none">
                  —.—
                </p>
              )}
              <div className="flex flex-wrap gap-2 pt-2">
                <Button
                  size="sm"
                  onClick={() => navigate("/wallet/send")}
                  disabled={!balanceQ.data || !currentAddress}
                >
                  发送
                </Button>
                <Button
                  size="sm"
                  variant="outline"
                  onClick={() => setQrOpen(true)}
                  disabled={!currentAddress}
                >
                  QR
                </Button>
                <Button
                  size="sm"
                  variant="outline"
                  onClick={() =>
                    copyToClipboard(currentAddress, "地址已复制")
                  }
                  disabled={!currentAddress}
                >
                  复制
                </Button>
              </div>
            </CardContent>
          </Card>

          {/* 当前钱包 */}
          <Card className="border-0 border-b rounded-none">
            <CardHeader>
              <CardTitle>CURRENT WALLET</CardTitle>
            </CardHeader>
            <CardContent className="space-y-3">
              {walletsQ.isLoading ? (
                <p className="text-xs text-muted">加载中…</p>
              ) : wallets.length === 0 ? (
                <p className="text-xs text-muted">暂无钱包</p>
              ) : (
                <>
                  <div className="space-y-1">
                    <Label className="text-[10px] text-muted uppercase tracking-wider">钱包</Label>
                    <div className="flex items-center gap-2">
                      <Select
                        value={activeWallet?.id ?? ""}
                        onValueChange={(id) => {
                          if (id && id !== activeId) {
                            switchMut.mutate(id);
                          }
                        }}
                        disabled={switchMut.isPending}
                      >
                        <SelectTrigger className="flex-1">
                          <SelectValue placeholder="选择钱包" />
                        </SelectTrigger>
                        <SelectContent>
                          {wallets.map((w) => (
                            <SelectItem key={w.id} value={w.id}>
                              <span className="font-medium">{w.name}</span>
                              <span className="text-muted ml-2 font-mono text-xs">
                                {truncate(w.first_address, 8, 4)}
                              </span>
                            </SelectItem>
                          ))}
                        </SelectContent>
                      </Select>
                      {activeWallet?.is_active && (
                        <Badge>已激活</Badge>
                      )}
                      {activeWallet && (
                        <Button
                          size="sm"
                          variant="outline"
                          onClick={() => setDeleteOpen(true)}
                        >
                          <Trash2 className="size-3" />
                          删除
                        </Button>
                      )}
                    </div>
                  </div>
                  <div className="space-y-1">
                    <Label className="text-[10px] text-muted uppercase tracking-wider">地址</Label>
                    <div className="flex items-center gap-2">
                      <code className="flex-1 break-all bg-surface-dark border border-border px-2 py-1 font-mono text-xs">
                        {currentAddress || "—"}
                      </code>
                      <Button
                        size="sm"
                        variant="outline"
                        onClick={() =>
                          copyToClipboard(currentAddress, "地址已复制")
                        }
                        disabled={!currentAddress}
                      >
                        复制
                      </Button>
                    </div>
                  </div>
                  {walletNeedsRepair && (
                    <div className="border border-warning/40 bg-warning/5 p-3 text-xs">
                      <div className="font-medium text-warning">
                        钱包数据未完整同步
                      </div>
                      <p className="mt-1 text-muted">
                        余额或交易记录可能不完整。
                      </p>
                      <Button
                        size="sm"
                        variant="outline"
                        className="mt-2"
                        onClick={() => rescanMut.mutate(activeWallet.id)}
                        disabled={rescanMut.isPending}
                      >
                        <RefreshCw className="size-3" />
                        {rescanMut.isPending ? "修复中…" : "立即修复"}
                      </Button>
                    </div>
                  )}
                  {canRepairWallet && !walletNeedsRepair && (
                    <div className="flex justify-end">
                      <Button
                        size="sm"
                        variant="outline"
                        onClick={() => rescanMut.mutate(activeWallet.id)}
                        disabled={rescanMut.isPending}
                      >
                        <RefreshCw className="size-3" />
                        {rescanMut.isPending
                          ? "修复中…"
                          : "修复余额/交易记录"}
                      </Button>
                    </div>
                  )}
                </>
              )}
            </CardContent>
          </Card>
        </div>

        {/* 右栏：交易历史 */}
        <div className="flex flex-col min-h-0">
          <Card className="border-0 flex-1 min-h-0 flex flex-col rounded-none">
            <CardHeader className="shrink-0">
              <CardTitle>TRANSACTION HISTORY</CardTitle>
            </CardHeader>
            <CardContent className="flex-1 min-h-0 overflow-y-auto">
              {txErr && <p className="text-xs text-destructive mb-2">{txErr}</p>}
              <DataTable
                columns={columns}
                rows={txs}
                totalCount={totalCount}
                page={page}
                pageSize={size}
                onPageChange={setPage}
                getRowKey={(tx, i) => `${tx.txid}-${i}`}
                emptyMessage={txQ.isLoading || txQ.isFetching ? "加载中…" : "暂无交易"}
              />
            </CardContent>
          </Card>
        </div>
      </div>

      <Dialog
        open={createOpen}
        onOpenChange={(o) => {
          setCreateOpen(o);
          if (!o) resetCreateDialog();
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>创建新钱包</DialogTitle>
            {!createdMnemonic && (
              <DialogDescription>
                创建后会生成助记词，请务必妥善备份。
              </DialogDescription>
            )}
          </DialogHeader>
          {!createdMnemonic ? (
            <div className="space-y-4">
              <div className="space-y-2">
                <Label>钱包名称</Label>
                <Input
                  value={createName}
                  onChange={(e) => setCreateName(e.target.value)}
                  placeholder="My Wallet"
                />
              </div>
              <DialogFooter>
                <DialogClose asChild>
                  <Button variant="outline">取消</Button>
                </DialogClose>
                <Button
                  onClick={() =>
                    createMut.mutate({
                        name: createName.trim() || undefined,
                        coin: activeCoin,
                      })
                  }
                  disabled={createMut.isPending || !createName.trim()}
                >
                  创建
                </Button>
              </DialogFooter>
            </div>
          ) : (
            <div className="space-y-4">
              <div className="border border-destructive/40 bg-destructive/5 p-3 text-sm">
                <p className="font-medium text-destructive">⚠ 请抄写并妥善保管</p>
                <p className="text-muted mt-1">
                  助记词是恢复钱包的唯一凭证，任何获得它的人都能完全控制此钱包。
                </p>
              </div>
              <div className="bg-surface-dark border border-border p-3 font-mono text-sm break-words">
                {createdMnemonic}
              </div>
              <div className="flex gap-2">
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() =>
                    copyToClipboard(createdMnemonic, "助记词已复制")
                  }
                >
                  复制助记词
                </Button>
              </div>
              <label className="flex items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  checked={createdBackedUp}
                  onChange={(e) => setCreatedBackedUp(e.target.checked)}
                />
                我已备份助记词
              </label>
              <DialogFooter>
                <Button
                  onClick={() => {
                    setCreateOpen(false);
                    resetCreateDialog();
                  }}
                  disabled={!createdBackedUp}
                >
                  完成
                </Button>
              </DialogFooter>
            </div>
          )}
        </DialogContent>
      </Dialog>

      <Dialog
        open={importOpen}
        onOpenChange={(o) => {
          setImportOpen(o);
          if (!o) resetImportDialog();
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>导入钱包</DialogTitle>
          </DialogHeader>
          <Tabs
            value={importTab}
            onValueChange={(v) => setImportTab(v as "mnemonic" | "wif")}
          >
            <TabsList>
              <TabsTrigger value="mnemonic">助记词</TabsTrigger>
              <TabsTrigger value="wif">WIF 私钥</TabsTrigger>
            </TabsList>
            <TabsContent value="mnemonic" className="space-y-4">
              <div className="space-y-2">
                <Label>钱包名称</Label>
                <Input
                  value={impName}
                  onChange={(e) => setImpName(e.target.value)}
                  placeholder="My Wallet"
                />
              </div>
              <div className="space-y-2">
                <Label>助记词（12 或 24 词，空格分隔）</Label>
                <textarea
                  className="border-input bg-background flex min-h-[88px] w-full border px-3 py-2 text-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                  value={impMnemonic}
                  onChange={(e) => setImpMnemonic(e.target.value)}
                  placeholder="abandon abandon abandon ..."
                />
              </div>
              <DialogFooter>
                <DialogClose asChild>
                  <Button variant="outline">取消</Button>
                </DialogClose>
                <Button
                  onClick={() =>
                    importMnemonicMut.mutate({
                        mnemonic: impMnemonic.trim(),
                        name: impName.trim() || undefined,
                        coin: activeCoin,
                      })
                  }
                  disabled={
                    importMnemonicMut.isPending ||
                    !impName.trim() ||
                    !impMnemonic.trim()
                  }
                >
                  {importMnemonicMut.isPending ? "恢复钱包数据…" : "导入"}
                </Button>
              </DialogFooter>
            </TabsContent>
            <TabsContent value="wif" className="space-y-4">
              <div className="space-y-2">
                <Label>钱包名称</Label>
                <Input
                  value={impName}
                  onChange={(e) => setImpName(e.target.value)}
                  placeholder="My Wallet"
                />
              </div>
              <div className="space-y-2">
                <Label>WIF 私钥</Label>
                <Input
                  value={impWif}
                  onChange={(e) => setImpWif(e.target.value)}
                  placeholder="K... / L..."
                />
              </div>
              <DialogFooter>
                <DialogClose asChild>
                  <Button variant="outline">取消</Button>
                </DialogClose>
                <Button
                  onClick={() =>
                    importWifMut.mutate({
                        privateKey: impWif.trim(),
                        name: impName.trim() || undefined,
                        coin: activeCoin,
                      })
                  }
                  disabled={
                    importWifMut.isPending ||
                    !impName.trim() ||
                    !impWif.trim()
                  }
                >
                  导入
                </Button>
              </DialogFooter>
            </TabsContent>
          </Tabs>
        </DialogContent>
      </Dialog>

      <Dialog
        open={exportOpen}
        onOpenChange={(o) => {
          setExportOpen(o);
          if (!o) resetExportDialog();
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>导出钱包</DialogTitle>
            <DialogDescription>
              导出后请妥善保管，任何获得此信息的人可完全控制此钱包。
            </DialogDescription>
          </DialogHeader>
          {!exportResult ? (
            <div className="space-y-4">
              <div className="border border-destructive/40 bg-destructive/5 p-3 text-sm text-destructive">
                ⚠ 高危操作：仅在离线、安全的环境中查看。
              </div>
              <label className="flex items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  checked={exportAck}
                  onChange={(e) => setExportAck(e.target.checked)}
                />
                我了解风险
              </label>
              <div className="space-y-2">
                <Label>输入"确认"二字以启用导出</Label>
                <Input
                  value={exportConfirm}
                  onChange={(e) => setExportConfirm(e.target.value)}
                  placeholder="确认"
                />
              </div>
              <DialogFooter>
                <DialogClose asChild>
                  <Button variant="outline">取消</Button>
                </DialogClose>
                <Button
                  variant="destructive"
                  disabled={
                    !exportEnabled || !activeWallet || exportMut.isPending
                  }
                  onClick={() => {
                    if (activeWallet) exportMut.mutate(activeWallet.id);
                  }}
                >
                  确认导出
                </Button>
              </DialogFooter>
            </div>
          ) : (
            <div className="space-y-4">
              <div className="space-y-1 text-sm">
                <p>
                  钱包：
                  <span className="font-medium">{exportResult.name}</span>
                </p>
                <p>
                  类型：
                  <Badge variant="secondary">
                    {exportResult.kind === "mnemonic" ? "助记词" : "WIF 私钥"}
                  </Badge>
                </p>
              </div>
              <div className="bg-surface-dark border border-border p-3 font-mono text-sm break-words">
                {exportResult.value}
              </div>
              <div className="flex gap-2">
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() =>
                    copyToClipboard(exportResult.value, "已复制")
                  }
                >
                  复制
                </Button>
              </div>
              <DialogFooter>
                <Button
                  onClick={() => {
                    setExportOpen(false);
                    resetExportDialog();
                  }}
                >
                  关闭
                </Button>
              </DialogFooter>
            </div>
          )}
        </DialogContent>
      </Dialog>

      <Dialog open={qrOpen} onOpenChange={setQrOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>接收地址</DialogTitle>
            <DialogDescription>
              扫码或复制下方地址用于接收 {coinMeta.symbol}。
            </DialogDescription>
          </DialogHeader>
          <div className="flex flex-col items-center gap-3">
            {currentAddress ? (
              <div className="bg-white p-3">
                <QRCodeSVG value={currentAddress} size={256} />
              </div>
            ) : (
              <p className="text-sm text-muted">无地址</p>
            )}
            <code className="break-all bg-surface-dark border border-border px-2 py-1 text-xs font-mono">
              {currentAddress || "—"}
            </code>
            <Button
              variant="outline"
              size="sm"
              onClick={() => copyToClipboard(currentAddress, "地址已复制")}
              disabled={!currentAddress}
            >
              复制地址
            </Button>
          </div>
        </DialogContent>
      </Dialog>

      <Dialog
        open={deleteOpen}
        onOpenChange={(o) => {
          setDeleteOpen(o);
          if (!o) resetDeleteDialog();
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>删除钱包</DialogTitle>
            <DialogDescription>
              即将删除钱包「{activeWallet?.name}」，地址{" "}
              {activeWallet
                ? `${truncate(activeWallet.first_address, 10, 6)}…`
                : "—"}
            </DialogDescription>
          </DialogHeader>
          <div className="space-y-4">
            <div className="border border-destructive/40 bg-destructive/5 p-3 text-sm text-destructive">
              ⚠ 删除后助记词/私钥将永久丢失，无法恢复对该钱包的控制。请确保已备份。
            </div>
            <div className="space-y-2">
              <Label>
                请输入钱包名称 "{activeWallet?.name}" 以确认
              </Label>
              <Input
                value={deleteConfirmName}
                onChange={(e) => setDeleteConfirmName(e.target.value)}
                placeholder={activeWallet?.name}
              />
            </div>
            <DialogFooter>
              <DialogClose asChild>
                <Button variant="outline">取消</Button>
              </DialogClose>
              <Button
                variant="destructive"
                disabled={!deleteEnabled || deleteMut.isPending}
                onClick={() => {
                  if (activeWallet) deleteMut.mutate(activeWallet.id);
                }}
              >
                {deleteMut.isPending ? "删除中…" : "确认删除"}
              </Button>
            </DialogFooter>
          </div>
        </DialogContent>
      </Dialog>
      {isSwitching && (
        <div className="absolute inset-0 z-50 flex items-center justify-center bg-background/80 backdrop-blur-sm">
          <p className="text-sm text-muted">切换币种中，请稍候…</p>
        </div>
      )}
    </div>
  );
}
