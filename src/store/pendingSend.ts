import { create } from "zustand";
import { persist } from "zustand/middleware";
import type { Coin } from "@/api/coin";

interface PendingTx {
  txid: string;
  amountSats: number;
  coin: Coin;
}

interface PendingSendState {
  pending: PendingTx[];
  addPending: (txid: string, sats: number, coin: Coin) => void;
  /** 按 coin 分开清除：只清除指定 coin 且 confirmations>0 的 pending。
   *  两条链各自独立确认、独立清除，互不干扰。 */
  reconcile(txs: { txid: string; confirmations: number }[], coin: Coin): void;
}

export const usePendingSendStore = create<PendingSendState>()(
  persist(
    (set) => ({
      pending: [],
      addPending: (txid, sats, coin) =>
        set((s) => {
          if (s.pending.some((p) => p.txid === txid)) return s;
          return { pending: [...s.pending, { txid, amountSats: sats, coin }] };
        }),
      reconcile: (txs, coin) =>
        set((s) => {
          const pending = s.pending.filter(
            (p) =>
              // 旧 persist 数据无 coin 字段 → 兜底视为 "prl"（之前只有 PRL 能发送）
              !((p.coin ?? "prl") === coin &&
                txs.some((t) => t.txid === p.txid && t.confirmations > 0)),
          );
          return pending.length === s.pending.length ? s : { pending };
        }),
    }),
    { name: "pending-send-store" },
  ),
);
