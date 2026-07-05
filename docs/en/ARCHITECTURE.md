# Architecture

## Project Structure

```
pearltools/
├── crates/                     Rust library crates
│   ├── pearl-system/           Config + key storage + setup wizard
│   ├── pearl-wallet/           Cold wallet core (BIP-86/Schnorr/Blockbook)
│   ├── pearl-exchange/         SafeTrade REST + WebSocket client
│   └── pearl-mining/           Pearl Fortune mining pool client
├── src-tauri/                  Tauri app shell
│   ├── lib.rs                  Tauri builder + 47 commands
│   ├── tauri.conf.json
│   └── capabilities/
├── src/                        React frontend
│   ├── api/                    Tauri invoke wrappers
│   ├── components/             Layout + shadcn/ui components
│   ├── hooks/                  useGlobalSync / useListen / useConfig
│   ├── store/                  Zustand state management
│   └── pages/                  Dashboard / Wallet / Exchange / Mining / Settings
└── docs/                       Project documentation
    ├── ARCHITECTURE.md         Architecture design (中文)
    ├── en/ARCHITECTURE.md      Architecture design (English)
    ├── SECURITY_MODEL.md       Security model (中文)
    ├── en/SECURITY_MODEL.md    Security model (English)
    ├── DESIGN_SYSTEM.md        Design system (中文)
    ├── en/DESIGN_SYSTEM.md     Design system (English)
    ├── build/building.md       Build guide (中文)
    ├── en/build/building.md    Build guide (English)
    ├── guides/setup-wallet.md  Wallet setup guide (中文)
    └── en/guides/setup-wallet.md  Wallet setup guide (English)
```

## Overall Architecture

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

## Crate Responsibilities

| Crate | Responsibility | Key Dependencies |
|-------|------|----------|
| **pearl-system** | Config management (TOML), OS keychain secret storage, first-run setup wizard | `keyring`, `directories` |
| **pearl-wallet** | BIP-86 Taproot cold wallet: address generation, Schnorr signing, transaction broadcast | `bitcoin 0.32`, `bip39`, `k256` |
| **pearl-exchange** | SafeTrade REST + WebSocket client: market data / order placement / withdrawal / Cloudflare handshake | `reqwest`, `tokio-tungstenite` |
| **pearl-mining** | Pearl Fortune mining pool client: miner status / shares / ledger | `reqwest` |

## Data Flow

```
User Action → Tauri Command (Rust) → Crate API → Network Request
                                                   ↓
React Query Cache ←── Tauri Event ←── Response / Push
       ↓
React Component Render (useQuery reads cache)
```

### Sync Strategy

- **Exchange**: Persistent WebSocket connection, pushes write directly to React Query cache
- **Wallet**: Immediate refetch after operations, periodic 15s polling as fallback
- **Mining**: HTTP polling every 15s, background persistent
- **System Config**: Read/write local files + OS keychain, no network required

### Data Freshness

| Setting | Value | Description |
|---|---|---|
| `staleTime` | 15s | Data within 15s considered fresh, page switches read from cache |
| `gcTime` | 5min | Garbage-collect cache after 5 minutes |
| `refetchOnWindowFocus` | false | Unnecessary for desktop apps |

### WebSocket Management

- **Exchange WS**: Global persistent connection (started in `App.tsx`), survives page switches, auto-reconnect on disconnect
- **Mining Poll**: Background persistent, survives page switches
- **Cache Updates**: WS pushes update React Query cache directly (`setQueryData`)

## Module Boundaries

The four modules are **decoupled from each other**, sharing only `pearl-system` for config and key storage:

- **Cold Wallet**: On-chain transfers, independent key/signing/broadcast flow
- **Exchange**: Trading and withdrawals within SafeTrade (whitelist addresses)
- **Mining Pool**: Read-only monitoring, no write operations
- **System**: Config and key infrastructure, depended on by the other three

## Page Layout

### Dashboard

Three-column layout, at-a-glance overview:

```
┌─────────────────────────────────────────────────────────────┐
│ PRL TOOLS  [Dashboard] [Wallet] [Exchange] [Mining] [Settings]  v0.3.7 ☀☾◉ │
├───────────────┬─────────────────────────┬───────────────────┤
│ WALLET        │ EXCHANGE — PRL/USDT     │ MINING            │
│ Balance       │ Price / Change / H / L   │ Miners / Hashrate  │
│ [Send] [Receive]│ 24h Price Chart        │ Balance/Pending/Cred│
│ Address       │ PRL / USDT Balance       │ Network Hashrate   │
│ EXCHANGE      │ BUY / SELL Quick Trade  │ Hourly Earnings   │
│ BALANCE       │ EXCHANGE BALANCE        │ Credited (24h)    │
│ [Withdraw]     │ [Withdraw]              │                   │
└───────────────┴─────────────────────────┴───────────────────┘
```

### Exchange Page

Professional three-column layout:

```
┌─────────────────────────────────────────────────────────────┐
│ PRL/USDT  0.61  +1.67%  High 0.62  Low 0.59  Volume  Turnover │
├──────────┬──────────────────────────────┬────────────────────┤
│ Order Book│ K-line Chart                 │ Recent Trades      │
│ 15 levels │ Timeframe + K-line/Depth tabs │ Price/Quantity/Time │
│           │                              │────────────────────│
│           │                              │ Assets             │
│           │                              │ Coin/Avail/Frozen  │
├──────────┴──────────────────────────────┴────────────────────┤
│                                        [Orders] [Withdraw]    │
└─────────────────────────────────────────────────────────────┘
```

## Tech Stack

**Backend (Rust)**: Tauri 2.11 · tokio · reqwest · tokio-tungstenite · bitcoin 0.32 · bip39 · k256 · rust_decimal

**Frontend (TypeScript)**: React 19 · Vite 8 · Tailwind CSS 4 · shadcn/ui · zustand · @tanstack/react-query · lightweight-charts · recharts

## Security Boundaries

See [SECURITY_MODEL.md](SECURITY_MODEL.md) for details.

- Private keys/mnemonics only used within `pearl-wallet`, never passed across crates
- API keys stored via OS keychain, only used in memory during connection establishment
- Frontend restricted by Tauri CSP to enforce loadable resource whitelist
- WebSocket uses HMAC authentication, nonce regenerated on each reconnect
