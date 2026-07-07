# 构建指南

详细的各平台构建和打包说明。

## 前置条件

- Node.js 22+ 和 pnpm 10+
- Rust 1.77+
- Linux: `webkit2gtk-4.1-dev`, `librsvg2-dev`, `libsoup-3.0-dev`（参见 [Tauri 前置](https://v2.tauri.app/start/prerequisites/)）

## 启动开发

```bash
pnpm install
pnpm tauri dev
```

### 仅运行前端（不启动 Tauri）

```bash
pnpm dev
```

## 构建发布版

```bash
pnpm tauri build
```

构建产物位于 `src-tauri/target/release/bundle/`。

Tauri 构建是**平台原生**的——在哪个系统上运行，就生成该系统的安装包。

### Windows

产物：
- `src-tauri/target/release/bundle/msi/PearlTools_0.1.0_x64_en-US.msi` — MSI 安装包
- `src-tauri/target/release/bundle/nsis/PearlTools_0.1.0_x64-setup.exe` — NSIS 安装程序
- `src-tauri/target/release/PearlTools.exe` — 便携版（无需安装）

**便携版打包**：

```powershell
$version = "0.1.0"
$dist = "PearlTools-Portable-v$version"
New-Item -ItemType Directory -Force -Path $dist
Copy-Item "src-tauri/target/release/PearlTools.exe" $dist
Compress-Archive -Path $dist -DestinationPath "$dist.zip" -Force
Remove-Item -Recurse $dist
```

便携版需要系统已安装 [WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/)（Windows 10/11 通常已预装）。

### macOS

产物：
- `src-tauri/target/release/bundle/dmg/PearlTools_0.1.0_aarch64.dmg` — Apple Silicon DMG
- `src-tauri/target/release/bundle/macos/PearlTools.app` — 应用包

Universal Binary（Intel + Apple Silicon）：
```bash
pnpm tauri build --target universal-apple-darwin
```

### Linux

产物：
- `src-tauri/target/release/bundle/deb/pearltools_0.1.0_amd64.deb` — Debian/Ubuntu
- `src-tauri/target/release/bundle/rpm/pearltools-0.1.0-1.x86_64.rpm` — Fedora/RHEL
- `src-tauri/target/release/bundle/appimage/pearltools_0.1.0_amd64.AppImage` — 通用 AppImage

## CI/CD

本项目使用 GitHub Actions 自动构建三平台版本。详见 `.github/workflows/build.yml`。

构建配置位于 `src-tauri/tauri.conf.json`：

```json
{
  "productName": "PearlTools",
  "version": "0.1.0",
  "identifier": "com.pearltools.app",
  "bundle": {
    "active": true,
    "targets": "all",
    "icon": ["icons/32x32.png", "icons/128x128.png", "icons/icon.icns", "icons/icon.ico"]
  }
}
```

- `targets: "all"` — 自动构建当前平台支持的所有格式
- 可改为指定格式，如 `"targets": ["msi", "nsis"]`

## 自动更新

应用集成 Tauri Updater，发布新版本后用户可在「设置」页检查并安装更新。

### 签名密钥

更新包必须用签名密钥签名，客户端用公钥校验，确保下载的安装包未被篡改。

- **公钥**：配置在 `src-tauri/tauri.conf.json` 的 `plugins.updater.pubkey`
- **私钥**：作为 GitHub Secret `TAURI_SIGNING_PRIVATE_KEY` 存储，CI 构建时通过环境变量注入
- **私钥密码**：作为 GitHub Secret `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` 存储

生成新密钥对：

```bash
pnpm tauri signer generate -w ~/.tauri/pearltools.key
```

### CI 发布流程

推送 `v*` tag 触发 `build.yml`，release job 顺序如下：

1. 下载三平台构建产物（含 `.exe`/`.dmg`/`.deb` 及对应 `.sig` 签名文件）
2. 创建 GitHub Release（草稿），`generate_release_notes` 自动生成 changelog
3. 读取各平台 `.sig` 签名 + Release body，用 `jq` 生成 `latest.json`（含真实签名与更新日志）
4. 上传 `latest.json` 到 Release

### 客户端检查

- **endpoint**：`https://github.com/nicett/pearltools/releases/latest/download/latest.json`
- 启动时静默检查一次，之后每 4 小时检查一次
- 发现新版本后，用户在「设置」页点击「立即更新」→ 弹出更新须知对话框（含 release notes + 下载进度）→ 确认后下载安装 → 重启

## 测试

```bash
# Rust（28 个测试套件）
cargo test --workspace

# Rust 代码检查
cargo clippy --workspace --all-targets

# 前端类型检查 + 构建
pnpm build
```

### 真实 API 烟测

需要环境变量的冒烟测试：

```bash
# SafeTrade（需要 API key）
SAFETRADE_API_KEY=xxx SAFETRADE_API_SECRET=xxx \
  cargo run -p pearl-exchange --example safetrade_smoke

SAFETRADE_API_KEY=xxx SAFETRADE_API_SECRET=xxx \
  cargo run -p pearl-exchange --example ws_smoke

# Pearl Fortune 矿池（无需鉴权）
cargo run -p pearl-mining --example pool_smoke
```
