# Ponytail Audit — `pearltools`

> One-shot over-engineering audit report. Lists findings only, no code changes.
> Date: 2026-06-30
> Scope: src/, src-tauri/ (crates/ has no content)
> Net gain: **-255 lines, -1 dep possible**

---

## Findings (ranked by recoverable savings)

| # | Tag | Location | Content | Replacement | Net Reduction |
|---|-----|------|------|----------|------|
| 1 | delete | `src/components/Sidebar.tsx` | Duplicates inline nav in Layout, no importers | None | -49 |
| 2 | delete | `src/hooks/useInvoke.ts` | Defined, zero call sites | None | -42 |
| 3 | delete | `src/components/ui/scroll-area.tsx` | Exported, zero importers | None | -56 |
| 4 | delete | `src/components/ui/toggle.tsx` + `toggle-group.tsx` | Only reference each other, zero consumers | None | -83 |
| 5 | delete | `src/components/ui/separator.tsx` | Zero `@/components/ui/separator` imports (Select uses Radix primitive built-in) | None | -17 |
| 6 | stdlib | `src/hooks/useConfig.ts` | Hand-rolled loading/error; project already uses react-query | `useQuery(["system","config"])` + `useMutation(configSave)`, ~40 → ~10 lines | ~30 |
| 7 | shrink | `src/api/tauri.ts` | 4-line re-export shim; `useListen.ts` already imports listen from `@tauri-apps/api/event` directly | Inline `import { invoke } from "@tauri-apps/api/core"` in each `api/*.ts` | -4 + 5 |
| 8 | shrink | `WalletPage` / `SendPage` / `ExchangePage` | `errMsg` function duplicated 3 times | Merge into `lib/utils` | -8 |
| 9 | shrink | `Dashboard` / `WalletPage` / `HistoryPage` | `formatTime` duplicated 3 times | Merge into `lib/utils` | -8 |
| 10 | shrink | `WalletPage` / `HistoryPage` | `truncate` duplicated 2 times | Merge into `lib/utils` | -4 |
| 11 | shrink | `Dashboard` / `EarningsChart` / `HashRate` | `formatHashrate` duplicated 3 times; app already has `<HashRate>` component | Unify in `lib/utils` or reuse `HashRate` component | -20 |
| 12 | shrink | `src/components/EarningsChart.tsx:15-20` | Local re-declaration of `HourlyShareRow` (already exported from `@/api/mining`) | Import directly | -6 |
| 13 | yagni | `src/api/exchange.ts` | `exchangeConnect`/`Disconnect`/`WsStop`/`TradingFees` zero call sites | Delete | -8 |
| 14 | yagni | `src/api/mining.ts` | `poolStopPolling` no callers (polling never stops per spec) | Delete | -2 |
| 15 | yagni | `src/pages/exchange/ExchangePage.tsx` | `errMsg` only does `err.includes("私有接口需要")` substring scan; react-query already exposes `.message` | Inline with `String(e)` | -5 |
| 16 | native | `package.json` | `recharts` and `lightweight-charts` — two chart libraries coexist | Consolidate to one (lightweight-charts already used for candlestick/depth/price; or recharts for all) | -1 dep |
| 17 | yagni | `src/hooks/useUrlPage.ts:9-14` | `UrlPageReturn`/`UrlPageDefaults` interfaces for 4-field return object; TS can infer | Delete explicit interfaces | -8 |

---

## Tag Legend

| Tag | Meaning |
|-----|------|
| `delete`     | Dead code, unused flexibility, speculative features; replace with: delete |
| `stdlib`     | Hand-rolled but already available in stdlib/platform; function included |
| `native`     | Dependency or code overlaps with platform-native capability; note the native feature |
| `yagni`      | Single-implementation interface, unused config, single-call-site layer |
| `shrink`     | Same logic, fewer lines; shorter form provided |

## Scope

Only over-engineering and complexity. Correctness bugs, security vulnerabilities, and performance issues are excluded — those require a normal review process.
This report is list-only, no changes are applied.

## Summary

```
net: -255 lines, -1 deps possible.
```

Recommended approach: start with pure `delete` items (#1–5, #13–14, #15, #17) — zero behavioral risk, net ~247 lines removed immediately; then handle `shrink` utility function consolidation; finally evaluate the `native` (#16) dependency removal option.
