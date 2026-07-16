// @vitest-environment jsdom

import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { CoinSwitcher } from "@/components/CoinSwitcher";
import { useCoinStore } from "@/store/coin";

const mocks = vi.hoisted(() => ({
  coinSwitch: vi.fn(),
  toastSuccess: vi.fn(),
}));

vi.mock("@/api/wallet", () => ({ coinSwitch: mocks.coinSwitch }));
vi.mock("sonner", () => ({
  toast: { success: mocks.toastSuccess, error: vi.fn() },
}));

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}

describe("CoinSwitcher", () => {
  let container: HTMLDivElement;
  let root: Root | undefined;

  beforeEach(() => {
    mocks.coinSwitch.mockReset();
    mocks.toastSuccess.mockReset();
    useCoinStore.setState({ activeCoin: "prl", isSwitching: false });
    container = document.createElement("div");
    document.body.appendChild(container);
  });

  afterEach(() => {
    act(() => root?.unmount());
    container.remove();
  });

  function renderSwitcher(queryClient: QueryClient) {
    act(() => {
      root = createRoot(container);
      root.render(
        <QueryClientProvider client={queryClient}>
          <CoinSwitcher />
        </QueryClientProvider>,
      );
    });
  }

  function button(coin: "prl" | "mdl") {
    const match = Array.from(container.querySelectorAll("button")).find(
      (item) => item.textContent === coin,
    );
    if (!match) throw new Error(`Missing ${coin} button`);
    return match;
  }

  it("keeps the current coin until the backend confirms, then refreshes wallet data", async () => {
    const pending = deferred<string>();
    mocks.coinSwitch.mockReturnValueOnce(pending.promise);
    const queryClient = new QueryClient();
    const cancel = vi.spyOn(queryClient, "cancelQueries").mockResolvedValue();
    const remove = vi.spyOn(queryClient, "removeQueries").mockImplementation(() => {
      expect(useCoinStore.getState().activeCoin).toBe("prl");
    });
    const invalidate = vi
      .spyOn(queryClient, "invalidateQueries")
      .mockResolvedValue();
    renderSwitcher(queryClient);

    act(() => button("mdl").click());

    expect(useCoinStore.getState()).toMatchObject({
      activeCoin: "prl",
      isSwitching: true,
    });
    expect(cancel).toHaveBeenCalledWith({ queryKey: ["wallet"] });

    pending.resolve("mdl");
    await act(async () => {
      await pending.promise;
      await Promise.resolve();
    });

    expect(mocks.coinSwitch).toHaveBeenCalledWith({ coin: "mdl" });
    expect(remove).toHaveBeenCalledWith({ queryKey: ["wallet"] });
    expect(invalidate).toHaveBeenCalledWith({ queryKey: ["wallet"] });
    expect(useCoinStore.getState()).toMatchObject({
      activeCoin: "mdl",
      isSwitching: false,
    });
    expect(mocks.toastSuccess).toHaveBeenCalledWith("已切换至 MDL");
  });
});
