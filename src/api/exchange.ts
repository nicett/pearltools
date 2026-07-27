import { invoke } from "@tauri-apps/api/core";

// --- Types (mirror crates/pearl-exchange/src/types.rs) ---
// rust_decimal::Decimal serializes as a string by default (no serde-float
// feature enabled), so all Decimal fields are typed as `string` here.

export interface Market {
  id: string;
  name?: string;
  base_unit: string;
  quote_unit: string;
  amount_precision: number;
  price_precision: number;
  total_precision?: number;
  min_amount: string;
  min_price: string;
  max_price: string;
  state?: string;
}

export interface Ticker {
  last: string;
  open: string;
  high: string;
  low: string;
  volume: string;
  amount: string;
  price_change_percent?: string;
}

export interface OrderBookLevel {
  price: string;
  amount: string;
}

export interface OrderBookDepth {
  asks: OrderBookLevel[];
  bids: OrderBookLevel[];
  sequence?: number;
}

export interface Balance {
  currency: string;
  balance: string;
  locked: string;
}

export interface Order {
  id: number;
  market: string;
  side: string;
  type?: string;
  state: string;
  price?: string;
  origin_amount: string;
  filled_amount: string;
  trades_count: number;
  created_at?: string;
}

export interface Beneficiary {
  id: number;
  currency_id: string;
  blockchain_key?: string;
  address?: string;
  label?: string;
  state?: string;
}

export interface Currency {
  id: string;
  precision: number;
  blockchain_key?: string | null;
  withdraw_fee?: string | null;
  withdraw_fee_ratio?: string | null;
  min_withdraw_amount?: string | null;
  withdrawal_enabled?: boolean;
}

export interface Deposit {
  id: number;
  currency: string;
  blockchain_key?: string;
  amount: string;
  from_address?: string;
  txid?: string;
  status: string;
  created_at?: string;
  updated_at?: string;
  completed_at?: string;
}

export interface Withdraw {
  id: number;
  currency_id: string;
  blockchain_key?: string;
  amount: string;
  fee?: string | null;
  txid?: string;
  status: string;
  beneficiary_id?: number;
  created_at?: string;
}

// --- Wrappers ---
// Tauri 2 default argument_case is camelCase.

export const exchangeTicker = (market: string): Promise<Ticker> =>
  invoke("exchange_ticker", { market });

export const exchangeDepth = (params: {
  market: string;
  limit: number;
}): Promise<OrderBookDepth> => invoke("exchange_depth", params);

export const exchangeKline = (params: {
  market: string;
  period: number;
  limit: number;
  timeFrom?: number;
  timeTo?: number;
}): Promise<unknown> => invoke("exchange_kline", params);

export interface Trade {
  id: number;
  market: string;
  side: "buy" | "sell";
  price: string;
  amount: string;
  total: string;
  created_at: string;
}

export const exchangeTrades = (params: {
  market: string;
  limit?: number;
}): Promise<Trade[]> => invoke("exchange_trades", params);

export const exchangeMarket = (market: string): Promise<Market> =>
  invoke("exchange_market", { market });

export const exchangeCurrency = (
  currency: string,
  blockchainKey?: string,
): Promise<Currency> =>
  invoke("exchange_currency", { currency, blockchainKey });

export const exchangeBalancesSpot = (): Promise<Balance[]> =>
  invoke("exchange_balances_spot");

export const exchangeBeneficiaries = (params?: {
  currencyId?: string;
  stateFilter?: string;
  blockchainKey?: string;
}): Promise<Beneficiary[]> =>
  invoke("exchange_beneficiaries", params ?? {});

export const exchangeDepositsList = (params?: {
  currency?: string;
  status?: string;
  limit?: number;
}): Promise<Deposit[]> => invoke("exchange_deposits_list", params ?? {});

export const exchangeDepositGet = (txid: string): Promise<Deposit> =>
  invoke("exchange_deposit_get", { txid });

export const exchangePlaceOrder = (params: {
  market: string;
  side: string;
  amount?: string;
  price?: string;
  total?: string;
  stopPrice?: string;
}): Promise<Order> => invoke("exchange_place_order", params);

export const exchangeGetOrder = (id: number): Promise<Order> =>
  invoke("exchange_get_order", { id });

export const exchangeCancelOrder = (id: number): Promise<Order> =>
  invoke("exchange_cancel_order", { id });

export const exchangeOrdersList = (params?: {
  market?: string;
  orderState?: string;
  side?: string;
  limit?: number;
}): Promise<Order[]> => invoke("exchange_orders_list", params ?? {});

export const exchangeWithdrawCreate = (params: {
  currency: string;
  blockchainKey: string;
  amount: string;
  beneficiaryId: number;
}): Promise<Withdraw> => invoke("exchange_withdraw_create", params);

export const exchangeWithdrawsList = (params?: {
  currency?: string;
  status?: string;
  limit?: number;
}): Promise<Withdraw[]> => invoke("exchange_withdraws_list", params ?? {});

export const exchangeConnect = (): Promise<void> =>
  invoke("exchange_connect");

export const exchangeDisconnect = (): Promise<void> =>
  invoke("exchange_disconnect");

export const exchangeWsStart = (): Promise<void> =>
  invoke("exchange_ws_start");
