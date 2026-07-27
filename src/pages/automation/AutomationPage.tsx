import { useMemo, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Activity,
  Archive,
  AlertTriangle,
  ArrowLeft,
  CheckCircle2,
  Clock3,
  ListChecks,
  Pause,
  Play,
  Plus,
  Send,
  Workflow,
} from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import {
  automationGet,
  automationCreateRule,
  automationDeleteRule,
  automationPauseAll,
  automationRuleConfirm,
  automationResolvePending,
  automationRunNow,
  automationUpdateRule,
  automationUpdateSettings,
  type AutomationAction,
  type AutomationAmountMode,
  type AutomationConfig,
  type AutomationEvent,
  type AutomationRule,
  type AutomationSettings,
} from "@/api/automation";
import { walletListAll } from "@/api/wallet";
import {
  exchangeBeneficiaries,
  exchangeCurrency,
  exchangeMarket,
} from "@/api/exchange";
import { configLoad } from "@/api/system";
import { cn, errMsg } from "@/lib/utils";

const QUERY_KEY = ["automation"] as const;
type RuleKind = AutomationAction["kind"];

function actionLabel(action: AutomationAction) {
  if (action.kind === "wallet_transfer")
    return `钱包转账 · ${action.coin.toUpperCase()}`;
  if (action.kind === "market_sell")
    return `市价卖出 · ${action.market.toUpperCase()}`;
  return `交易所提现 · ${action.currency.toUpperCase()}`;
}

function ruleStatus(rule: AutomationRule, globalEnabled = true) {
  if (rule.needs_confirmation)
    return {
      label: "需要确认",
      className: "text-warning",
      Icon: AlertTriangle,
    };
  if (rule.pending_operation)
    return { label: "处理中", className: "text-primary", Icon: Clock3 };
  if (!globalEnabled && rule.enabled)
    return { label: "等待全局开启", className: "text-muted", Icon: Pause };
  if (rule.enabled)
    return { label: "运行中", className: "text-success", Icon: Activity };
  return { label: "已暂停", className: "text-muted", Icon: Pause };
}

function amountModeLabel(mode: AutomationAmountMode) {
  return mode.mode === "keep_reserve"
    ? `保留 ${mode.reserve_amount}`
    : "全部可用余额";
}

function precisionLabel(rule: AutomationRule) {
  return rule.action.kind === "wallet_transfer"
    ? `${rule.amount_precision} 位`
    : "交易所自动";
}

