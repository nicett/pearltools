import { invoke } from "@tauri-apps/api/core";

export type AutomationAmountMode =
  | { mode: "all_available" }
  | { mode: "keep_reserve"; reserve_amount: string };

export type AutomationAction =
  | {
      kind: "wallet_transfer";
      wallet_id: string;
      coin: "prl" | "mdl";
      destination: string;
      fee_rate: number;
    }
  | { kind: "market_sell"; market: "prlusdt" | "mdlusdt" }
  | {
      kind: "exchange_withdraw";
      currency: "prl" | "mdl" | "usdt";
      beneficiary_id: number;
      blockchain_key: string;
    };

export interface AutomationPendingOperation {
  operation_type: string;
  remote_id: string;
  submitted_at: string;
  asset?: string | null;
  amount?: string | null;
  fee?: string | null;
  quote_asset?: string | null;
  quote_amount?: string | null;
}

export interface AutomationRuleStats {
  success_count: number;
  asset?: string | null;
  total_amount: string;
  quote_asset?: string | null;
  total_quote_amount: string;
  quote_amount_count: number;
  total_fee: string;
  last_success_at?: string | null;
}

export interface AutomationRule {
  id: string;
  name: string;
  enabled: boolean;
  needs_confirmation: boolean;
  trigger_amount: string;
  amount_mode: AutomationAmountMode;
  max_amount: string;
  amount_precision: number;
  action: AutomationAction;
  pending_operation?: AutomationPendingOperation | null;
  last_error?: string | null;
  stats: AutomationRuleStats;
  updated_at: string;
}

export interface AutomationEvent {
  id: string;
  rule_id: string;
  level:
    | "skipped"
    | "submitted"
    | "pending"
    | "confirmed"
    | "needs_confirmation"
    | "deleted";
  message: string;
  created_at: string;
  remote_id?: string | null;
  operation_type?: string | null;
  asset?: string | null;
  amount?: string | null;
  fee?: string | null;
  quote_asset?: string | null;
  quote_amount?: string | null;
}

export interface AutomationConfig {
  enabled: boolean;
  start_on_launch: boolean;
  keep_running_in_tray: boolean;
  rules: AutomationRule[];
  history: AutomationEvent[];
  check_history: AutomationEvent[];
  last_check_at?: string | null;
}

export const automationGet = (): Promise<AutomationConfig> =>
  invoke("automation_get");
export interface AutomationSettings {
  enabled: boolean;
  start_on_launch: boolean;
  keep_running_in_tray: boolean;
}

export const automationUpdateSettings = (
  settings: AutomationSettings,
): Promise<AutomationConfig> =>
  invoke("automation_update_settings", { settings });
export const automationCreateRule = (
  rule: AutomationRule,
): Promise<AutomationConfig> => invoke("automation_create_rule", { rule });
export const automationUpdateRule = (
  rule: AutomationRule,
): Promise<AutomationConfig> => invoke("automation_update_rule", { rule });
export const automationDeleteRule = (
  ruleId: string,
): Promise<AutomationConfig> => invoke("automation_delete_rule", { ruleId });
export const automationRuleConfirm = (
  ruleId: string,
  enabled: boolean,
): Promise<AutomationConfig> =>
  invoke("automation_rule_confirm", { ruleId, enabled });
export const automationResolvePending = (
  ruleId: string,
  completed: boolean,
): Promise<AutomationConfig> =>
  invoke("automation_resolve_pending", { ruleId, completed });
export const automationPauseAll = (): Promise<AutomationConfig> =>
  invoke("automation_pause_all");
export const automationRunNow = (): Promise<boolean> =>
  invoke("automation_run_now");
