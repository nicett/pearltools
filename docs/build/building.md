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

本项目是 Cargo workspace，构建产物位于仓库根目录的 `target/release/bundle/`。

Tauri 构建是**平台原生**的——在哪个系统上运行，就生成该系统的安装包。

### Windows

产物：
- `target/release/bundle/msi/PearlTools_<version>_x64_en-US.msi` — MSI 安装包
- `target/release/bundle/nsis/PearlTools_<version>_x64-setup.exe` — NSIS 安装程序
- `target/release/PearlTools.exe` — 便携版（无需安装）

**便携版打包**：

```powershell
$version = "<version>"
$dist = "PearlTools-Portable-v$version"
New-Item -ItemType Directory -Force -Path $dist
Copy-Item "target/release/PearlTools.exe" $dist
Compress-Archive -Path $dist -DestinationPath "$dist.zip" -Force
Remove-Item -Recurse $dist
```

便携版需要系统已安装 [WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/)（Windows 10/11 通常已预装）。

### macOS

产物：
- `target/release/bundle/dmg/PearlTools_<version>_aarch64.dmg` — Apple Silicon DMG
- `target/release/bundle/macos/PearlTools.app` — 应用包
- `target/release/bundle/macos/PearlTools.app.tar.gz` 及 `.sig` — Tauri 自动更新包

Universal Binary（Intel + Apple Silicon）：
```bash
pnpm tauri build --target universal-apple-darwin
```

### Linux

产物：
- `target/release/bundle/deb/pearltools_<version>_amd64.deb` — Debian/Ubuntu
- `target/release/bundle/rpm/pearltools-<version>-1.x86_64.rpm` — Fedora/RHEL
- `target/release/bundle/appimage/pearltools_<version>_amd64.AppImage` 及 `.sig` — 通用 AppImage/自动更新包

## CI/CD

本项目使用 GitHub Actions 自动构建三平台版本。详见 `.github/workflows/build.yml`。

构建配置位于 `src-tauri/tauri.conf.json`：

```json
{
  "productName": "PearlTools",
  "version": "<version>",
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

推送 `v*` tag 触发 `build.yml`，流程如下：

1. 校验 tag 与 npm、Tauri、Cargo/Cargo.lock、CHANGELOG 和中英文 README 版本一致，运行 Rust/前端测试与构建
2. 构建三平台手动安装包和更新包：Windows `.exe`、macOS `.app.tar.gz`、Linux `.AppImage`，并保留 DMG/DEB
3. 严格检查每个必需产物和 `.sig`；缺失或空签名会立即终止发布
4. 创建 GitHub Release 草稿，`generate_release_notes` 生成 Release body
5. 用三平台真实签名与对应更新包 URL 生成并校验 `latest.json`；上传成功后才将草稿转为正式 Release

### 版本发布清单

1. 同步更新 `package.json`、`src-tauri/tauri.conf.json`、`Cargo.toml` 的版本，并让 Cargo 更新 `Cargo.lock`
2. 在 `CHANGELOG.md` 顶部增加带日期的新版本记录
3. 同步中英文 README 版本徽章以及发布/构建文档
4. 运行 `pnpm verify:release`、`pnpm test --run`、`pnpm build` 和 `cargo test --workspace -- --test-threads=1`
5. 确认发布提交后再创建完全匹配的 `v<version>` tag；不要重用已有 tag

### 客户端检查

- **endpoint**：`https://github.com/nicett/pearltools/releases/latest/download/latest.json`
- 启动时静默检查一次，之后每 4 小时检查一次
- 发现新版本后，用户在「设置」页点击「立即更新」→ 弹出更新须知对话框（含 release notes + 下载进度）→ 确认后下载安装 → 重启

## 测试

```bash
# Rust
cargo test --workspace

# Rust 代码检查
cargo clippy --workspace --all-targets

# 前端类型检查 + 构建
pnpm build

# 前端回归测试 + 发布元数据校验
pnpm test --run
pnpm verify:release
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
