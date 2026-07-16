import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { reconcilePendingTransactions } from "@/lib/pendingTransactions";
import { usePendingSendStore } from "@/store/pendingSend";

const mocks = vi.hoisted(() => ({
  transactionStatus: vi.fn(),
}));

vi.mock("@/api/wallet", () => ({
  transactionStatus: mocks.transactionStatus,
}));

describe("reconcilePendingTransactions", () => {
  beforeEach(() => {
    mocks.transactionStatus.mockReset();
    usePendingSendStore.setState({ pending: [] });
  });

  afterEach(() => {
    usePendingSendStore.setState({ pending: [] });
  });

  it("clears confirmed reservations while keeping unconfirmed and unknown ones", async () => {
    usePendingSendStore.setState({
      pending: [
        { txid: "confirmed-prl", amountSats: 100, coin: "prl" },
        { txid: "unconfirmed-prl", amountSats: 200, coin: "prl" },
        { txid: "unknown-mdl", amountSats: 300, coin: "mdl" },
      ],
    });
    mocks.transactionStatus.mockImplementation(
      ({ txid }: { txid: string; coin: "prl" | "mdl" }) => {
        if (txid === "confirmed-prl") {
          return Promise.resolve({ txid, confirmations: 3 });
        }
        if (txid === "unconfirmed-prl") {
          return Promise.resolve({ txid, confirmations: 0 });
        }
        return Promise.reject(new Error("node unavailable"));
      },
    );
    const beforeClear = vi.fn().mockResolvedValue(undefined);

    await reconcilePendingTransactions(beforeClear);

    expect(mocks.transactionStatus).toHaveBeenCalledTimes(3);
    expect(beforeClear).toHaveBeenCalledOnce();
    expect(usePendingSendStore.getState().pending).toEqual([
      { txid: "unconfirmed-prl", amountSats: 200, coin: "prl" },
      { txid: "unknown-mdl", amountSats: 300, coin: "mdl" },
    ]);
  });

  it("does not query the backend when there are no reservations", async () => {
    const beforeClear = vi.fn().mockResolvedValue(undefined);

    await reconcilePendingTransactions(beforeClear);

    expect(mocks.transactionStatus).not.toHaveBeenCalled();
    expect(beforeClear).not.toHaveBeenCalled();
  });

  it("keeps a confirmed reservation when the authoritative balance refresh fails", async () => {
    usePendingSendStore.setState({
      pending: [{ txid: "confirmed-prl", amountSats: 100, coin: "prl" }],
    });
    mocks.transactionStatus.mockResolvedValue({
      txid: "confirmed-prl",
      confirmations: 3,
    });
    const beforeClear = vi.fn().mockRejectedValue(new Error("balance unavailable"));

    await expect(
      reconcilePendingTransactions(beforeClear),
    ).rejects.toThrow("balance unavailable");

    expect(beforeClear).toHaveBeenCalledOnce();
    expect(usePendingSendStore.getState().pending).toEqual([
      { txid: "confirmed-prl", amountSats: 100, coin: "prl" },
    ]);
  });
});
