import { transactionStatus } from "@/api/wallet";
import type { Coin } from "@/api/coin";
import { usePendingSendStore } from "@/store/pendingSend";

/**
 * Reconcile persisted outgoing reservations against authoritative chain state.
 *
 * A confirmed transaction is already reflected in the Blockbook balance, so
 * retaining its local reservation would deduct the amount twice. Unconfirmed
 * transactions and failed status checks stay reserved (fail closed) so a
 * temporary backend outage can never make funds look spendable again.
 */
export async function reconcilePendingTransactions(
  beforeClear: () => Promise<void>,
): Promise<void> {
  const pending = usePendingSendStore.getState().pending;
  if (pending.length === 0) return;

  const checks = await Promise.allSettled(
    pending.map(async (item) => ({
      item,
      status: await transactionStatus({
        txid: item.txid,
        coin: item.coin ?? "prl",
      }),
    })),
  );

  const confirmedByCoin: Record<Coin, { txid: string; confirmations: number }[]> = {
    prl: [],
    mdl: [],
  };
  for (const check of checks) {
    if (check.status !== "fulfilled") continue;
    const { item, status } = check.value;
    if (status.confirmations > 0) {
      confirmedByCoin[item.coin ?? "prl"].push({
        txid: item.txid,
        confirmations: status.confirmations,
      });
    }
  }

  const hasConfirmed = confirmedByCoin.prl.length > 0 || confirmedByCoin.mdl.length > 0;
  if (!hasConfirmed) return;

  // Refresh the authoritative balance before releasing any reservation. If
  // this fails, the exception propagates and every pending amount stays held.
  await beforeClear();

  const store = usePendingSendStore.getState();
  store.reconcile(confirmedByCoin.prl, "prl");
  store.reconcile(confirmedByCoin.mdl, "mdl");
}
