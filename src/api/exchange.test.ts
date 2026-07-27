import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn());

vi.mock("@tauri-apps/api/core", () => ({ invoke }));

import { exchangeCurrency } from "@/api/exchange";

describe("exchangeCurrency", () => {
  beforeEach(() => invoke.mockReset());

  it("requests metadata for the beneficiary network", async () => {
    invoke.mockResolvedValue({ id: "usdt" });

    await exchangeCurrency("usdt", "spl-key");

    expect(invoke).toHaveBeenCalledWith("exchange_currency", {
      currency: "usdt",
      blockchainKey: "spl-key",
    });
  });
});
