// @vitest-environment jsdom

import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { AutomationPage } from "@/pages/automation/AutomationPage";
import type { AutomationConfig, AutomationRule } from "@/api/automation";

const mocks = vi.hoisted(() => ({
  automationGet: vi.fn(),
  automationUpdateSettings: vi.fn(),
  automationCreateRule: vi.fn(),
  automationUpdateRule: vi.fn(),
  automationDeleteRule: vi.fn(),
  automationPauseAll: vi.fn(),
  automationRuleConfirm: vi.fn(),
  automationResolvePending: vi.fn(),
  automationRunNow: vi.fn(),
  walletListAll: vi.fn(),
  exchangeBeneficiaries: vi.fn(),
  exchangeMarket: vi.fn(),
  exchangeCurrency: vi.fn(),
  configLoad: vi.fn(),
  toastSuccess: vi.fn(),
  toastError: vi.fn(),
}));

vi.mock("@/api/automation", () => ({
  automationGet: mocks.automationGet,
  automationUpdateSettings: mocks.automationUpdateSettings,
  automationCreateRule: mocks.automationCreateRule,
  automationUpdateRule: mocks.automationUpdateRule,
  automationDeleteRule: mocks.automationDeleteRule,
  automationPauseAll: mocks.automationPauseAll,
  automationRuleConfirm: mocks.automationRuleConfirm,
  automationResolvePending: mocks.automationResolvePending,
  automationRunNow: mocks.automationRunNow,
}));
vi.mock("@/api/wallet", () => ({ walletListAll: mocks.walletListAll }));
vi.mock("@/api/exchange", () => ({
  exchangeBeneficiaries: mocks.exchangeBeneficiaries,
  exchangeMarket: mocks.exchangeMarket,
  exchangeCurrency: mocks.exchangeCurrency,
}));
vi.mock("@/api/system", () => ({ configLoad: mocks.configLoad }));
vi.mock("sonner", () => ({
  toast: { success: mocks.toastSuccess, error: mocks.toastError },
}));

const rule: AutomationRule = {
  id: "rule-1",
  name: "PRL 自动卖出",
  enabled: true,
  needs_confirmation: false,
  trigger_amount: "10",
  amount_mode: { mode: "all_available" },
  max_amount: "5",
  amount_precision: 8,
  action: { kind: "market_sell", market: "prlusdt" },
  pending_operation: null,
  last_error: null,
  stats: {
    success_count: 2,
    asset: "PRL",
    total_amount: "20",
    quote_asset: "USDT",
    total_quote_amount: "10",
    quote_amount_count: 2,
    total_fee: "0",
    last_success_at: "2026-07-23T00:00:00Z",
  },
  updated_at: "2026-07-23T00:00:00Z",
};

const walletRule: AutomationRule = {
  ...rule,
  id: "rule-wallet",
  name: "矿池钱包转账",
  action: {
    kind: "wallet_transfer",
    wallet_id: "wallet-1",
    coin: "prl",
    destination: "prl1destination",
    fee_rate: 2,
  },
  stats: {
    success_count: 3,
    asset: "PRL",
    total_amount: "81.25",
    quote_asset: null,
    total_quote_amount: "0",
    quote_amount_count: 0,
    total_fee: "0.00006492",
    last_success_at: "2026-07-23T00:00:00Z",
  },
};

const withdrawRule: AutomationRule = {
  ...rule,
  id: "rule-withdraw",
  name: "SafeTrade 提现",
  action: {
    kind: "exchange_withdraw",
    currency: "usdt",
    beneficiary_id: 7,
    blockchain_key: "spl-key",
  },
  stats: {
    success_count: 4,
    asset: "USDT",
    total_amount: "160",
    quote_asset: null,
    total_quote_amount: "0",
    quote_amount_count: 0,
    total_fee: "4",
    last_success_at: "2026-07-23T00:00:00Z",
  },
};

