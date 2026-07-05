# 安全模型

## 私钥管理

### 生成流程

```
助记词生成 (BIP-39, 128bit 熵)
       ↓
种子派生 (PBKDF2-HMAC-SHA512, 2048 轮)
       ↓
BIP-86 派生路径: m/86'/0'/0'/0/0 → 内部密钥
                m/86'/0'/0'/1/0 → 外部密钥 (收款地址)
       ↓
Taproot (P2TR) 地址: 内部公钥 + 无脚本路径
```

### 签名流程

```
1. 从 Blockbook / 节点 RPC 获取 UTXO 集合
2. 选取 UTXO → 构造未签名的 PSBT
3. 本地 Schnorr 签名 (k256 / secp256k1)
4. 通过 Blockbook / sendrawtransaction 广播
```

### 存储方案

| 数据 | 位置 | 权限 | 加密 |
|------|------|------|------|
| 助记词 | `wallets.json` | `0600` | 明文 (已知技术债) |
| 派生密钥 | 内存中按需派生 | — | 不落盘 |
| SafeTrade API Secret | OS Keychain | 系统级 | 平台原生加密 |
| 节点 RPC 密码 | OS Keychain | 系统级 | 平台原生加密 |
| 配置文件 | `config.toml` | `0600` | 明文 |

> **已知技术债**：助记词目前明文 0600 存储，计划升级为 AES-256-GCM + Argon2id 加密。

## CSP 安全策略

前端通过 Tauri CSP 严格限制可加载资源：

- 允许 `https://safe.trade` — 交易所 API
- 允许 `https://*.pearlfortune.org` — 矿池 API
- 允许 `https://blockbook.pearlresearch.ai` — 区块浏览器
- 禁止所有远程 CDN 脚本和样式
- 禁止 `unsafe-eval` 和 `unsafe-inline`

## WebSocket 安全

- 公开通道：无需鉴权，仅订阅行情/盘口/成交
- 私有通道：HMAC-SHA256 鉴权，签名基于 API Key + nonce + 请求体
- 每次重连重新生成 nonce（nonce 不可重用，否则服务端返回 401）
- Cloudflare 穿透：注入 `Origin` + Chrome User-Agent 头

## 网络通信

| 端点 | 协议 | 鉴权方式 |
|------|------|----------|
| SafeTrade REST | HTTPS | API Key (Header) + HMAC 签名 |
| SafeTrade WebSocket | WSS | 公开通道无鉴权 / 私有通道 HMAC |
| Pearl Fortune | HTTPS | 无鉴权（只读） |
| Blockbook | HTTPS | 无鉴权（只读） |
| 节点 RPC | HTTP | Basic Auth (rpcuser / rpcpass) |

## 攻击面分析

| 风险 | 缓解措施 |
|------|----------|
| 助记词泄露 (磁盘) | 0600 权限，计划升级 AES 加密 |
| 助记词泄露 (内存) | 使用后零化 (zeroize)，签名后立即丢弃 |
| API 密钥泄露 | OS Keychain 存储，不落盘 |
| 中间人攻击 | HTTPS/WSS 强制，证书验证 |
| 恶意前端注入 | Tauri CSP 白名单 |
| RPC 重放攻击 | HMAC nonce 一次性 |
| 侧信道攻击 | k256 纯 Rust 实现，非 C 绑定 |
