# 钱包设置指南

PearlTools 冷钱包基于 BIP-86 Taproot 标准，支持助记词和 WIF 格式导入。

## 首次启动

首次启动自动弹出引导向导，依次配置：

1. **选择币种** — PRL 或 MDL
2. **设置数据源** — Blockbook（推荐）或本地节点 RPC
3. **导入/创建钱包** — 见下方
4. **配置交易所** — SafeTrade API Key（可选）

所有配置保存在 `config.toml`，敏感凭据存入 OS Keychain。

## 创建新钱包

1. 进入 **设置 → 钱包管理**
2. 点击「创建钱包」
3. 设置钱包名称
4. 系统自动生成 12 词助记词（BIP-39）
5. **立即备份助记词**（仅显示一次，不存储在磁盘）
6. 首次交易前手动备份 `wallets.json`

> **安全提醒**：助记词是恢复钱包的唯一凭证，请离线安全保存。

## 导入已有钱包

支持两种导入格式：

### 助记词导入（推荐）

1. 进入 **设置 → 钱包管理**
2. 点击「导入钱包」
3. 选择「助记词」，输入 12/24 个单词
4. 设置钱包名称
5. 系统自动派生 BIP-86 Taproot 地址

### WIF 导入

1. 进入 **设置 → 钱包管理**
2. 点击「导入钱包」
3. 选择「WIF 私钥」，粘贴 Base58 编码的私钥
4. 设置钱包名称

## 备份

| 文件 | 路径 | 说明 |
|------|------|------|
| 配置 | `%APPDATA%/pearltools/config.toml` | API 端点、币种偏好 |
| 钱包数据 | `~/.local/share/pearltools/wallets.json` | 助记词（0600 权限） |
| 密钥 | OS Keychain | SafeTrade API Secret / RPC 密码 |

> 定期备份 `wallets.json` 到离线存储介质。

## 配置文件位置

- **Linux**: `~/.config/pearltools/config.toml`
- **macOS**: `~/Library/Application Support/pearltools/config.toml`
- **Windows**: `%APPDATA%\pearltools\config.toml`
