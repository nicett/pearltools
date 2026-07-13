<div align="center">
  <img src="logo.png" alt="PearlTools" width="120" />

  # PearlTools

  [![Version](https://img.shields.io/badge/version-0.3.9-blue)](https://github.com/nicett/pearltools/releases)
  [![License](https://img.shields.io/badge/license-MIT-green)](LICENSE)
  [![Rust](https://img.shields.io/badge/rust-1.77+-orange)](https://www.rust-lang.org)
  [![TypeScript](https://img.shields.io/badge/typescript-6.0-blue)](https://www.typescriptlang.org)
  [![Tauri](https://img.shields.io/badge/tauri-2.11-cyan)](https://tauri.app)

  PEARL 币一站式桌面应用。冷钱包管理、交易所交易、矿池监控，一个应用全搞定。
</div>

> [English](README.md)

## 它能做什么

### 🔐 冷钱包

创建和管理 PEARL/MDL 冷钱包，助记词和私钥仅存储在本地。

- 创建 BIP-86 Taproot 钱包，支持助记词（12/24 词）和 WIF 私钥导入
- 查看余额、交易历史、生成收款地址
- 链上转账，支持 MAX 一键发送全部余额
- 常用收款地址管理，快速复用

### 📈 交易所

连接 SafeTrade 交易所，实时行情与交易。

- 实时价格、涨跌幅、K 线图（多周期）
- 买卖盘口（15 档）和深度图
- 现货下单、查看订单状态、历史记录
- 白名单提现，资金安全可控

### ⛏ 矿池监控

监控 Pearl Fortune 矿池运行状态。

- 矿机在线状态、实时算力和全网算力统计
- 份额统计（已入账 / 待入账 / 无效）
- 账户收益流水和每日收益图表
- 区块命中率可视化

### 🎨 体验

- 暗色 / 亮色 / 跟随系统三种主题，工业风设计
- 首次启动自动引导配置，5 分钟完成设置
- API 密钥和密码存入系统安全凭据库，不落明文

## 预览

<p align="center">
  <img src="docs/assets/screenshots/dashboard.png" width="48%" alt="总览面板" />
  &nbsp;
  <img src="docs/assets/screenshots/wallet.png" width="48%" alt="冷钱包" />
</p>
<p align="center">
  <img src="docs/assets/screenshots/exchange.png" width="48%" alt="交易所" />
  &nbsp;
  <img src="docs/assets/screenshots/mining.png" width="48%" alt="矿池监控" />
</p>

## 下载

从 [GitHub Releases](https://github.com/nicett/pearltools/releases) 下载最新版本：

| Windows | macOS | Linux |
|---------|-------|-------|
| `.exe` / `.zip` 便携版 | `.dmg` (Apple Silicon) | `.deb` / `.rpm` / `.AppImage` |

> 安装后首次启动会弹出引导向导，按步骤完成币种选择、数据源配置、钱包创建即可使用。

## 使用指南

| 指南 | 说明 |
|------|------|
| [创建或导入钱包](docs/guides/setup-wallet.md) | 助记词/WIF 导入、地址生成、备份提醒 |
| [交易所下单](docs/guides/setup-wallet.md) | SafeTrade 配置、下单和提现操作（待补充） |
| [矿池配置](docs/guides/setup-wallet.md) | 连接 Pearl Fortune 矿池（待补充） |

## 开发

```bash
pnpm install          # 安装依赖
pnpm tauri dev        # 启动开发
pnpm tauri build      # 构建安装包
cargo test --workspace  # 运行测试
```

> 前置条件：Node.js 22+, Rust 1.77+. 详细构建指南见 [docs/build/building.md](docs/build/building.md).

## 技术文档

| 文档 | 说明 |
|------|------|
| [架构设计](docs/ARCHITECTURE.md) | 整体架构、模块职责、数据流 |
| [安全模型](docs/SECURITY_MODEL.md) | 私钥管理、网络安全、攻击面分析 |
| [构建指南](docs/build/building.md) | 三平台打包、CI/CD 配置、测试 |
| [设计体系](docs/DESIGN_SYSTEM.md) | UI 设计语言、色板、组件规范 |

## 反馈与贡献

- 发现 bug 或提新功能？[提交 Issue](https://github.com/nicett/pearltools/issues/new/choose)
- 贡献代码？请先读 [CONTRIBUTING.md](CONTRIBUTING.md)

## 许可证

MIT
