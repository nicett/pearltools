# Wallet Setup Guide

PearlTools cold wallet is based on the BIP-86 Taproot standard and supports mnemonic and WIF format imports.

## First Launch

On first launch, the setup wizard automatically appears to configure step by step:

1. **Select Coin** — PRL or MDL
2. **Set Data Source** — Blockbook (recommended) or local node RPC
3. **Import/Create Wallet** — see below
4. **Configure Exchange** — SafeTrade API Key (optional)

All configuration is saved to `config.toml`, sensitive credentials are stored in OS Keychain.

## Create a New Wallet

1. Go to **Settings → Wallet Management**
2. Click "Create Wallet"
3. Set a wallet name
4. The system auto-generates a 12-word mnemonic (BIP-39)
5. **Back up the mnemonic immediately** (displayed only once, not stored on disk)
6. Manually back up `wallets.json` before the first transaction

> **Security Reminder**: The mnemonic is the only way to recover your wallet. Keep it safe offline.

## Import an Existing Wallet

Two import formats are supported:

### Mnemonic Import (Recommended)

1. Go to **Settings → Wallet Management**
2. Click "Import Wallet"
3. Select "Mnemonic", enter 12/24 words
4. Set a wallet name
5. The system auto-derives BIP-86 Taproot addresses

### WIF Import

1. Go to **Settings → Wallet Management**
2. Click "Import Wallet"
3. Select "WIF Private Key", paste the Base58-encoded private key
4. Set a wallet name

## Backup

| File | Path | Description |
|------|------|------|
| Config | `%APPDATA%/pearltools/config.toml` | API endpoints, coin preferences |
| Wallet Data | `~/.local/share/pearltools/wallets.json` | Mnemonic (0600 permissions) |
| Keys | OS Keychain | SafeTrade API Secret / RPC password |

> Regularly back up `wallets.json` to offline storage media.

## Config File Locations

- **Linux**: `~/.config/pearltools/config.toml`
- **macOS**: `~/Library/Application Support/pearltools/config.toml`
- **Windows**: `%APPDATA%\pearltools\config.toml`
