# Security Model

## Private Key Management

### Generation Flow

```
Mnemonic Generation (BIP-39, 128bit entropy)
       ↓
Seed Derivation (PBKDF2-HMAC-SHA512, 2048 rounds)
       ↓
BIP-86 Derivation Path: m/86'/0'/0'/0/0 → Internal Key
                        m/86'/0'/0'/1/0 → External Key (receiving addresses)
       ↓
Taproot (P2TR) Address: Internal Public Key + No Script Path
```

### Signing Flow

```
1. Fetch UTXO set from Blockbook / node RPC
2. Select UTXOs → Construct unsigned PSBT
3. Local Schnorr signing (k256 / secp256k1)
4. Broadcast via Blockbook / sendrawtransaction
```

### Storage Scheme

| Data | Location | Permission | Encryption |
|------|------|------|------|
| Mnemonic | `wallets.json` | `0600` | Plaintext (known tech debt) |
| Derived Keys | In-memory, derived on demand | — | Never persisted |
| SafeTrade API Secret | OS Keychain | System-level | Platform-native encryption |
| Node RPC Password | OS Keychain | System-level | Platform-native encryption |
| Config File | `config.toml` | `0600` | Plaintext |

> **Known Tech Debt**: Mnemonics are currently stored in plaintext with 0600 permissions. Planned upgrade to AES-256-GCM + Argon2id encryption.

## CSP Security Policy

The frontend restricts loadable resources via Tauri CSP:

- Allow `https://safe.trade` — Exchange API
- Allow `https://*.pearlfortune.org` — Mining pool API
- Allow `https://blockbook.pearlresearch.ai` — Block explorer
- Block all remote CDN scripts and styles
- Block `unsafe-eval` and `unsafe-inline`

## WebSocket Security

- Public Channel: No authentication required, subscribes to market/orderbook/trades only
- Private Channel: HMAC-SHA256 authentication, signature based on API Key + nonce + request body
- Nonce regenerated on each reconnect (nonce must not be reused, otherwise server returns 401)
- Cloudflare penetration: Inject `Origin` + Chrome User-Agent headers

## Network Communication

| Endpoint | Protocol | Authentication |
|------|------|----------|
| SafeTrade REST | HTTPS | API Key (Header) + HMAC Signature |
| SafeTrade WebSocket | WSS | Public channel: none / Private channel: HMAC |
| Pearl Fortune | HTTPS | None (read-only) |
| Blockbook | HTTPS | None (read-only) |
| Node RPC | HTTP | Basic Auth (rpcuser / rpcpass) |

## Attack Surface Analysis

| Risk | Mitigation |
|------|----------|
| Mnemonic leakage (disk) | 0600 permissions, planned AES encryption upgrade |
| Mnemonic leakage (memory) | Zeroize after use, discard immediately after signing |
| API key leakage | OS Keychain storage, never persisted to disk |
| Man-in-the-middle | HTTPS/WSS enforced, certificate verification |
| Malicious frontend injection | Tauri CSP whitelist |
| RPC replay attacks | HMAC nonce, one-time use |
| Side-channel attacks | k256 pure Rust implementation, no C bindings |
