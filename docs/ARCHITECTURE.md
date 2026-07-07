# 架构设计

## 项目结构

```
pearltools/
├── crates/                     Rust 库 crate
│   ├── pearl-system/           配置 + 密钥存储 + 引导向导
│   ├── pearl-wallet/           冷钱包核心（BIP-86/Schnorr/Blockbook）
│   ├── pearl-exchange/         SafeTrade REST + WebSocket 客户端
│   └── pearl-mining/           Pearl Fortune 矿池客户端
├── src-tauri/                  Tauri 应用壳
│   ├── lib.rs                  Tauri builder + 47 个 commands
│   ├── tauri.conf.json
│   └── capabilities/
├── src/                        React 前端
│   ├── api/                    Tauri invoke 封装层
│   ├── components/             Layout + shadcn/ui 组件
│   ├── hooks/                  useGlobalSync / useListen / useConfig
│   ├── store/                  Zustand 状态管理
│   └── pages/                  Dashboard / Wallet / Exchange / Mining / Settings
└── docs/                       项目文档
    ├── ARCHITECTURE.md         架构设计
    ├── SECURITY_MODEL.md       安全模型
    ├── DESIGN_SYSTEM.md        设计体系
    ├── build/building.md       构建指南
    └── guides/setup-wallet.md  钱包设置指南
```

## 整体架构

```
┌─────────────────────────────────────────────────────────────┐
│  Tauri Desktop Shell (src-tauri/)                           │
│  ┌───────────────────────────────────────────────────────┐  │
│  │  Tauri Commands (47 commands)                         │  │
│  │  exchange.rs  │  mining.rs  │  system.rs  │  wallet.rs│  │
│  └───────┬───────┴──────┬─────┴──────┬──────┴──────┬────┘  │
│          │               │            │              │       │
├──────────┼───────────────┼────────────┼──────────────┼───────┤
│  Rust Crates (crates/)   │            │              │       │
│  ┌────────┐  ┌───────────┤  ┌─────────┤  ┌───────────┤       │
│  │ pearl- │  │ pearl-    │  │ pearl-  │  │ pearl-   │       │
│  │ system │◄─┤ exchange  │  │ mining  │  │ wallet   │       │
│  │        │  │           │  │         │  │          │       │
│  │ config │  │ REST+WS   │  │ Pool    │  │ BIP-86   │       │
│  │ secrets│  │ SafeTrade │  │ Monitor │  │ Signer   │       │
│  └────────┘  └───────────┘  └─────────┘  └──────────┘       │
│          │               │                              │    │
├──────────┼───────────────┼──────────────────────────────┼────┤
│  Frontend (src/)                                             │
│  ┌──────────────────────────────────────────────────────┐   │
│  │  Pages                                                │   │
│  │  Dashboard  Wallet  Exchange  Mining  Settings  Setup │   │
│  └──────────────────────┬───────────────────────────────┘   │
│                         │                                    │
│  ┌──────────────────────┴───────────────────────────────┐   │
│  │  Data Layer                                           │   │
│  │  React Query (cache) + Zustand (state) + useListen()  │   │
│  └──────────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────┘
```

## Crate 职责

| Crate | 职责 | 关键依赖 |
|-------|------|----------|
| **pearl-system** | 配置管理 (TOML)、OS keychain 密钥存储、首次引导向导 | `keyring`, `directories` |
| **pearl-wallet** | BIP-86 Taproot 冷钱包：地址生成、Schnorr 签名、交易广播 | `bitcoin 0.32`, `bip39`, `k256` |
| **pearl-exchange** | SafeTrade REST + WebSocket 客户端：行情/下单/提现/Cloudflare 握手 | `reqwest`, `tokio-tungstenite` |
| **pearl-mining** | Pearl Fortune 矿池客户端：矿机连接/份额/流水 | `reqwest` |

## 数据流

