# Changelog

## v0.3.7 (2026-07-05)

### Added
- Txid-based pending balance deduction after send
- Input validation for send amount and address fields

### Fixed
- Error message display in send flow (errMsg fix)
- Coin switcher responsive behavior improvements

## v0.3.6 (2026-07-03)

### Changed
- Version bump to 0.3.6
- Updater signing key configuration in CI

## v0.3.5 (2026-07-03)

### Added
- Instant coin switch feedback with optimistic UI update
- UI debounce for coin switching to prevent rapid-fire state changes

## v0.3.0 (2026-07-02)

### Added
- Mining pool: Pearl Fortune client with connections, shares, ledger, hashrate charts
- Mining page: block hit rate visualization, address lookup, network status
- Block hit rate HoverCard tooltip (shadcn/ui)
- Pool block pagination component

### Fixed
- Layout reflow issues in mining dashboard
- HoverCard-controlled tooltip for block hit rate
- Various mining page UI improvements

## v0.2.0 (2026-06-30)

### Added
- Exchange: SafeTrade REST + WebSocket client with HMAC auth
- Exchange page: order book, K-line chart, depth chart, recent trades
- Dual order form (buy/sell), balances, orders, withdraw tabs
- Wallet: delete button with name confirmation
- Wallet: balance display, saved addresses, MAX button in send page
- Dashboard: price trend chart, recent transactions list
- CI: Windows portable zip, 3-platform build matrix

### Fixed
- Wallet: address deduplication, error messages, post-send refresh
- Exchange: WS status indicator for unauthenticated users
- Dashboard: pagination bug, height constraints
- CI: pnpm version, Ubuntu dependencies, test concurrency

## v0.1.0 (2026-06-29)

### Added
- Initial release
- Cold wallet: BIP-86 Taproot address, mnemonic/WIF import, Schnorr signing
- Blockbook and node RPC data sources for PRL and MDL coins
- Tauri 2 desktop shell with React 19 frontend
- System: config management, OS keychain secrets, setup wizard
- Dark/light theme support
- Windows, macOS, Linux builds via CI