export function AutomationPage() {
  const queryClient = useQueryClient();
  const [selectedId, setSelectedId] = useState<string>();
  const [createKind, setCreateKind] = useState<RuleKind>();
  const [editingRule, setEditingRule] = useState<AutomationRule>();
  const [deletingRule, setDeletingRule] = useState<AutomationRule>();
  const [confirmRule, setConfirmRule] = useState<AutomationRule>();
  const [pendingResolution, setPendingResolution] = useState<{
    rule: AutomationRule;
    completed: boolean;
  }>();
  const [archiveOpen, setArchiveOpen] = useState(false);
  const configQuery = useQuery({
    queryKey: QUERY_KEY,
    queryFn: automationGet,
    refetchInterval: 15_000,
  });
  const config = configQuery.data;
  const selected = useMemo(
    () =>
      config?.rules.find((rule) => rule.id === selectedId) ?? config?.rules[0],
    [config, selectedId],
  );
  const archivedEvents = useMemo(() => {
    if (!config) return [];
    const activeIds = new Set(config.rules.map((rule) => rule.id));
    return [...config.history, ...config.check_history].filter(
      (event) => !activeIds.has(event.rule_id),
    );
  }, [config]);
  const updateSettings = useMutation({
    mutationFn: automationUpdateSettings,
    onSuccess: (updated) => {
      queryClient.setQueryData(QUERY_KEY, updated);
      toast.success("自动化设置已保存");
    },
    onError: (error) => toast.error(errMsg(error)),
  });
  const createRule = useMutation({
    mutationFn: automationCreateRule,
    onSuccess: (updated, rule) => {
      queryClient.setQueryData(QUERY_KEY, updated);
      setSelectedId(rule.id);
      setCreateKind(undefined);
      toast.success("规则已创建，确认后才会执行");
    },
    onError: (error) => toast.error(errMsg(error)),
  });
  const updateRule = useMutation({
    mutationFn: automationUpdateRule,
    onSuccess: (updated, rule) => {
      queryClient.setQueryData(QUERY_KEY, updated);
      setSelectedId(rule.id);
      setEditingRule(undefined);
      toast.success("规则已更新，请重新确认启用");
    },
    onError: (error) => toast.error(errMsg(error)),
  });
  const deleteRule = useMutation({
    mutationFn: automationDeleteRule,
    onSuccess: (updated) => {
      queryClient.setQueryData(QUERY_KEY, updated);
      setSelectedId(undefined);
      setDeletingRule(undefined);
      toast.success("规则已删除");
    },
    onError: (error) => toast.error(errMsg(error)),
  });
  const pauseAll = useMutation({
    mutationFn: automationPauseAll,
    onSuccess: (updated) => {
      queryClient.setQueryData(QUERY_KEY, updated);
      toast.success("全部规则已暂停");
    },
    onError: (error) => toast.error(errMsg(error)),
  });
  const runNow = useMutation({
    mutationFn: automationRunNow,
    onSuccess: (executed) => {
      queryClient.invalidateQueries({ queryKey: QUERY_KEY });
      if (executed) toast.success("自动化检查已完成");
      else toast.error("已有自动化操作正在运行，本次检查未执行");
    },
    onError: (error) => toast.error(errMsg(error)),
  });
  const confirm = useMutation({
    mutationFn: ({ id, enabled }: { id: string; enabled: boolean }) =>
      automationRuleConfirm(id, enabled),
    onSuccess: (updated) => {
      queryClient.setQueryData(QUERY_KEY, updated);
      setConfirmRule(undefined);
      toast.success("规则状态已更新");
    },
    onError: (error) => toast.error(errMsg(error)),
  });
  const resolvePending = useMutation({
    mutationFn: ({ id, completed }: { id: string; completed: boolean }) =>
      automationResolvePending(id, completed),
    onSuccess: (updated) => {
      queryClient.setQueryData(QUERY_KEY, updated);
      setPendingResolution(undefined);
      toast.success("待确认操作已按人工核实结果处理");
    },
    onError: (error) => toast.error(errMsg(error)),
  });

  if (!config || configQuery.isLoading) {
    return (
      <div className="flex h-full items-center justify-center text-xs text-muted">
        加载自动化规则…
      </div>
    );
  }

  const updateConfig = (patch: Partial<AutomationSettings>) =>
    updateSettings.mutate({
      enabled: config.enabled,
      start_on_launch: config.start_on_launch,
      keep_running_in_tray: config.keep_running_in_tray,
      ...patch,
    });
  const activeCount = config.enabled
    ? config.rules.filter((rule) => rule.enabled && !rule.needs_confirmation)
        .length
    : 0;
  const pauseRule = (rule: AutomationRule) =>
    confirm.mutate({ id: rule.id, enabled: false });
  const addRule = (rule: AutomationRule) => createRule.mutate(rule);

  return (
    <div className="flex h-full flex-col overflow-hidden bg-background">
      <header className="flex shrink-0 flex-wrap items-center justify-between gap-3 border-b border-border bg-surface px-4 py-2">
        <div className="flex items-center gap-3">
          <Workflow className="size-4 text-primary" />
          <div>
            <div className="text-[10px] font-semibold tracking-wider text-muted uppercase">
              AUTOMATION
            </div>
            <div className="text-xs">
              自动化规则{" "}
              <span className="text-muted">/ {activeCount} 运行中</span>
            </div>
          </div>
          <Badge
            variant="outline"
            className={
              config.enabled ? "border-primary text-primary" : "text-muted"
            }
          >
            {config.enabled ? "引擎已开启" : "引擎已暂停"}
          </Badge>
        </div>
        <div className="flex flex-wrap items-center gap-3 text-[10px] text-muted">
          <label className="flex items-center gap-2">
            总开关{" "}
            <Switch
              checked={config.enabled}
              onCheckedChange={(enabled) => updateConfig({ enabled })}
            />
          </label>
          <label className="hidden items-center gap-2 md:flex">
            启动自动开启{" "}
            <Switch
              checked={config.start_on_launch}
              onCheckedChange={(start_on_launch) =>
                updateConfig({ start_on_launch })
              }
            />
          </label>
          <label className="hidden items-center gap-2 md:flex">
            托盘后台运行{" "}
            <Switch
              checked={config.keep_running_in_tray}
              onCheckedChange={(keep_running_in_tray) =>
                updateConfig({ keep_running_in_tray })
              }
            />
          </label>
          <Button
            size="xs"
            variant="outline"
            disabled={runNow.isPending}
            onClick={() => runNow.mutate()}
          >
            <Activity />
            {runNow.isPending ? "检查中…" : "立即检查"}
          </Button>
          <Button
            size="xs"
            variant="destructive"
            disabled={!config.enabled}
            onClick={() => pauseAll.mutate()}
          >
            <Pause />
            暂停全部
          </Button>
        </div>
      </header>
      <div className="flex shrink-0 items-center justify-between border-b border-border px-4 py-1.5 text-[10px] text-muted">
        <span>检查频率：每分钟 · 写操作不会自动重试</span>
        <span>
          最近检查：
          {config.last_check_at
            ? new Date(config.last_check_at).toLocaleString()
            : "尚未执行"}
        </span>
      </div>

      <main className="grid min-h-0 flex-1 grid-cols-1 lg:grid-cols-[340px_minmax(0,1fr)]">
        <section
          className={cn(
            "min-h-0 border-r border-border lg:block lg:overflow-y-auto",
            selectedId ? "hidden" : "block",
          )}
        >
          <div className="flex items-center justify-between border-b border-border p-3">
            <span className="text-[10px] font-semibold tracking-wider text-muted uppercase">
              RULES
            </span>
            <div className="flex flex-wrap justify-end gap-1">
              <Button
                size="xs"
                variant="outline"
                disabled={archivedEvents.length === 0}
                onClick={() => setArchiveOpen(true)}
              >
                <Archive />
                审计归档{archivedEvents.length > 0 ? ` ${archivedEvents.length}` : ""}
              </Button>
              <Button
                size="xs"
                onClick={() => setCreateKind("wallet_transfer")}
              >
                <Plus />
                转账规则
              </Button>
              <Button size="xs" onClick={() => setCreateKind("market_sell")}>
                <Plus />
                卖出规则
              </Button>
              <Button
                size="xs"
                onClick={() => setCreateKind("exchange_withdraw")}
              >
                <Plus />
                提现规则
              </Button>
            </div>
          </div>
          <div className="space-y-2 p-3">
            {config.rules.length === 0 ? (
              <Card>
                <CardContent className="py-8 text-center text-xs text-muted">
                  暂无规则。创建后仍需确认启用。
                </CardContent>
              </Card>
            ) : (
              config.rules.map((rule) => {
                const status = ruleStatus(rule, config.enabled);
                return (
                  <button
                    key={rule.id}
                    onClick={() => setSelectedId(rule.id)}
                    className={cn(
                      "w-full border p-3 text-left transition-colors hover:bg-muted/30",
                      selected?.id === rule.id
                        ? "border-primary bg-primary/5"
                        : "border-border",
                    )}
                  >
                    <div className="flex items-start justify-between gap-2">
                      <div className="min-w-0">
                        <div className="truncate text-xs font-semibold">
                          {rule.name}
                        </div>
                        <div className="mt-1 truncate text-[10px] text-muted">
                          {actionLabel(rule.action)}
                        </div>
                      </div>
                      <span
                        className={cn(
                          "flex shrink-0 items-center gap-1 text-[10px]",
                          status.className,
                        )}
                      >
                        <status.Icon className="size-3" />
                        {status.label}
                      </span>
                    </div>
                    <div className="mt-3 grid grid-cols-4 gap-1 text-[9px] text-muted">
                      <span>
                        触发
                        <br />
                        <b className="text-foreground">{rule.trigger_amount}</b>
                      </span>
                      <span>
                        策略
                        <br />
                        <b className="text-foreground">
                          {amountModeLabel(rule.amount_mode)}
                        </b>
                      </span>
                      <span>
                        单次上限
                        <br />
                        <b className="text-foreground">{rule.max_amount}</b>
                      </span>
                      <span>
                        精度
                        <br />
                        <b className="text-foreground">
                          {precisionLabel(rule)}
                        </b>
                      </span>
                    </div>
                  </button>
                );
              })
            )}
          </div>
        </section>
        <section
          className={cn(
            "min-h-0 overflow-y-auto lg:block",
            selectedId ? "block" : "hidden",
          )}
        >
          {selected ? (
            <RuleDetail
              rule={selected}
              globalEnabled={config.enabled}
              events={config.history.filter(
                (event) =>
                  event.rule_id === selected.id &&
                  !["skipped", "pending"].includes(event.level),
              )}
              checkEvents={[
                ...config.history.filter(
                  (event) =>
                    event.rule_id === selected.id &&
                    ["skipped", "pending"].includes(event.level),
                ),
                ...config.check_history.filter(
                  (event) => event.rule_id === selected.id,
                ),
              ]}
              onBack={() => setSelectedId(undefined)}
              onConfirm={() => setConfirmRule(selected)}
              onResolve={(completed) =>
                setPendingResolution({ rule: selected, completed })
              }
              onPause={() => pauseRule(selected)}
              onEdit={() => setEditingRule(selected)}
              onDelete={() => setDeletingRule(selected)}
            />
          ) : (
            <EmptyDetail />
          )}
        </section>
      </main>
      {createKind && (
        <CreateRuleDialog
          key={createKind}
          kind={createKind}
          open
          onOpenChange={(open) => !open && setCreateKind(undefined)}
          onCreate={addRule}
        />
      )}
      {editingRule && (
        <CreateRuleDialog
          key={editingRule.id}
          kind={editingRule.action.kind}
          initialRule={editingRule}
          open
          onOpenChange={(open) => !open && setEditingRule(undefined)}
          onCreate={(rule) => updateRule.mutate(rule)}
        />
      )}
      <Dialog open={archiveOpen} onOpenChange={setArchiveOpen}>
        <DialogContent className="flex max-h-[calc(100vh-2rem)] max-w-4xl flex-col overflow-hidden p-0">
          <DialogHeader className="shrink-0 border-b border-border p-6 pr-12">
            <DialogTitle>已删除规则审计归档</DialogTitle>
            <DialogDescription>
              已删除规则的资金执行与检查记录仍会保留；为控制配置文件大小，仅保留最近的归档记录。
            </DialogDescription>
          </DialogHeader>
          <div className="min-h-0 flex-1 overflow-auto p-4">
            <EventTable
              events={archivedEvents}
              emptyMessage="暂无已删除规则的审计记录"
              showRuleId
            />
          </div>
        </DialogContent>
      </Dialog>
      <AlertDialog
        open={!!confirmRule}
        onOpenChange={(open) => !open && setConfirmRule(undefined)}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>确认启用真实资金规则</AlertDialogTitle>
            <AlertDialogDescription>
              {confirmRule && (
                <>
                  规则「{confirmRule.name}」将在余额满足{" "}
                  <b>{confirmRule.trigger_amount}</b> 时执行，
                  {amountModeLabel(confirmRule.amount_mode)}，单次最多{" "}
                  <b>{confirmRule.max_amount}</b>
                  ，执行精度 <b>{precisionLabel(confirmRule)}</b>
                  。网络超时或结果不确定时会自动暂停，绝不自动重试。
                  {confirmRule.pending_operation?.remote_id && (
                    <span className="mt-3 block text-warning">
                      此规则已有远端 ID。确认后只会继续查询原操作状态，不会清除记录或创建新操作。
                    </span>
                  )}
                </>
              )}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>取消</AlertDialogCancel>
            <AlertDialogAction
              onClick={() =>
                confirmRule &&
                confirm.mutate({ id: confirmRule.id, enabled: true })
              }
            >
              <Play />
              确认并启用
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
      <AlertDialog
        open={!!pendingResolution}
        onOpenChange={(open) => !open && setPendingResolution(undefined)}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>确认远端核实结果</AlertDialogTitle>
            <AlertDialogDescription>
              {pendingResolution?.completed
                ? "你确认已在区块链或 SafeTrade 看到该操作成功。系统将清除阻塞状态，但因缺少完整远端数据，不会把本次人工结果计入自动统计。"
                : "你确认该操作没有成功、没有处理中且之后也不会成功。系统将清除阻塞状态；规则仍保持暂停，需要再次确认启用后才会提交新操作。"}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>取消</AlertDialogCancel>
            <AlertDialogAction
              onClick={() =>
                pendingResolution &&
                resolvePending.mutate({
                  id: pendingResolution.rule.id,
                  completed: pendingResolution.completed,
                })
              }
            >
              确认核实结果
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
      <AlertDialog
        open={!!deletingRule}
        onOpenChange={(open) => !open && setDeletingRule(undefined)}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>删除自动化规则</AlertDialogTitle>
            <AlertDialogDescription>
              {deletingRule && (
                <>
                  将删除规则“{deletingRule.name}
                  ”。此操作不会撤销；历史记录将继续保留。
                </>
              )}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>取消</AlertDialogCancel>
            <AlertDialogAction
              className="bg-destructive text-destructive-foreground hover:bg-destructive/90"
              onClick={() => deletingRule && deleteRule.mutate(deletingRule.id)}
            >
              删除规则
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}

function EmptyDetail() {
  return (
    <div className="flex h-full items-center justify-center text-xs text-muted">
      从左侧选择或创建一条规则
    </div>
  );
}

function RuleDetail({
  rule,
  globalEnabled,
  events,
  checkEvents,
  onBack,
  onConfirm,
  onResolve,
  onPause,
  onEdit,
  onDelete,
}: {
  rule: AutomationRule;
  globalEnabled: boolean;
  events: AutomationConfig["history"];
  checkEvents: AutomationConfig["check_history"];
  onBack: () => void;
  onConfirm: () => void;
  onResolve: (completed: boolean) => void;
  onPause: () => void;
  onEdit: () => void;
  onDelete: () => void;
}) {
  const [checkLogOpen, setCheckLogOpen] = useState(false);
  const status = ruleStatus(rule, globalEnabled);
  const stats = rule.stats;
  const asset = stats.asset ?? actionAsset(rule.action);
  const quoteAsset = stats.quote_asset ?? actionQuoteAsset(rule.action);
  const quoteStatsIncomplete =
    rule.action.kind === "market_sell" &&
    stats.quote_amount_count < stats.success_count;
  return (
    <div className="p-4">
      <Button
        size="xs"
        variant="ghost"
        className="mb-3 lg:hidden"
        onClick={onBack}
      >
        <ArrowLeft />
        返回规则列表
      </Button>
      <div className="flex items-start justify-between border-b border-border pb-4">
        <div>
          <div className="text-[10px] font-semibold tracking-wider text-muted uppercase">
            RULE DETAIL
          </div>
          <h1 className="mt-1 text-lg font-semibold">{rule.name}</h1>
          <p className="mt-1 text-xs text-muted">{actionLabel(rule.action)}</p>
        </div>
        <Badge variant="outline" className={status.className}>
          <status.Icon className="size-3" />
          {status.label}
        </Badge>
      </div>
      <div className="grid gap-3 py-4 sm:grid-cols-4">
        <Metric label="触发阈值" value={rule.trigger_amount} />
        <Metric label="执行策略" value={amountModeLabel(rule.amount_mode)} />
        <Metric label="单次最大额" value={rule.max_amount} />
        <Metric label="执行精度" value={precisionLabel(rule)} />
      </div>
      <div className="border-t border-border pt-4">
        <div className="mb-3 flex flex-wrap items-end justify-between gap-2">
          <div>
            <div className="text-[10px] font-semibold tracking-wider text-muted uppercase">
              SUCCESS STATISTICS / 成功统计
            </div>
            <p className="mt-1 text-[10px] text-muted">
              仅在远端明确成功后累计，新统计不会从旧文本日志推算。
            </p>
          </div>
          {stats.last_success_at && (
            <span className="text-[10px] text-muted">
              最近成功：{new Date(stats.last_success_at).toLocaleString()}
            </span>
          )}
        </div>
        <div className="grid gap-3 sm:grid-cols-3">
          {rule.action.kind === "wallet_transfer" && (
            <>
              <Metric label="成功转账次数" value={`${stats.success_count} 次`} />
              <Metric
                label="累计转账金额"
                value={`${stats.total_amount} ${asset}`}
              />
              <Metric
                label="累计矿工费"
                value={`${stats.total_fee} ${asset}`}
              />
            </>
          )}
          {rule.action.kind === "market_sell" && (
            <>
              <Metric label="成功卖出次数" value={`${stats.success_count} 次`} />
              <Metric
                label="累计成交数量"
                value={`${stats.total_amount} ${asset}`}
              />
              <Metric
                label="累计成交金额"
                value={`${stats.total_quote_amount} ${quoteAsset}`}
                note={
                  quoteStatsIncomplete
                    ? `已取得 ${stats.quote_amount_count}/${stats.success_count} 笔实际成交额；其余订单交易所未返回成交总额或实际均价。`
                    : undefined
                }
              />
            </>
          )}
          {rule.action.kind === "exchange_withdraw" && (
            <>
              <Metric label="成功提现次数" value={`${stats.success_count} 次`} />
              <Metric
                label="累计提现金额"
                value={`${stats.total_amount} ${asset}`}
              />
              <Metric
                label="累计手续费"
                value={`${stats.total_fee} ${asset}`}
              />
            </>
          )}
        </div>
      </div>
      {rule.last_error && (
        <Card className="border-warning">
          <CardContent className="flex gap-2 py-3 text-xs text-warning">
            <AlertTriangle className="size-4 shrink-0" />
            {rule.last_error}
          </CardContent>
        </Card>
      )}
      {rule.pending_operation && (
        <Card className="mt-3 border-primary">
          <CardContent className="py-3 text-xs text-primary">
            {rule.pending_operation.remote_id
              ? `正在等待远端确认：${rule.pending_operation.operation_type} #${rule.pending_operation.remote_id}`
              : "上一笔写操作已开始但没有取得远端 ID；规则已阻止再次提交，请核实区块链或交易所结果。"}
          </CardContent>
        </Card>
      )}
      <div className="mt-4 flex gap-2">
        {rule.needs_confirmation || !rule.enabled ? (
          rule.pending_operation && rule.last_error ? (
            <>
              {rule.pending_operation.remote_id && (
                <Button size="sm" onClick={onConfirm}>
                  <Play />
                  继续查询原操作
                </Button>
              )}
              <Button size="sm" variant="outline" onClick={() => onResolve(true)}>
                远端已成功
              </Button>
              <Button
                size="sm"
                variant="destructive"
                onClick={() => onResolve(false)}
              >
                远端未成功
              </Button>
            </>
          ) : (
            <Button size="sm" onClick={onConfirm}>
              <Play />
              确认启用
            </Button>
          )
        ) : (
          <>
            <Button size="sm" variant="outline" disabled>
              <CheckCircle2 />
              规则已启用
            </Button>
            <Button size="sm" variant="outline" onClick={onPause}>
              <Pause />
              暂停规则
            </Button>
          </>
        )}
        <Button
          size="sm"
          variant="outline"
          disabled={!!rule.pending_operation}
          title={
            rule.pending_operation ? "待处理操作完成前不可修改" : undefined
          }
          onClick={onEdit}
        >
          编辑规则
        </Button>
        <Button
          size="sm"
          variant="destructive"
          disabled={!!rule.pending_operation}
          title={
            rule.pending_operation ? "待处理操作完成前不可删除" : undefined
          }
          onClick={onDelete}
        >
          删除
        </Button>
      </div>
      <div className="mt-6 border-t border-border pt-3">
        <div className="mb-2 flex items-center justify-between gap-3">
          <div>
            <div className="text-[10px] font-semibold tracking-wider text-muted uppercase">
              EXECUTION HISTORY / 执行日志
            </div>
            <p className="mt-1 text-[10px] text-muted">
              仅显示真实提交、成功确认和需要人工处理的记录。
            </p>
          </div>
          <Button
            size="xs"
            variant="outline"
            onClick={() => setCheckLogOpen(true)}
          >
            <ListChecks />
            查看检查日志{checkEvents.length > 0 ? ` (${checkEvents.length})` : ""}
          </Button>
        </div>
        <EventTable events={events} emptyMessage="暂无执行记录" />
      </div>
      <Dialog open={checkLogOpen} onOpenChange={setCheckLogOpen}>
        <DialogContent className="flex max-h-[calc(100vh-2rem)] max-w-3xl flex-col overflow-hidden p-0">
          <DialogHeader className="shrink-0 border-b border-border p-6 pr-12">
            <DialogTitle>检查日志 · {rule.name}</DialogTitle>
            <DialogDescription>
              用于确认定时器持续运行，包含未达阈值、余额不足和等待远端确认等检查结果；最多保留最近 200 条。
            </DialogDescription>
          </DialogHeader>
          <div className="min-h-0 flex-1 overflow-auto p-4">
            <EventTable events={checkEvents} emptyMessage="暂无检查记录" />
          </div>
        </DialogContent>
      </Dialog>
    </div>
  );
}

function actionAsset(action: AutomationAction) {
  if (action.kind === "wallet_transfer") return action.coin.toUpperCase();
  if (action.kind === "market_sell")
    return action.market.replace("usdt", "").toUpperCase();
  return action.currency.toUpperCase();
}

function actionQuoteAsset(action: AutomationAction) {
  return action.kind === "market_sell" ? "USDT" : "";
}

function eventLevelLabel(level: AutomationEvent["level"]) {
  if (level === "submitted") return "已提交";
  if (level === "confirmed") return "已完成";
  if (level === "needs_confirmation") return "需人工确认";
  if (level === "pending") return "等待确认";
  if (level === "deleted") return "已删除";
  return "未执行";
}

function EventTable({
  events,
  emptyMessage,
  showRuleId = false,
}: {
  events: AutomationEvent[];
  emptyMessage: string;
  showRuleId?: boolean;
}) {
  return (
    <Table>
      <TableHeader>
        <TableRow>
          <TableHead>时间</TableHead>
          <TableHead>状态</TableHead>
          <TableHead>详情</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {events.length === 0 ? (
          <TableRow>
            <TableCell colSpan={3} className="text-center text-xs text-muted">
              {emptyMessage}
            </TableCell>
          </TableRow>
        ) : (
          events
            .slice()
            .sort(
              (left, right) =>
                new Date(right.created_at).getTime() -
                new Date(left.created_at).getTime(),
            )
            .map((event) => (
              <TableRow key={event.id}>
                <TableCell className="whitespace-nowrap text-[10px] text-muted">
                  {new Date(event.created_at).toLocaleString()}
                </TableCell>
                <TableCell>
                  <Badge
                    variant="outline"
                    className={
                      event.level === "confirmed"
                        ? "text-success"
                        : event.level === "needs_confirmation"
                          ? "text-warning"
                          : event.level === "submitted"
                            ? "text-primary"
                            : "text-muted"
                    }
                  >
                    {eventLevelLabel(event.level)}
                  </Badge>
                </TableCell>
                <TableCell className="max-w-[420px] whitespace-normal text-xs">
                  {showRuleId && (
                    <div className="mb-1 font-mono text-[10px] text-muted">
                      规则 {event.rule_id}
                    </div>
                  )}
                  <div>{event.message}</div>
                  {(event.amount || event.fee || event.quote_amount) && (
                    <div className="mt-1 flex flex-wrap gap-x-3 gap-y-1 font-mono text-[10px] text-muted">
                      {event.amount && (
                        <span>
                          数量 {event.amount} {event.asset}
                        </span>
                      )}
                      {event.quote_amount && (
                        <span>
                          成交额 {event.quote_amount} {event.quote_asset}
                        </span>
                      )}
                      {event.fee && (
                        <span>
                          手续费 {event.fee} {event.asset}
                        </span>
                      )}
                    </div>
                  )}
                  {event.remote_id && (
                    <div className="mt-1 font-mono text-[10px] text-muted">
                      远端 ID #{event.remote_id}
                    </div>
                  )}
                </TableCell>
              </TableRow>
            ))
        )}
      </TableBody>
    </Table>
  );
}

function Metric({
  label,
  value,
  note,
}: {
  label: string;
  value: React.ReactNode;
  note?: string;
}) {
  return (
    <Card>
      <CardHeader className="pb-0">
        <CardTitle>{label}</CardTitle>
      </CardHeader>
      <CardContent className="pt-1 text-sm font-semibold tabular-nums">
        {value}
        {note && (
          <p className="mt-1 text-[10px] font-normal leading-relaxed text-warning">
            {note}
          </p>
        )}
      </CardContent>
    </Card>
  );
}
function Field({
  label,
  children,
}: {
  label: string;
  children: React.ReactNode;
}) {
  return (
    <div className="min-w-0 space-y-1">
      <Label className="text-[10px] uppercase tracking-wider text-muted">
        {label}
      </Label>
      {children}
    </div>
  );
}

function CreateRuleDialog({
  kind,
  initialRule,
  open,
  onOpenChange,
  onCreate,
}: {
  kind: RuleKind;
  initialRule?: AutomationRule;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onCreate: (rule: AutomationRule) => void;
}) {
  const wallets = useQuery({
    queryKey: ["wallet", "all"],
    queryFn: walletListAll,
    enabled: open && kind === "wallet_transfer",
  });
  const systemConfig = useQuery({
    queryKey: ["system", "config"],
    queryFn: configLoad,
    enabled: open && kind === "wallet_transfer",
  });
  const initialAction = initialRule?.action;
  const initialReserve =
    initialRule?.amount_mode.mode === "keep_reserve"
      ? initialRule.amount_mode.reserve_amount
      : "0";
  const [name, setName] = useState(initialRule?.name ?? "");
  const [trigger, setTrigger] = useState(initialRule?.trigger_amount ?? "");
  const [max, setMax] = useState(initialRule?.max_amount ?? "");
  const [amountPrecision, setAmountPrecision] = useState(
    initialRule?.amount_precision ?? 8,
  );
  const [keepReserve, setKeepReserve] = useState(
    initialRule?.amount_mode.mode === "keep_reserve",
  );
  const [reserve, setReserve] = useState(initialReserve);
  const [walletId, setWalletId] = useState(
    initialAction?.kind === "wallet_transfer" ? initialAction.wallet_id : "",
  );
  const [destination, setDestination] = useState(
    initialAction?.kind === "wallet_transfer" ? initialAction.destination : "",
  );
  const [market, setMarket] = useState<"prlusdt" | "mdlusdt">(
    initialAction?.kind === "market_sell" ? initialAction.market : "prlusdt",
  );
  const [currency, setCurrency] = useState<"prl" | "mdl" | "usdt">(
    initialAction?.kind === "exchange_withdraw"
      ? initialAction.currency
      : "prl",
  );
  const [beneficiaryId, setBeneficiaryId] = useState(
    initialAction?.kind === "exchange_withdraw"
      ? String(initialAction.beneficiary_id)
      : "",
  );
  const selectedWallet = wallets.data?.wallets.find(
    (item) => item.id === walletId,
  );
  const selectedCoin = selectedWallet?.coin ?? "prl";
  const savedDestinations = (
    systemConfig.data?.wallet.saved_addresses ?? []
  ).filter((item) => item.address.toLowerCase().startsWith(`${selectedCoin}1`));
  const beneficiaries = useQuery({
    queryKey: ["exchange", "beneficiaries", currency],
    queryFn: () =>
      exchangeBeneficiaries({ currencyId: currency, stateFilter: "active" }),
    enabled: open && kind === "exchange_withdraw",
  });
  const selectedBeneficiary = beneficiaries.data?.find(
    (item) => item.id === Number(beneficiaryId),
  );
  const selectedBlockchainKey = selectedBeneficiary?.blockchain_key;
  const marketInfo = useQuery({
    queryKey: ["exchange", "market", market],
    queryFn: () => exchangeMarket(market),
    enabled: open && kind === "market_sell",
  });
  const currencyInfo = useQuery({
    queryKey: ["exchange", "currency", currency, selectedBlockchainKey],
    queryFn: () => exchangeCurrency(currency, selectedBlockchainKey),
    enabled:
      open &&
      kind === "exchange_withdraw" &&
      selectedBlockchainKey !== undefined,
  });
  const exchangePrecision =
    kind === "market_sell"
      ? marketInfo.data?.amount_precision
      : currencyInfo.data?.withdraw_fee != null &&
          currencyInfo.data?.min_withdraw_amount != null &&
          currencyInfo.data.withdrawal_enabled === true &&
          currencyInfo.data.blockchain_key === selectedBlockchainKey &&
          currencyInfo.data.withdraw_fee_ratio != null &&
          Number(currencyInfo.data.withdraw_fee_ratio) === 0
        ? currencyInfo.data.precision
        : undefined;
  const statsWillReset = Boolean(
    initialAction &&
      (initialAction.kind !== kind ||
        (initialAction.kind === "wallet_transfer" &&
          (initialAction.wallet_id !== walletId ||
            initialAction.coin !== selectedCoin)) ||
        (initialAction.kind === "market_sell" &&
          initialAction.market !== market) ||
        (initialAction.kind === "exchange_withdraw" &&
          (initialAction.currency !== currency ||
            initialAction.beneficiary_id !== Number(beneficiaryId)))),
  );
  const submit = () => {
    if (!trigger || !max) return toast.error("请填写触发阈值和单次最大执行额");
    if (
      kind === "wallet_transfer" &&
      (!Number.isInteger(amountPrecision) ||
        amountPrecision < 0 ||
        amountPrecision > 8)
    )
      return toast.error("执行精度必须是 0 到 8 之间的整数");
    if (kind === "exchange_withdraw") {
      if (!selectedBeneficiary?.blockchain_key)
        return toast.error("请选择有效的 SafeTrade 白名单地址");
      if (currencyInfo.isPending)
        return toast.error("正在获取 SafeTrade 所选网络的提现要求，请稍后重试");
      if (currencyInfo.isError || !currencyInfo.data)
        return toast.error("无法获取 SafeTrade 所选网络的提现要求");
      if (currencyInfo.data.id !== currency)
        return toast.error("SafeTrade 返回的提现币种元数据不匹配");
      if (currencyInfo.data.blockchain_key !== selectedBlockchainKey)
        return toast.error("SafeTrade 返回的提现网络元数据与白名单不匹配");
      if (currencyInfo.data.withdrawal_enabled !== true)
        return toast.error("SafeTrade 当前未启用该币种在所选网络上的提现");
      if (currencyInfo.data.withdraw_fee_ratio == null)
        return toast.error("SafeTrade 所选网络没有返回提现手续费率");
      const withdrawFeeRatio = Number(currencyInfo.data.withdraw_fee_ratio);
      if (!Number.isFinite(withdrawFeeRatio) || withdrawFeeRatio !== 0)
        return toast.error(
          "SafeTrade 所选网络使用比例提现手续费，当前自动提现不支持",
        );
      if (
        currencyInfo.data.withdraw_fee == null ||
        currencyInfo.data.min_withdraw_amount == null ||
        !Number.isInteger(currencyInfo.data.precision) ||
        currencyInfo.data.precision < 0 ||
        currencyInfo.data.precision > 8
      )
        return toast.error("SafeTrade 所选网络的提现元数据不完整或无效");
    }
    if (kind === "market_sell" && exchangePrecision === undefined)
      return toast.error("正在获取交易所精度要求，请稍后重试");
    const wallet = wallets.data?.wallets.find((item) => item.id === walletId);
    let action: AutomationAction;
    if (kind === "wallet_transfer") {
      if (!wallet || !destination.trim())
        return toast.error("请选择钱包并填写目标地址");
      action = {
        kind,
        wallet_id: walletId,
        coin: wallet.coin,
        destination: destination.trim(),
        fee_rate: 2,
      };
    } else if (kind === "market_sell") action = { kind, market };
    else {
      const beneficiary = selectedBeneficiary;
      if (!beneficiary?.blockchain_key)
        return toast.error("请选择有效的 SafeTrade 白名单地址");
      action = {
        kind,
        currency,
        beneficiary_id: beneficiary.id,
        blockchain_key: beneficiary.blockchain_key,
      };
    }
    onCreate({
      id: initialRule?.id ?? crypto.randomUUID(),
      name: name.trim() || actionLabel(action),
      enabled: false,
      needs_confirmation: true,
      trigger_amount: trigger,
      amount_mode: keepReserve
        ? { mode: "keep_reserve", reserve_amount: reserve }
        : { mode: "all_available" },
      max_amount: max,
      amount_precision:
        kind === "wallet_transfer" ? amountPrecision : exchangePrecision!,
      action,
      pending_operation: null,
      last_error: null,
      stats: initialRule?.stats ?? {
        success_count: 0,
        asset: null,
        total_amount: "0",
        quote_asset: null,
        total_quote_amount: "0",
        quote_amount_count: 0,
        total_fee: "0",
        last_success_at: null,
      },
      updated_at: new Date().toISOString(),
    });
  };
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="flex max-h-[calc(100vh-2rem)] max-w-xl flex-col gap-0 overflow-hidden p-0">
        <DialogHeader className="shrink-0 border-b border-border p-6 pr-12">
          <DialogTitle>
            {kind === "wallet_transfer"
              ? initialRule
                ? "编辑转账规则"
                : "新建转账规则"
              : kind === "market_sell"
                ? initialRule
                  ? "编辑卖出规则"
                  : "新建卖出规则"
                : initialRule
                  ? "编辑提现规则"
                  : "新建提现规则"}
          </DialogTitle>
          <DialogDescription>
            {initialRule
              ? "保存修改后，规则会暂停，必须再次确认才会执行。"
              : "此窗口仅创建一条规则。请设置触发条件与本规则的专属参数。"}
          </DialogDescription>
        </DialogHeader>
        <div className="min-h-0 min-w-0 flex-1 overflow-y-auto px-6 py-4">
          {initialRule && (
            <Card
              className={cn(
                "mb-4",
                statsWillReset ? "border-warning" : "border-border",
              )}
            >
              <CardContent
                className={cn(
                  "py-3 text-xs",
                  statsWillReset ? "text-warning" : "text-muted",
                )}
              >
                {statsWillReset
                  ? "当前修改会变更规则统计对象。保存后成功统计将归零，既有执行日志仍会保留。"
                  : "修改钱包或币种、交易市场、提现币种或受益人会重置成功统计；仅修改阈值、策略或单次上限会保留统计。"}
              </CardContent>
            </Card>
          )}
          <div className="border-y border-border py-3">
            <div className="mb-3 text-[10px] font-semibold tracking-wider text-muted uppercase">
              EXECUTION CONDITIONS / 通用执行条件
            </div>
            <div className="grid min-w-0 gap-3 sm:grid-cols-2">
              <Field label="规则名称（可选）">
                <Input
                  value={name}
                  onChange={(event) => setName(event.target.value)}
                  placeholder="留空则按规则类型自动命名"
                />
              </Field>
              <Field label="触发阈值">
                <Input
                  type="number"
                  min="0"
                  value={trigger}
                  onChange={(event) => setTrigger(event.target.value)}
                  placeholder="例如：100"
                />
              </Field>
              <Field label="单次最大执行额">
                <Input
                  type="number"
                  min="0"
                  value={max}
                  onChange={(event) => setMax(event.target.value)}
                  placeholder="必填，例如：50"
                />
              </Field>
              {kind === "wallet_transfer" && (
                <Field label="执行金额精度（小数位）">
                  <Input
                    type="number"
                    min="0"
                    max="8"
                    step="1"
                    value={amountPrecision}
                    onChange={(event) =>
                      setAmountPrecision(Number(event.target.value))
                    }
                  />
                  <p className="text-[10px] text-muted">
                    最终金额只截断、不四舍五入。钱包最高支持 8 位小数。
                  </p>
                </Field>
              )}
              <Field label="金额策略">
                <Select
                  value={keepReserve ? "keep" : "all"}
                  onValueChange={(value) => setKeepReserve(value === "keep")}
                >
                  <SelectTrigger className="w-full">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="all">全部可用余额</SelectItem>
                    <SelectItem value="keep">保留余额后执行</SelectItem>
                  </SelectContent>
                </Select>
              </Field>
              {keepReserve && (
                <Field label="保留余额">
                  <Input
                    type="number"
                    min="0"
                    value={reserve}
                    onChange={(event) => setReserve(event.target.value)}
                  />
                </Field>
              )}
            </div>
          </div>
          {kind === "wallet_transfer" && (
            <div className="space-y-3 pt-4">
              <SectionTitle
                title="WALLET TRANSFER / 钱包转账参数"
                description="从指定钱包转至已验证的同币种地址。"
              />
              <Field label="钱包">
                <Select
                  value={walletId}
                  onValueChange={(value) => {
                    setWalletId(value);
                    setDestination("");
                  }}
                >
                  <SelectTrigger className="w-full">
                    <SelectValue placeholder="选择钱包" />
                  </SelectTrigger>
                  <SelectContent className="w-[var(--radix-select-trigger-width)] max-w-[calc(100vw-3rem)]">
                    {(wallets.data?.wallets ?? []).map((wallet) => (
                      <SelectItem key={wallet.id} value={wallet.id}>
                        <span
                          className="block truncate"
                          title={wallet.first_address}
                        >
                          {wallet.name} · {wallet.first_address}
                        </span>
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </Field>
              {wallets.isError && (
                <p className="text-xs text-warning">
                  无法读取钱包列表。请检查钱包配置后重试。
                </p>
              )}
              {!wallets.isLoading &&
                !wallets.isError &&
                (wallets.data?.wallets.length ?? 0) === 0 && (
                  <p className="text-xs text-warning">
                    尚未创建钱包。请先在钱包页面创建或导入 PRL／MDL 钱包。
                  </p>
                )}
              <Field label="目标地址（常用地址标签）">
                <Select
                  value={destination}
                  onValueChange={setDestination}
                  disabled={!selectedWallet || savedDestinations.length === 0}
                >
                  <SelectTrigger className="w-full">
                    <SelectValue
                      placeholder={
                        !selectedWallet
                          ? "请先选择钱包"
                          : savedDestinations.length === 0
                            ? "该币种没有已保存地址"
                            : "选择常用地址标签"
                      }
                    />
                  </SelectTrigger>
                  <SelectContent className="w-[var(--radix-select-trigger-width)] max-w-[calc(100vw-3rem)]">
                    {savedDestinations.map((item) => (
                      <SelectItem key={item.address} value={item.address}>
                        <span className="block truncate" title={item.address}>
                          {item.label} · {item.address}
                        </span>
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
                {selectedWallet && savedDestinations.length === 0 && (
                  <p className="text-xs text-warning">
                    请先在钱包发送页保存 {selectedCoin.toUpperCase()} 常用地址。
                  </p>
                )}
              </Field>
            </div>
          )}
          {kind === "market_sell" && (
            <div className="space-y-3 pt-4">
              <SectionTitle
                title="MARKET SELL / 市价卖出参数"
                description="达到持币阈值后按交易所精度创建市价卖单。"
              />
              <Field label="交易市场">
                <Select
                  value={market}
                  onValueChange={(value) => setMarket(value as typeof market)}
                >
                  <SelectTrigger className="w-full">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="prlusdt">PRL / USDT</SelectItem>
                    <SelectItem value="mdlusdt">MDL / USDT</SelectItem>
                  </SelectContent>
                </Select>
              </Field>
              <p className="text-xs text-warning">
                市价单会以当时可成交价格卖出；最小数量与精度在提交前再次校验。
              </p>
              {marketInfo.data && (
                <p className="text-xs text-muted">
                  执行精度将自动使用交易对要求：
                  {marketInfo.data.amount_precision} 位小数，无需手动设置。
                </p>
              )}
              {marketInfo.isError && (
                <p className="text-xs text-warning">
                  无法获取交易对精度要求，当前规则不能保存。请检查 SafeTrade
                  网络配置。
                </p>
              )}
            </div>
          )}
          {kind === "exchange_withdraw" && (
            <div className="space-y-3 pt-4">
              <SectionTitle
                title="EXCHANGE WITHDRAW / 交易所提现参数"
                description="只能提现至 SafeTrade 已激活的白名单地址。"
              />
              <Field label="币种">
                <Select
                  value={currency}
                  onValueChange={(value) => {
                    setCurrency(value as typeof currency);
                    setBeneficiaryId("");
                  }}
                >
                  <SelectTrigger className="w-full">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="prl">PRL</SelectItem>
                    <SelectItem value="mdl">MDL</SelectItem>
                    <SelectItem value="usdt">USDT</SelectItem>
                  </SelectContent>
                </Select>
              </Field>
              <Field label="SafeTrade 白名单地址">
                <Select value={beneficiaryId} onValueChange={setBeneficiaryId}>
                  <SelectTrigger className="w-full">
                    <SelectValue placeholder="选择活跃白名单地址" />
                  </SelectTrigger>
                  <SelectContent className="w-[var(--radix-select-trigger-width)] max-w-[calc(100vw-3rem)]">
                    {(beneficiaries.data ?? []).map((item) => (
                      <SelectItem key={item.id} value={String(item.id)}>
                        <span className="block truncate" title={item.address}>
                          {item.label ?? `#${item.id}`} · {item.address}
                        </span>
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </Field>
              {beneficiaries.isError && (
                <p className="text-xs text-warning">
                  无法读取 SafeTrade 白名单。请检查 API 凭据、网络和交易所配置。
                </p>
              )}
              {!beneficiaries.isLoading &&
                !beneficiaries.isError &&
                (beneficiaries.data?.length ?? 0) === 0 && (
                  <p className="text-xs text-warning">
                    当前币种没有活跃白名单地址，请先在 SafeTrade
                    添加并激活受益人。
                  </p>
                )}
              {currencyInfo.data && (
                <p className="text-xs text-muted">
                  SafeTrade 币种要求：{currencyInfo.data.precision} 位小数，
                  最小提现 {currencyInfo.data.min_withdraw_amount}，手续费 {currencyInfo.data.withdraw_fee}。
                </p>
              )}
              {currencyInfo.data?.withdrawal_enabled === false && (
                <p className="text-xs text-warning">
                  SafeTrade 当前已关闭该币种提现，规则不能保存。
                </p>
              )}
              {currencyInfo.isError && (
                <p className="text-xs text-warning">
                  无法获取提现币种要求，当前规则不能保存。请检查 SafeTrade
                  网络配置。
                </p>
              )}
            </div>
          )}
        </div>
        <DialogFooter className="shrink-0 border-t border-border px-6 py-4">
          <Button variant="outline" onClick={() => onOpenChange(false)}>
            取消
          </Button>
          <Button onClick={submit}>
            <Send />
            {initialRule ? "保存修改并暂停" : "保存为暂停规则"}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

function SectionTitle({
  title,
  description,
}: {
  title: string;
  description: string;
}) {
  return (
    <div>
      <div className="text-[10px] font-semibold tracking-wider text-muted uppercase">
        {title}
      </div>
      <p className="mt-1 text-xs text-muted">{description}</p>
    </div>
  );
}