```
用户操作 → Tauri Command (Rust) → Crate API → 网络请求
                                              ↓
React Query Cache ←── Tauri Event ←── 响应/推送
       ↓
React 组件渲染（useQuery 读缓存）
```

### 同步策略

- **交易所**: WebSocket 常驻连接，推送直接写入 React Query 缓存
- **钱包**: 操作后立即刷新 (refetch)，全局 15s 轮询兜底
- **矿池**: HTTP 轮询 15s，后台常驻不中断
- **系统配置**: 读写本地文件 + OS keychain，无需网络

### 数据新鲜度

| 配置 | 值 | 说明 |
|---|---|---|
| `staleTime` | 15s | 15 秒内数据视为新鲜，切页读缓存 |
| `gcTime` | 5min | 缓存 5 分钟后垃圾回收 |
| `refetchOnWindowFocus` | false | 桌面应用不需要窗口焦点刷新 |

### WebSocket 管理

- **交易所 WS**：全局常驻连接（`App.tsx` 启动），切页不断开，断线自动重连
- **矿池轮询**：后台常驻，切页不停止
- **缓存更新**：WS 推送直接更新 React Query 缓存（`setQueryData`）

## 模块边界

四大模块**互不耦合**，仅共享 `pearl-system` 的配置和密钥存储：

- **冷钱包**：链上转账，独立的密钥/签名/广播流程
- **交易所**：SafeTrade 内的交易和提现（白名单地址）
- **矿池**：纯只读监控，无写操作
- **系统**：配置和密钥基础设施，被其他三个依赖

## 页面布局

### 总览页（Dashboard）

三栏布局，一屏展示：

```
┌─────────────────────────────────────────────────────────────┐
│ PRL TOOLS  [总览] [钱包] [交易所] [矿池] [设置]    v0.3.8 ☀☾◉ │
├───────────────┬─────────────────────────┬───────────────────┤
│ WALLET        │ EXCHANGE — PRL/USDT     │ MINING            │
│ Balance       │ 价格 / 涨跌 / H / L    │ 矿机 / 算力       │
│ [发送] [接收]  │ 24h 价格走势图          │ 余额/待入账/已发放 │
│ Address       │ PRL / USDT 资产         │ 全网算力           │
│ EXCHANGE      │ BUY / SELL 快捷交易     │ 每小时收益图表     │
│ BALANCE       │ EXCHANGE BALANCE        │ Credited (24h)    │
│ [提现转账]     │ [提现转账]              │                   │
└───────────────┴─────────────────────────┴───────────────────┘
```

### 交易所页（Exchange）

专业三列布局：

```
┌─────────────────────────────────────────────────────────────┐
│ PRL/USDT  0.61  +1.67%  最高 0.62  最低 0.59  成交量  成交额 │
├──────────┬──────────────────────────────┬────────────────────┤
│ 盘口     │ K线图                        │ 最近成交           │
│ 15档买卖 │ 时间周期切换 + K线/深度切换    │ 价格/数量/时间     │
│          │                              │────────────────────│
│          │                              │ 资产               │
│          │                              │ 币种/可用/冻结     │
├──────────┴──────────────────────────────┴────────────────────┤
│                                        [订单] [提现]         │
└─────────────────────────────────────────────────────────────┘
```

## 技术栈

**后端 (Rust)**: Tauri 2.11 · tokio · reqwest · tokio-tungstenite · bitcoin 0.32 · bip39 · k256 · rust_decimal

**前端 (TypeScript)**: React 19 · Vite 8 · Tailwind CSS 4 · shadcn/ui · zustand · @tanstack/react-query · lightweight-charts · recharts

## 安全边界

详见 [SECURITY_MODEL.md](SECURITY_MODEL.md)。

- 私钥/助记词仅在 `pearl-wallet` 内部使用，不跨 crate 传递
- API 密钥通过 OS keychain 存储，内存中仅在连接建立时使用
- 前端通过 Tauri CSP 严格限制可加载资源
- WebSocket 使用 HMAC 鉴权，每次重连重新生成 nonce
