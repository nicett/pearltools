import { invoke } from "@tauri-apps/api/core";
import type { AutomationConfig } from "@/api/automation";

export interface PoolConfig {
  id: string;
  label: string;
  base_url: string;
  enabled: boolean;
  poll_interval_sec: number;
  default_address: string;
}

export interface SavedAddress {
  label: string;
  address: string;
}

export interface AppConfig {
  wallet: { data_dir: string; saved_addresses: SavedAddress[] };
  blockbook: { mainnet_url: string; testnet_url: string };
  node: { url: string; user: string };
  exchange: {
    safetrade: {
      enabled: boolean;
      rest_url: string;
      ws_url: string;
      default_market: string;
    };
  };
  mining: { pools: PoolConfig[] };
  mdl: { blockbook: { mainnet_url: string; testnet_url: string } };
  automation: AutomationConfig;
  setup_completed: boolean;
}

export const configLoad = (): Promise<AppConfig> => invoke("config_load");
export const configSave = (config: AppConfig): Promise<AppConfig> =>
  invoke("config_save", { config });
export const settingsApply = (params: {
  config: AppConfig;
  safetradeApiKey?: string;
  safetradeApiSecret?: string;
}): Promise<AppConfig> => invoke("settings_apply", params);
export const configReset = (): Promise<AppConfig> => invoke("config_reset");
export const configPath = (): Promise<string> => invoke("config_path");
export const configExists = (): Promise<boolean> => invoke("config_exists");
export const secretSet = (key: string, value: string): Promise<void> =>
  invoke("secret_set", { key, value });
export const secretGet = (key: string): Promise<string | null> =>
  invoke("secret_get", { key });
export const secretDelete = (key: string): Promise<void> =>
  invoke("secret_delete", { key });
