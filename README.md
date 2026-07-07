<div align="center">
  <img src="logo.png" alt="PearlTools" width="120" />

  # PearlTools

  [![Version](https://img.shields.io/badge/version-0.3.8-blue)](https://github.com/nicett/pearltools/releases)
  [![License](https://img.shields.io/badge/license-MIT-green)](LICENSE)
  [![Rust](https://img.shields.io/badge/rust-1.77+-orange)](https://www.rust-lang.org)
  [![TypeScript](https://img.shields.io/badge/typescript-6.0-blue)](https://www.typescriptlang.org)
  [![Tauri](https://img.shields.io/badge/tauri-2.11-cyan)](https://tauri.app)

  All-in-one desktop app for PEARL coin. Cold wallet, exchange trading, mining pool monitoring — one app, everything covered.
</div>

> [中文版](README.zh-CN.md)

## What It Does

### 🔐 Cold Wallet

Create and manage PEARL/MDL cold wallets. Mnemonics and private keys are stored locally only.

- Create BIP-86 Taproot wallets; import via mnemonic (12/24 words) or WIF private key
- View balances, transaction history, and generate receiving addresses
- On-chain transfers with one-click MAX send
- Frequently-used address management for quick reuse

### 📈 Exchange

Connect to SafeTrade exchange for real-time market data and trading.

- Real-time price, change %, K-line charts (multiple timeframes)
- Order book (15 levels) and depth chart
- Spot order placement, order status, and trade history
- Whitelist withdrawals for fund security

### ⛏ Mining Pool Monitor

Monitor Pearl Fortune mining pool status.

- Miner online status, real-time hashrate, and network hashrate stats
- Share statistics (credited / pending / invalid)
- Account earnings ledger and daily revenue chart
- Block hit rate visualization

### 🎨 Experience

- Dark / Light / System — three themes, industrial design aesthetic
- Automatic setup wizard on first launch, done in 5 minutes
- API keys and passwords stored in OS secure credential store, never in plaintext

## Screenshots

<p align="center">
  <img src="docs/assets/screenshots/dashboard.png" width="48%" alt="Dashboard" />
  &nbsp;
  <img src="docs/assets/screenshots/wallet.png" width="48%" alt="Cold Wallet" />
</p>
<p align="center">
  <img src="docs/assets/screenshots/exchange.png" width="48%" alt="Exchange" />
  &nbsp;
  <img src="docs/assets/screenshots/mining.png" width="48%" alt="Mining Monitor" />
</p>

## Download

Get the latest version from [GitHub Releases](https://github.com/nicett/pearltools/releases):

| Windows | macOS | Linux |
|---------|-------|-------|
| `.exe` / `.zip` portable | `.dmg` (Apple Silicon) | `.deb` / `.rpm` / `.AppImage` |

> After installation, the setup wizard will guide you through coin selection, data source configuration, and wallet creation on first launch.

## Guides

| Guide | Description |
|------|------|
| [Create or Import Wallet](docs/en/guides/setup-wallet.md) | Mnemonic/WIF import, address generation, backup reminders |
| [Exchange Trading](docs/en/guides/setup-wallet.md) | SafeTrade configuration, order placement and withdrawals (TBD) |
| [Mining Pool Setup](docs/en/guides/setup-wallet.md) | Connect to Pearl Fortune mining pool (TBD) |

## Development

```bash
pnpm install          # Install dependencies
pnpm tauri dev        # Start development
pnpm tauri build      # Build installers
cargo test --workspace  # Run tests
```

> Prerequisites: Node.js 22+, Rust 1.77+. See [docs/en/build/building.md](docs/en/build/building.md) for detailed build instructions.

## Technical Docs

| Document | Description |
|------|------|
| [Architecture](docs/en/ARCHITECTURE.md) | Overall architecture, module responsibilities, data flow |
| [Security Model](docs/en/SECURITY_MODEL.md) | Key management, network security, attack surface analysis |
| [Build Guide](docs/en/build/building.md) | Multi-platform packaging, CI/CD, testing |
| [Design System](docs/en/DESIGN_SYSTEM.md) | UI design language, color palette, component guidelines |

## Feedback & Contributing

- Found a bug or want a feature? [Submit an Issue](https://github.com/nicett/pearltools/issues/new/choose)
- Want to contribute code? Please read [CONTRIBUTING.md](CONTRIBUTING.md) first.

## License

MIT
