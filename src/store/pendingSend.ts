import { create } from "zustand";
import { persist } from "zustand/middleware";

interface PendingTx {
  txid: string;
  amountSats: number;
}

interface PendingSendState {
  pending: PendingTx[];
  addPending: (txid: string, sats: number) => void;
  reconcile(txs: { txid: string; confirmations: number }[]): void;
}

export const usePendingSendStore = create<PendingSendState>()(
  persist(
    (set) => ({
      pending: [],
      addPending: (txid, sats) =>
        set((s) => {
          if (s.pending.some((p) => p.txid === txid)) return s;
          return { pending: [...s.pending, { txid, amountSats: sats }] };
        }),
      reconcile: (txs) =>
        set((s) => ({
          pending: s.pending.filter(
            (p) => !txs.some((t) => t.txid === p.txid && t.confirmations > 0),
          ),
        })),
    }),
    { name: "pending-send-store" },
  ),
);
