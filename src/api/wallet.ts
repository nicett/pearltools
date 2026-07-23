import { invoke } from "@tauri-apps/api/core";

// --- Response types (mirror crates/pearl-wallet/src/api/*.rs) ---

export interface WalletInfoResponse {
  id: string;
  name: string;
  kind: "mnemonic" | "wif";
  coin: "prl" | "mdl";
  address_count: number;
  first_address: string;
  created_at: string;
  is_active: boolean;
  mnemonic: string | null;
  discovery_complete: boolean;
}

export interface WalletListResponse {
  wallets: WalletInfoResponse[];
  active_wallet_id: string | null;
}

export interface DeleteWalletResponse {
  success: boolean;
  message: string;
}

export interface BalanceResponse {
  confirmed: number;
  unconfirmed: number;
  synced: boolean;
}

export interface AddressResponse {
  index: number;
  address: string;
}

export interface AddressListResponse {
  addresses: AddressResponse[];
  total: number;
}

export interface ValidateAddressResponse {
  valid: boolean;
}

export interface TransactionResponse {
  txid: string;
  amount: number;
  fee: number;
  confirmations: number;
  time: number;
  address: string;
  category: string;
}

export interface TransactionListResponse {
  transactions: TransactionResponse[];
}

export interface TransactionStatusResponse {
  txid: string;
  confirmations: number;
}

export interface UtxoResponse {
  txid: string;
  vout: number;
  amount: number;
  address: string;
  confirmations: number;
}

export interface UtxoListResponse {
  utxos: UtxoResponse[];
  total: number;
}

export interface FeeTier {
  name: string;
  fee_rate: number;
  estimated_blocks: number;
  estimated_minutes: number;
}

export interface FeeEstimateResponse {
  low: FeeTier;
  medium: FeeTier;
  high: FeeTier;
}

export interface SendResponse {
  txid: string;
  tx_hex: string;
  inputs: number;
  outputs: number;
  total_input: number;
  total_output: number;
  fee: number;
}

export interface TransactionPreview {
  to_address: string;
  amount: number;
  fee: number;
  total_input: number;
  total_output: number;
  inputs: number;
  outputs: number;
  tx_hex: string;
}

export interface BroadcastResponse {
  txid: string;
}

export interface SourceStatusResponse {
  source_type: string;
  url: string;
  connected: boolean;
  block_height: number;
  synced: boolean;
}

export interface SourceResponse {
  current: string;
  available: string[];
  status: SourceStatusResponse | null;
}

export interface ExportWalletResponse {
  kind: "mnemonic" | "wif";
  value: string;
  name: string;
}

// --- Wrappers ---
// Tauri 2 default argument_case is camelCase, so multi-word Rust params
// (e.g. wallet_id) become camelCase keys (walletId) on the JS side.

export const walletList = (): Promise<WalletListResponse> =>
  invoke("wallet_list");

export const walletListAll = (): Promise<WalletListResponse> =>
  invoke("wallet_list_all");

export const walletCreate = (params: {
  name?: string;
  coin?: "prl" | "mdl";
}): Promise<WalletInfoResponse> => invoke("wallet_create", params);

export const walletImport = (params: {
  mnemonic: string;
  name?: string;
  coin?: "prl" | "mdl";
}): Promise<WalletInfoResponse> => invoke("wallet_import", params);

export const walletRescan = (params: {
  walletId: string;
}): Promise<WalletInfoResponse> => invoke("wallet_rescan", params);

export const walletImportKey = (params: {
  privateKey: string;
  name?: string;
  coin?: "prl" | "mdl";
}): Promise<WalletInfoResponse> => invoke("wallet_import_key", params);

export const walletSwitch = (params: {
  walletId: string;
}): Promise<WalletInfoResponse> => invoke("wallet_switch", params);

export const walletDelete = (params: {
  walletId: string;
}): Promise<DeleteWalletResponse> => invoke("wallet_delete", params);

export const walletInfo = (): Promise<WalletInfoResponse> =>
  invoke("wallet_info");

export const walletExport = (walletId: string): Promise<ExportWalletResponse> =>
  invoke("wallet_export", { walletId });

export const addressList = (): Promise<AddressListResponse> =>
  invoke("address_list");

export const addressNew = (params?: {
  count?: number;
}): Promise<AddressResponse> => invoke("address_new", params ?? {});

export const addressValidate = (address: string): Promise<ValidateAddressResponse> =>
  invoke("address_validate", { address });

export const balanceGet = (): Promise<BalanceResponse> =>
  invoke("balance_get");

export const transactionsGet = (params?: {
  count?: number;
  skip?: number;
  coin?: "prl" | "mdl";
}): Promise<TransactionListResponse> =>
  invoke("transactions_get", params ?? {});

export const transactionStatus = (params: {
  txid: string;
  coin: "prl" | "mdl";
}): Promise<TransactionStatusResponse> =>
  invoke("transaction_status", params);

export const utxosGet = (): Promise<UtxoListResponse> =>
  invoke("utxos_get");

export const feeEstimate = (): Promise<FeeEstimateResponse> =>
  invoke("fee_estimate");

export const sendPreview = (params: {
  toAddress: string;
  amount: number;
  fromIndex?: number;
  feeRate?: number;
}): Promise<TransactionPreview> => invoke("send_preview", params);

export const send = (params: {
  toAddress: string;
  amount: number;
  fromIndex?: number;
  feeRate?: number;
}): Promise<SendResponse> => invoke("send", params);

export const broadcast = (params: {
  txHex: string;
}): Promise<BroadcastResponse> => invoke("broadcast", params);

export const sourceGet = (): Promise<SourceResponse> =>
  invoke("source_get");

export const sourceSwitch = (params: {
  sourceType: string;
}): Promise<SourceResponse> => invoke("source_switch", params);

export const coinSwitch = (params: {
  coin: "prl" | "mdl";
}): Promise<string> => invoke("coin_switch", params);
