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
  toastError: vi.fn(),
}));

vi.mock("@/api/wallet", () => ({ coinSwitch: mocks.coinSwitch }));
vi.mock("sonner", () => ({
  toast: { success: mocks.toastSuccess, error: mocks.toastError },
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
    mocks.toastError.mockReset();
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

  it("preserves the current coin and resumes wallet queries when switching fails", async () => {
    mocks.coinSwitch.mockRejectedValueOnce({
      data: { message: "节点不可用" },
    });
    const queryClient = new QueryClient();
    const remove = vi.spyOn(queryClient, "removeQueries");
    const invalidate = vi
      .spyOn(queryClient, "invalidateQueries")
      .mockResolvedValue();
    renderSwitcher(queryClient);

    act(() => button("mdl").click());
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(useCoinStore.getState()).toMatchObject({
      activeCoin: "prl",
      isSwitching: false,
    });
    expect(remove).not.toHaveBeenCalled();
    expect(invalidate).toHaveBeenCalledWith({ queryKey: ["wallet"] });
    expect(mocks.toastSuccess).not.toHaveBeenCalled();
    expect(mocks.toastError).toHaveBeenCalledWith("币种切换失败", {
      description: "节点不可用",
    });
  });

  it("issues only one command for rapid repeated clicks", async () => {
    const pending = deferred<string>();
    mocks.coinSwitch.mockReturnValue(pending.promise);
    const queryClient = new QueryClient();
    vi.spyOn(queryClient, "invalidateQueries").mockResolvedValue();
    renderSwitcher(queryClient);

    await act(async () => {
      button("mdl").click();
      button("mdl").click();
      await Promise.resolve();
    });

    expect(mocks.coinSwitch).toHaveBeenCalledTimes(1);

    pending.resolve("mdl");
    await act(async () => {
      await pending.promise;
      await Promise.resolve();
    });
  });

  it("does nothing when the selected coin is clicked", () => {
    const queryClient = new QueryClient();
    const cancel = vi.spyOn(queryClient, "cancelQueries");
    renderSwitcher(queryClient);

    act(() => button("prl").click());

    expect(cancel).not.toHaveBeenCalled();
    expect(mocks.coinSwitch).not.toHaveBeenCalled();
    expect(mocks.toastSuccess).not.toHaveBeenCalled();
    expect(mocks.toastError).not.toHaveBeenCalled();
    expect(useCoinStore.getState()).toMatchObject({
      activeCoin: "prl",
      isSwitching: false,
    });
  });
});
