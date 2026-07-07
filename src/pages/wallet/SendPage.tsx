import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import { toast } from "sonner";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogClose,
} from "@/components/ui/dialog";
import { Trash2, CheckCircle2, Copy } from "lucide-react";
import {
  feeEstimate,
  sendPreview,
  send,
  addressValidate,
  balanceGet,
  utxosGet,
  transactionsGet,
  type TransactionPreview,
  type FeeEstimateResponse,
  type SendResponse,
} from "@/api/wallet";
import { configLoad, configSave } from "@/api/system";
import { useCoinStore } from "@/store/coin";
import { usePendingSendStore } from "@/store/pendingSend";
import { COIN_META } from "@/api/coin";
import { Amount } from "@/components/Amount";
import { errMsg } from "@/lib/utils";

// 1 coin = 1e8 atoms；标准 Taproot 输出 dust 阈值 546 atoms（PRL/MDL 通用）
const DUST_LIMIT_ATOMS = 546;
const MIN_SEND_COIN = DUST_LIMIT_ATOMS / 1e8;

export function SendPage() {
  const navigate = useNavigate();
  const qc = useQueryClient();
  const activeCoin = useCoinStore((s) => s.activeCoin);
  const isSwitching = useCoinStore((s) => s.isSwitching);
  const coinMeta = COIN_META[activeCoin];
  const feeQ = useQuery({ queryKey: ["wallet", "fee"], queryFn: feeEstimate });
  const balanceQ = useQuery({ queryKey: ["wallet", "balance"], queryFn: balanceGet });
  const utxosQ = useQuery({ queryKey: ["wallet", "utxos"], queryFn: utxosGet });
  const configQ = useQuery({ queryKey: ["system", "config"], queryFn: configLoad });
  const reconcileQ = useQuery({
    queryKey: ["wallet", "transactions", "reconcile"],
    queryFn: () => transactionsGet({ count: 50, skip: 0 }),
    refetchInterval: 10_000,
  });
  const addPending = usePendingSendStore((s) => s.addPending);
  const reconcile = usePendingSendStore((s) => s.reconcile);
  const totalDeduction = usePendingSendStore((s) =>
    s.pending.filter((p) => (p.coin ?? "prl") === activeCoin).reduce((sum, p) => sum + p.amountSats, 0),
  );

  // 双链独立 reconcile：当前链用缓存数据，另一链并行拉取，各自按 coin 清除 pending。
  useEffect(() => {
    if (!reconcileQ.data) return;
    reconcile(reconcileQ.data.transactions, activeCoin);
    const otherCoin = activeCoin === "prl" ? "mdl" : "prl";
    transactionsGet({ count: 50, coin: otherCoin })
      .then((otherData) => reconcile(otherData.transactions, otherCoin))
      .catch(() => {});
  }, [reconcileQ.data, activeCoin]); // eslint-disable-line

  const [toAddress, setToAddress] = useState("");
  const [amount, setAmount] = useState("");
  const [feeRate, setFeeRate] = useState<string>("");
  const [addressValid, setAddressValid] = useState<boolean | null>(null);

  const [preview, setPreview] = useState<TransactionPreview | null>(null);
  const [previewOpen, setPreviewOpen] = useState(false);
  const [sendResult, setSendResult] = useState<SendResponse | null>(null);
  const [saveAddrOpen, setSaveAddrOpen] = useState(false);
  const [addrLabel, setAddrLabel] = useState("");
  const [selectedSavedKey, setSelectedSavedKey] = useState("");

  useEffect(() => {
    if (!toAddress) {
      setAddressValid(null);
      return;
    }
    let cancelled = false;
    const t = setTimeout(() => {
      addressValidate(toAddress)
        .then((r) => {
          if (!cancelled) setAddressValid(r.valid);
        })
        .catch(() => {
          if (!cancelled) setAddressValid(false);
        });
    }, 300);
    return () => {
      cancelled = true;
      clearTimeout(t);
    };
  }, [toAddress]);

  const setTier = (tier: keyof FeeEstimateResponse) => {
    if (feeQ.data) {
      setFeeRate(String(feeQ.data[tier].fee_rate));
    }
  };

  const savedAddresses = configQ.data?.wallet.saved_addresses ?? [];

  const handleSaveAddress = async () => {
    const label = addrLabel.trim() || toAddress.slice(0, 8);
    try {
      const draft = await configLoad();
      const next = [...draft.wallet.saved_addresses.filter((a) => a.address !== toAddress), { label, address: toAddress }];
      await configSave({ ...draft, wallet: { ...draft.wallet, saved_addresses: next } });
      qc.invalidateQueries({ queryKey: ["system", "config"] });
      toast.success("已保存常用地址");
      setSaveAddrOpen(false);
      setAddrLabel("");
    } catch (e) {
      toast.error(errMsg(e));
    }
  };

  const handleDeleteAddress = async (address: string) => {
    try {
      const draft = await configLoad();
      const next = draft.wallet.saved_addresses.filter((a) => a.address !== address);
      await configSave({ ...draft, wallet: { ...draft.wallet, saved_addresses: next } });
      qc.invalidateQueries({ queryKey: ["system", "config"] });
      if (selectedSavedKey === address) setSelectedSavedKey("");
      toast.success("已删除");
    } catch (e) {
      toast.error(errMsg(e));
    }
  };

  const handleMaxAmount = () => {
    const confirmedAtoms = (balanceQ.data?.confirmed ?? 0) - totalDeduction;
    if (confirmedAtoms <= 0) {
      toast.error("无可用余额");
      return;
    }
    const utxos = utxosQ.data?.utxos ?? [];
    if (utxos.length === 0) {
      toast.error("无可用 UTXO");
      return;
    }
    const estimatedVbytes = 10 + 58 * utxos.length + 43 * 2;
    const rate =
      feeRate ? Number(feeRate) :
      feeQ.data ? feeQ.data.medium.fee_rate :
      0;
    if (!Number.isFinite(rate) || rate <= 0) {
      toast.error("请先选择有效的费率");
      return;
    }
    const feeAtoms = rate * estimatedVbytes;
    const maxAtoms = confirmedAtoms - feeAtoms;
    if (maxAtoms <= 0) {
      toast.error("余额不足以支付手续费");
      return;
    }
    setAmount((maxAtoms / 1e8).toFixed(8));
  };

  const previewMut = useMutation({
    mutationFn: sendPreview,
    onSuccess: (res) => {
      setPreview(res);
      setPreviewOpen(true);
    },
    onError: (e) => toast.error(String(e)),
  });

  const sendMut = useMutation({
    mutationFn: send,
    onSuccess: (res) => {
      setSendResult(res);
      const sentAmount = parseFloat(amount) || 0;
      const sentAtoms = Math.round((sentAmount + res.fee) * 1e8);
      addPending(res.txid, sentAtoms, activeCoin);

      // ponytail: tx list refresh, pending cleared by reconcile on confirmations>0
      setTimeout(() => {
        qc.invalidateQueries({ queryKey: ["wallet", "transactions"] });
      }, 5_000);
    },
    onError: (e) => toast.error(errMsg(e)),
  });

  const handlePreview = () => {
    const amt = Number(amount);
    if (!toAddress || !Number.isFinite(amt) || amt <= 0) {
      toast.error("请输入有效的地址和金额");
      return;
    }
    if (amt < MIN_SEND_COIN) {
      toast.error(`金额低于 dust 限制 ${MIN_SEND_COIN.toFixed(8)} ${coinMeta.symbol}（${DUST_LIMIT_ATOMS} ${coinMeta.atomUnit}），节点会拒绝该交易`);
      return;
    }
    if (addressValid === false) {
      toast.error("地址无效");
      return;
    }
    const rate = feeRate ? Number(feeRate) : undefined;
    if (feeRate && (!Number.isFinite(rate!) || rate! <= 0)) {
      toast.error("费率无效");
      return;
    }
    previewMut.mutate({ toAddress, amount: amt, feeRate: rate });
  };

  const handleConfirmSend = () => {
    if (!preview) return;
    const amt = Number(amount);
    const rate = feeRate ? Number(feeRate) : undefined;
    sendMut.mutate({ toAddress, amount: amt, feeRate: rate });
  };

  const handleCloseAfterSend = () => {
    setPreviewOpen(false);
    setPreview(null);
    setSendResult(null);
    setToAddress("");
    setAmount("");
    setFeeRate("");
    setSelectedSavedKey("");
  };

  const fees = feeQ.data;
  const previewing = previewMut.isPending;
  const sending = sendMut.isPending;

  return (
    <div className="relative flex h-full flex-col overflow-hidden p-4">
      <div className="flex items-center justify-between shrink-0 pb-3">
        <h1 className="text-lg font-bold tracking-wider uppercase text-muted">发送</h1>
        <Button variant="outline" size="sm" onClick={() => navigate("/wallet")}>
          返回钱包
        </Button>
      </div>

      <Card className="flex-1 min-h-0 flex flex-col">
        <CardHeader>
          <CardTitle>转账</CardTitle>
        </CardHeader>
        <CardContent className="flex-1 min-h-0 overflow-y-auto space-y-4">
          <div className="space-y-2">
            <Label>收款地址</Label>
            {savedAddresses.length > 0 && (
              <div className="flex flex-wrap gap-1">
                {savedAddresses.map((a) => (
                  <button
                    key={a.address}
                    onClick={() => {
                      setToAddress(a.address);
                      setSelectedSavedKey(a.address);
                    }}
                    className={`px-2 py-0.5 text-[10px] border transition-colors ${
                      selectedSavedKey === a.address
                        ? "bg-primary text-primary-foreground border-primary"
                        : "border-border text-muted hover:text-foreground hover:bg-muted/30"
                    }`}
                  >
                    {a.label}
                  </button>
                ))}
              </div>
            )}
            <div className="flex items-center gap-2">
              <Input
                value={toAddress}
                onChange={(e) => {
                  setToAddress(e.target.value);
                  setSelectedSavedKey(
                    savedAddresses.find((a) => a.address === e.target.value)?.address ?? ""
                  );
                }}
                placeholder={`${coinMeta.symbol} 地址`}
              />
              {selectedSavedKey ? (
                <Button
                  size="sm"
                  variant="outline"
                  onClick={() => handleDeleteAddress(selectedSavedKey)}
                  title={`删除常用地址「${savedAddresses.find((a) => a.address === selectedSavedKey)?.label ?? ""}」`}
                >
                  <Trash2 className="size-3" />
                  删除
                </Button>
              ) : (
                addressValid === true && (
                  <Button
                    size="sm"
                    variant="outline"
                    onClick={() => setSaveAddrOpen(true)}
                  >
                    保存
                  </Button>
                )
              )}
            </div>
            {toAddress && addressValid === false && (
              <p className="text-xs text-destructive">地址格式无效</p>
            )}
            {toAddress && addressValid === true && (
              <p className="text-xs text-muted">
                地址有效
                {selectedSavedKey && (
                  <span className="ml-1">
                    · 标签：{savedAddresses.find((a) => a.address === selectedSavedKey)?.label}
                  </span>
                )}
              </p>
            )}
          </div>

          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <Label>金额（{coinMeta.symbol}）</Label>
              <span className="text-xs text-muted">
                可用余额: <Amount atoms={Math.max(0, (balanceQ.data?.confirmed ?? 0) - totalDeduction)} />
                {(balanceQ.data?.unconfirmed ?? 0) > 0 && (
                  <span className="ml-1">（未确认: <Amount atoms={balanceQ.data?.unconfirmed ?? 0} />）</span>
                )}
              </span>
            </div>
            <div className="flex gap-2">
              <Input
                type="number"
                step="0.00000001"
                min="0"
                value={amount}
                onChange={(e) => setAmount(e.target.value)}
                placeholder="0.00000000"
              />
              <Button size="sm" variant="outline" onClick={handleMaxAmount}>
                MAX
              </Button>
            </div>
          </div>

          <div className="space-y-2">
            <Label>费率（{coinMeta.atomUnit}/vB，可选）</Label>
            <div className="flex gap-2">
              <Input
                type="number"
                min="0"
                value={feeRate}
                onChange={(e) => setFeeRate(e.target.value)}
                placeholder="留空使用默认"
              />
            </div>
            {fees && (
              <div className="flex flex-wrap gap-2">
                <Button
                  size="sm"
                  variant="outline"
                  onClick={() => setTier("low")}
                >
                  低 ({fees.low.fee_rate} {coinMeta.atomUnit}/vB · ~{fees.low.estimated_minutes}m)
                </Button>
                <Button
                  size="sm"
                  variant="outline"
                  onClick={() => setTier("medium")}
                >
                  中 ({fees.medium.fee_rate} {coinMeta.atomUnit}/vB · ~{fees.medium.estimated_minutes}m)
                </Button>
                <Button
                  size="sm"
                  variant="outline"
                  onClick={() => setTier("high")}
                >
                  高 ({fees.high.fee_rate} {coinMeta.atomUnit}/vB · ~{fees.high.estimated_minutes}m)
                </Button>
              </div>
            )}
          </div>

          <div className="flex justify-end">
            <Button onClick={handlePreview} disabled={previewing}>
              {previewing ? "计算中…" : "预览"}
            </Button>
          </div>
        </CardContent>
      </Card>

      <Dialog open={saveAddrOpen} onOpenChange={setSaveAddrOpen}>
        <DialogContent className="max-w-sm">
          <DialogHeader>
            <DialogTitle>保存常用地址</DialogTitle>
          </DialogHeader>
          <div className="space-y-3">
            <div className="space-y-2">
              <Label>标签（可选）</Label>
              <Input
                value={addrLabel}
                onChange={(e) => setAddrLabel(e.target.value)}
                placeholder="默认取地址前 8 位"
              />
            </div>
            <p className="text-xs text-muted break-all">地址: {toAddress}</p>
          </div>
          <div className="flex justify-end gap-2">
            <DialogClose asChild>
              <Button variant="outline">取消</Button>
            </DialogClose>
            <Button onClick={handleSaveAddress}>保存</Button>
          </div>
        </DialogContent>
      </Dialog>

      <Dialog open={previewOpen} onOpenChange={(open) => { if (!open) handleCloseAfterSend(); }}>
        <DialogContent>
          {sendResult && preview ? (
            <>
              <DialogHeader>
                <DialogTitle className="flex items-center gap-2 text-success">
                  <CheckCircle2 className="size-5" />
                  交易已广播
                </DialogTitle>
              </DialogHeader>
              <div className="space-y-3 text-sm">
                <div className="rounded border border-border bg-muted/30 p-2">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-muted shrink-0">TXID</span>
                    <span className="font-mono text-xs break-all select-all">
                      {sendResult.txid}
                    </span>
                    <button
                      onClick={() => navigator.clipboard.writeText(sendResult.txid)}
                      className="shrink-0 text-muted hover:text-foreground"
                      title="复制 TXID"
                    >
                      <Copy className="size-3.5" />
                    </button>
                  </div>
                </div>
                <div className="flex justify-between">
                  <span className="text-muted">收款地址</span>
                  <span className="font-mono text-xs break-all max-w-[60%] text-right">
                    {preview.to_address}
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="text-muted">金额</span>
                  <span className="font-mono"><Amount atoms={Math.round(preview.amount * 1e8)} /></span>
                </div>
                <div className="flex justify-between">
                  <span className="text-muted">手续费</span>
                  <span className="font-mono"><Amount atoms={Math.round(sendResult.fee * 1e8)} /></span>
                </div>
                <div className="flex justify-between">
                  <span className="text-muted">输入 / 输出</span>
                  <span className="font-mono">
                    {sendResult.inputs} / {sendResult.outputs}
                  </span>
                </div>
              </div>
              <div className="flex justify-end">
                <Button onClick={handleCloseAfterSend}>完成</Button>
              </div>
            </>
          ) : (
            <>
              <DialogHeader>
                <DialogTitle>确认交易</DialogTitle>
              </DialogHeader>
              {preview && (
                <div className="space-y-3 text-sm">
                  <div className="flex justify-between">
                    <span className="text-muted">收款地址</span>
                    <span className="font-mono text-xs break-all max-w-[60%] text-right">
                      {preview.to_address}
                    </span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-muted">金额</span>
                    <span><Amount atoms={Math.round(preview.amount * 1e8)} /></span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-muted">手续费</span>
                    <span><Amount atoms={Math.round(preview.fee * 1e8)} /></span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-muted">输入合计</span>
                    <span><Amount atoms={Math.round(preview.total_input * 1e8)} /></span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-muted">输出合计</span>
                    <span><Amount atoms={Math.round(preview.total_output * 1e8)} /></span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-muted">输入 / 输出</span>
                    <span>
                      {preview.inputs} / {preview.outputs}
                    </span>
                  </div>
                </div>
              )}
              <div className="flex justify-end gap-2">
                <DialogClose asChild>
                  <Button variant="outline" disabled={sending}>
                    取消
                  </Button>
                </DialogClose>
                <Button onClick={handleConfirmSend} disabled={sending}>
                  {sending ? "发送中…" : "确认发送"}
                </Button>
              </div>
            </>
          )}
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