function config(rules: AutomationRule[] = [rule]): AutomationConfig {
  return {
    enabled: true,
    start_on_launch: false,
    keep_running_in_tray: false,
    rules,
    history: [
      {
        id: "event-submitted",
        rule_id: "rule-1",
        level: "submitted",
        message: "已提交 10 PRL 市价卖单",
        created_at: "2026-07-23T00:01:00Z",
        amount: "10",
        asset: "PRL",
        remote_id: "order-1",
      },
      {
        id: "event-legacy-skip",
        rule_id: "rule-1",
        level: "skipped",
        message: "旧版主历史中的余额未达到触发条件",
        created_at: "2026-07-23T00:00:00Z",
      },
    ],
    check_history: [
      {
        id: "event-check",
        rule_id: "rule-1",
        level: "pending",
        message: "等待远端操作终结，暂不重复提交",
        created_at: "2026-07-23T00:02:00Z",
        remote_id: "order-1",
      },
    ],
    last_check_at: "2026-07-23T00:00:00Z",
  };
}

function button(text: string) {
  const found = Array.from(document.body.querySelectorAll("button")).find(
    (element) => element.textContent?.trim() === text,
  );
  if (!found)
    throw new Error(
      `Missing button: ${text}; page=${document.body.textContent}`,
    );
  return found as HTMLButtonElement;
}

function buttonContaining(text: string) {
  const found = Array.from(document.body.querySelectorAll("button")).find(
    (element) => element.textContent?.includes(text),
  );
  if (!found) throw new Error(`Missing button containing: ${text}`);
  return found as HTMLButtonElement;
}

