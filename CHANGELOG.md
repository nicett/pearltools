# Changelog

## v0.4.1 (2026-07-21)

### Fixed
- 钱包地址校验、助记词导入校验与敏感数据保存流程加固，避免无效地址和不完整钱包数据进入后续转账流程
- 发送交易时确认页与实际广播使用同一笔已预览交易；找零低于尘埃阈值会正确计入手续费
- 钱包保存改为加锁、原子写入和备份回退，异常中断时优先保护既有钱包数据
- 多地址钱包的余额、UTXO 与交易记录同步改为完整地址集查询；找零地址索引不再固定为第一个地址
- SafeTrade 的下单、提现等写操作不再自动重试，降低网络超时后重复提交的风险

### Changed
- 将「扫描历史地址」改为更易理解的「修复余额/交易记录」，用于钱包数据与链上记录不一致时的恢复
- 更新 Rust 依赖锁定版本，修复已知依赖安全问题

## v0.4.0 (2026-07-17)

### Added
- 发布元数据一致性检查，在 tag 构建前校验 npm、Tauri、Cargo/Cargo.lock、CHANGELOG 和中英文 README 版本
- 前端回归测试纳入 GitHub Actions 发布闸门

### Fixed
- PRL 钱包首次加载余额不正确，必须先切到 MDL 再切回 PRL 才刷新的问题
- PRL/MDL 币种切换的竞态与失败回滚问题，只在后端确认成功后提交 UI 状态
- 交易已广播但尚未确认时 pending 扣减丢失，防止用户将未确认转账金额误认为可用余额继续发送
- Blockbook 余额与 UTXO 同步对超时、HTTP 错误、异常响应、广播失败和金额精度的处理不一致
- Toast 被页面覆盖、位置偏移以及币种切换成功/失败提示不准确
- macOS 更新清单使用不存在的 `.dmg.sig`，导致 `latest.json` 签名为空、自动更新校验必然失败

### Changed
- PRL/MDL 切换改为原子提交，统一钱包缓存、当前币种和页面查询的更新时序
- pending 转账按币种持久化并与 confirmed/unconfirmed 余额对账，数据不完整时采用 fail-closed 策略
- GitHub Actions 升级到 Node 24 兼容的官方 action，对缺失产物或空签名直接终止发布，仅在更新清单上传成功后自动将草稿转为正式 Release
- macOS 自动更新改用 Tauri 2 支持的 `.app.tar.gz`，Linux 自动更新改用 AppImage；DMG/DEB 仍作为手动安装包发布

## v0.3.9 (2026-07-13)

### Fixed
- 设置页版本/更新区域被埋在「通用」tab 最底部，需切 tab + 滚动才能看到；移到顶部操作栏始终可见
- 自动更新签名校验失败：CI 未上传 `.sig` 签名文件且 `latest.json` 签名字段硬编码为空，导致用户下载更新后签名验证不通过

### Changed
- 更新交互流程重构：启动时不再自动弹 toast，改为静默检查；设置页顶部操作栏显示当前版本与最新版本，用户主动点击「立即更新」弹出更新须知对话框（含 release notes + 下载进度），确认后开始更新
- 更新检查单例化（Context Provider），避免 Layout/SettingsPage 重复实例化导致 check() 多次执行与状态不同步；顶栏不再显示更新提示，集中在设置页
- CI 生成 `latest.json` 改用 `jq` 读取 `.sig` 签名 + Release body，自动填入真实签名与更新日志
- CI `gh release upload` 补 `--repo` 参数（无 checkout 时 gh 无法推断仓库）

## v0.3.8 (2026-07-07)

### Added
- MDL 交易对支持（mdlusdt）：交易所跟随全局币种切换，与 PRL 模式一致
- MDL 提现功能（blockchain_key = modelos）
- 矿池板块 MDL 双链数据：账户余额 / 待入账 / 已发放(24H) 与 PRL 上下排列同时显示
- 钱包双链独立 reconcile：PRL 与 MDL 各自独立确认、独立清除 pending，互不干扰

### Fixed
- 自动更新签名校验失败：CI 未上传 `.sig` 签名文件且 `latest.json` 签名字段硬编码为空，导致用户下载更新后签名验证不通过
- Toast 提示看不见：sonner.tsx CSS 变量名不匹配（var(--popover) → var(--color-popover)）
- PRL 转账后 pending 扣减错误作用于 MDL 余额（跨链污染）：pending 按 coin 隔离
- 交易所 TopBar / OrderBookPanel / Dashboard 硬编码 PRL/USDT 单位改为动态 base/quote
- 钱包模块全面适配 MDL：SendPage / WalletPage / HistoryPage 金额显示组件化

### Changed
- 更新交互流程重构：启动时不再自动弹 toast，改为静默检查；设置页显示当前版本与最新版本，用户主动点击「立即更新」弹出更新须知对话框（含 release notes + 下载进度），确认后开始更新
- 更新检查单例化（Context Provider），避免 Layout/SettingsPage 重复实例化导致 check() 多次执行与状态不同步；顶栏不再显示更新提示，集中在设置页
- CI 生成 `latest.json` 改用 `jq` 读取 `.sig` 签名 + Release body，自动填入真实签名与更新日志
- 交易所 WS 同时订阅 prlusdt + mdlusdt 双市场 depth/trades
- 钱包金额显示统一使用 Amount 组件，PRL/MDL 跑同一套代码
- transactions_get 命令新增 coin 可选参数，支持查指定链交易
- 移除交易所/矿池板块的 PRL-only 限制，切换 MDL 时保持显示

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