describe("AutomationPage", () => {
  let root: Root | undefined;
  let container: HTMLDivElement;

  beforeEach(() => {
    (
      globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT: boolean }
    ).IS_REACT_ACT_ENVIRONMENT = true;
    Object.values(mocks).forEach((mock) => mock.mockReset());
    mocks.automationGet.mockResolvedValue(config());
    mocks.automationUpdateSettings.mockResolvedValue(config());
    mocks.automationCreateRule.mockResolvedValue(config());
    mocks.automationUpdateRule.mockResolvedValue(config());
    mocks.automationDeleteRule.mockResolvedValue(config([]));
    mocks.automationPauseAll.mockResolvedValue(config());
    mocks.automationRuleConfirm.mockResolvedValue(config());
    mocks.automationResolvePending.mockResolvedValue(config());
    mocks.automationRunNow.mockResolvedValue(true);
    mocks.walletListAll.mockResolvedValue({ wallets: [] });
    mocks.exchangeBeneficiaries.mockResolvedValue([]);
    mocks.exchangeMarket.mockResolvedValue({
      id: "prlusdt",
      base_unit: "prl",
      quote_unit: "usdt",
      amount_precision: 8,
      price_precision: 8,
      min_amount: "0.00000001",
      min_price: "0",
      max_price: "0",
    });
    mocks.exchangeCurrency.mockResolvedValue({
      id: "prl",
      precision: 8,
      withdraw_fee: "0.1",
      min_withdraw_amount: "1",
      withdrawal_enabled: true,
    });
    mocks.configLoad.mockResolvedValue({ wallet: { saved_addresses: [] } });
    container = document.createElement("div");
    document.body.appendChild(container);
  });

  afterEach(() => {
    act(() => root?.unmount());
    container.remove();
  });

  async function renderPage() {
    const client = new QueryClient({
      defaultOptions: { queries: { retry: false } },
    });
    client.setQueryData(["exchange", "market", "prlusdt"], {
      id: "prlusdt",
      base_unit: "prl",
      quote_unit: "usdt",
      amount_precision: 8,
      price_precision: 8,
      total_precision: 8,
      min_amount: "0.00000001",
      min_price: "0",
      max_price: "0",
    });
    act(() => {
      root = createRoot(container);
      root.render(
        <QueryClientProvider client={client}>
          <AutomationPage />
        </QueryClientProvider>,
      );
    });
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 25));
    });
    expect(mocks.automationGet).toHaveBeenCalledOnce();
  }

  it("provides separate creation entry points and separates execution from check logs", async () => {
    await renderPage();

    expect(button("转账规则")).toBeTruthy();
    expect(button("卖出规则")).toBeTruthy();
    expect(button("提现规则")).toBeTruthy();
    expect(document.body.textContent).toContain("已提交 10 PRL 市价卖单");
    expect(document.body.textContent).not.toContain(
      "旧版主历史中的余额未达到触发条件",
    );
    expect(document.body.textContent).not.toContain(
      "等待远端操作终结，暂不重复提交",
    );

    await act(async () => {
      buttonContaining("查看检查日志").click();
      await Promise.resolve();
    });
    expect(document.body.textContent).toContain(
      "旧版主历史中的余额未达到触发条件",
    );
    expect(document.body.textContent).toContain(
      "等待远端操作终结，暂不重复提交",
    );

    await act(async () => {
      document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
      await Promise.resolve();
    });

    await act(async () => {
      button("卖出规则").click();
      await Promise.resolve();
    });

    expect(document.body.textContent).toContain("新建卖出规则");
  });

  it("uses one rule detail view and shows only the requested success metrics", async () => {
    mocks.automationGet.mockResolvedValue(
      config([rule, walletRule, withdrawRule]),
    );
    await renderPage();

    expect(document.body.textContent).toContain("成功卖出次数");
    expect(document.body.textContent).toContain("累计成交数量");
    expect(document.body.textContent).toContain("累计成交金额");
    expect(document.body.textContent).not.toContain("失败次数");
    expect(document.body.textContent).not.toContain("处理中数量");

    await act(async () => {
      buttonContaining("矿池钱包转账").click();
      await Promise.resolve();
    });
    expect(document.body.textContent).toContain("成功转账次数");
    expect(document.body.textContent).toContain("累计转账金额");
    expect(document.body.textContent).toContain("累计矿工费");
    expect(document.body.textContent?.match(/RULE DETAIL/g)).toHaveLength(1);
    expect(document.body.querySelector('[role="dialog"]')).toBeNull();
    expect(button("返回规则列表")).toBeTruthy();

    await act(async () => {
      buttonContaining("SafeTrade 提现").click();
      await Promise.resolve();
    });
    expect(document.body.textContent).toContain("成功提现次数");
    expect(document.body.textContent).toContain("累计提现金额");
    expect(document.body.textContent).toContain("累计手续费");
  });

  it("updates a rule through the dedicated command and requires reconfirmation", async () => {
    await renderPage();

    await act(async () => {
      button("编辑规则").click();
      await new Promise((resolve) => setTimeout(resolve, 25));
    });
    expect(document.body.textContent).toContain("编辑卖出规则");

    await act(async () => {
      button("保存修改并暂停").click();
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(mocks.automationUpdateRule.mock.calls[0][0]).toMatchObject({
      id: "rule-1",
      enabled: false,
      needs_confirmation: true,
    });
  });

  it("loads withdrawal metadata for the selected beneficiary network", async () => {
    mocks.automationGet.mockResolvedValue(config([withdrawRule]));
    mocks.exchangeBeneficiaries.mockResolvedValue([
      {
        id: 7,
        currency_id: "usdt",
        blockchain_key: "spl-key",
        address: "solana-address",
        state: "active",
      },
    ]);
    mocks.exchangeCurrency.mockResolvedValue({
      id: "usdt",
      precision: 6,
      blockchain_key: "spl-key",
      withdraw_fee: "1",
      withdraw_fee_ratio: "0",
      min_withdraw_amount: "2",
      withdrawal_enabled: true,
    });
    await renderPage();

    await act(async () => {
      button("编辑规则").click();
      await new Promise((resolve) => setTimeout(resolve, 100));
    });
    await act(async () => {
      await Promise.resolve();
      await new Promise((resolve) => setTimeout(resolve, 25));
    });

    expect(document.body.textContent).toContain("编辑提现规则");
    expect(mocks.exchangeBeneficiaries).toHaveBeenCalled();
    expect(mocks.exchangeCurrency).toHaveBeenCalledWith("usdt", "spl-key");

    await act(async () => {
      button("保存修改并暂停").click();
      await Promise.resolve();
    });
    expect(mocks.automationUpdateRule.mock.calls[0][0]).toMatchObject({
      amount_precision: 6,
      action: {
        kind: "exchange_withdraw",
        currency: "usdt",
        beneficiary_id: 7,
        blockchain_key: "spl-key",
      },
    });
  });

  it.each([
    [
      { withdrawal_enabled: false },
      "SafeTrade 当前未启用该币种在所选网络上的提现",
    ],
    [
      { withdraw_fee_ratio: "0.01" },
      "SafeTrade 所选网络使用比例提现手续费，当前自动提现不支持",
    ],
    [
      { blockchain_key: "bsc-tokens" },
      "SafeTrade 返回的提现网络元数据与白名单不匹配",
    ],
  ])("blocks invalid network withdrawal metadata", async (patch, message) => {
    mocks.automationGet.mockResolvedValue(config([withdrawRule]));
    mocks.exchangeBeneficiaries.mockResolvedValue([
      {
        id: 7,
        currency_id: "usdt",
        blockchain_key: "spl-key",
        address: "solana-address",
        state: "active",
      },
    ]);
    mocks.exchangeCurrency.mockResolvedValue({
      id: "usdt",
      precision: 6,
      blockchain_key: "spl-key",
      withdraw_fee: "1",
      withdraw_fee_ratio: "0",
      min_withdraw_amount: "2",
      withdrawal_enabled: true,
      ...patch,
    });
    await renderPage();

    await act(async () => {
      button("编辑规则").click();
      await new Promise((resolve) => setTimeout(resolve, 100));
    });
    await act(async () => {
      await Promise.resolve();
      await new Promise((resolve) => setTimeout(resolve, 25));
      button("保存修改并暂停").click();
      await Promise.resolve();
    });

    expect(mocks.toastError).toHaveBeenCalledWith(message);
    expect(mocks.automationUpdateRule).not.toHaveBeenCalled();
  });

  it("deletes only after confirmation and pauses a rule with its dedicated command", async () => {
    await renderPage();

    await act(async () => {
      button("暂停规则").click();
      await Promise.resolve();
    });
    expect(mocks.automationRuleConfirm).toHaveBeenCalledWith("rule-1", false);

    await act(async () => {
      button("删除").click();
      await Promise.resolve();
    });
    expect(document.body.textContent).toContain("删除自动化规则");

    await act(async () => {
      button("删除规则").click();
      await Promise.resolve();
    });
    expect(mocks.automationDeleteRule.mock.calls[0][0]).toBe("rule-1");
  });

  it("requires an explicit remote-result decision for an operation without an id", async () => {
    const uncertainRule: AutomationRule = {
      ...rule,
      enabled: false,
      needs_confirmation: true,
      last_error: "提交结果未知",
      pending_operation: {
        operation_type: "market_sell",
        remote_id: "",
        submitted_at: "2026-07-23T00:00:00Z",
        asset: "PRL",
        amount: "5",
        quote_asset: "USDT",
      },
    };
    mocks.automationGet.mockResolvedValue(config([uncertainRule]));
    await renderPage();

    expect(document.body.textContent).toContain("没有取得远端 ID");
    expect(document.body.textContent).not.toContain("继续查询原操作");

    await act(async () => {
      button("远端未成功").click();
      await Promise.resolve();
    });
    expect(document.body.textContent).toContain("确认远端核实结果");

    await act(async () => {
      button("确认核实结果").click();
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(mocks.automationResolvePending).toHaveBeenCalledWith(
      "rule-1",
      false,
    );
  });

  it("keeps deleted-rule records accessible through the audit archive", async () => {
    const withArchive = config();
    withArchive.history.push({
      id: "deleted-event",
      rule_id: "deleted-rule",
      level: "confirmed",
      message: "已完成 12 PRL 链上转账",
      created_at: "2026-07-22T00:00:00Z",
      remote_id: "deleted-txid",
    });
    mocks.automationGet.mockResolvedValue(withArchive);
    await renderPage();

    await act(async () => {
      buttonContaining("审计归档").click();
      await Promise.resolve();
    });
    expect(document.body.textContent).toContain("已删除规则审计归档");
    expect(document.body.textContent).toContain("deleted-rule");
    expect(document.body.textContent).toContain("已完成 12 PRL 链上转账");
  });
});
