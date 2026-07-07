# Build Guide

Detailed multi-platform build and packaging instructions.

## Prerequisites

- Node.js 22+ and pnpm 10+
- Rust 1.77+
- Linux: `webkit2gtk-4.1-dev`, `librsvg2-dev`, `libsoup-3.0-dev` (see [Tauri Prerequisites](https://v2.tauri.app/start/prerequisites/))

## Start Development

```bash
pnpm install
pnpm tauri dev
```

### Frontend Only (No Tauri Shell)

```bash
pnpm dev
```

## Build Release

```bash
pnpm tauri build
```

Build artifacts are located at `src-tauri/target/release/bundle/`.

Tauri builds are **platform-native** — the package produced matches the system you run the build on.

### Windows

Artifacts:
- `src-tauri/target/release/bundle/msi/PearlTools_0.1.0_x64_en-US.msi` — MSI installer
- `src-tauri/target/release/bundle/nsis/PearlTools_0.1.0_x64-setup.exe` — NSIS installer
- `src-tauri/target/release/PearlTools.exe` — Portable (no installation needed)

**Portable packaging**:

```powershell
$version = "0.1.0"
$dist = "PearlTools-Portable-v$version"
New-Item -ItemType Directory -Force -Path $dist
Copy-Item "src-tauri/target/release/PearlTools.exe" $dist
Compress-Archive -Path $dist -DestinationPath "$dist.zip" -Force
Remove-Item -Recurse $dist
```

The portable version requires [WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) to be installed (usually pre-installed on Windows 10/11).

### macOS

Artifacts:
- `src-tauri/target/release/bundle/dmg/PearlTools_0.1.0_aarch64.dmg` — Apple Silicon DMG
- `src-tauri/target/release/bundle/macos/PearlTools.app` — App bundle

Universal Binary (Intel + Apple Silicon):
```bash
pnpm tauri build --target universal-apple-darwin
```

### Linux

Artifacts:
- `src-tauri/target/release/bundle/deb/pearltools_0.1.0_amd64.deb` — Debian/Ubuntu
- `src-tauri/target/release/bundle/rpm/pearltools-0.1.0-1.x86_64.rpm` — Fedora/RHEL
- `src-tauri/target/release/bundle/appimage/pearltools_0.1.0_amd64.AppImage` — Universal AppImage

## CI/CD

This project uses GitHub Actions for automated multi-platform builds. See `.github/workflows/build.yml`.

Build configuration is in `src-tauri/tauri.conf.json`:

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

- `targets: "all"` — Automatically builds all formats supported by the current platform
- Can be changed to specific formats, e.g., `"targets": ["msi", "nsis"]`

## Auto Update

The app integrates Tauri Updater. After a new version is released, users can check and install updates from the **Settings** page.

### Signing Keys

Update packages must be signed with a signing key; the client verifies them with a public key to ensure downloaded installers are not tampered with.

- **Public key**: configured in `plugins.updater.pubkey` of `src-tauri/tauri.conf.json`
- **Private key**: stored as GitHub Secret `TAURI_SIGNING_PRIVATE_KEY`, injected via environment variable during CI build
- **Private key password**: stored as GitHub Secret `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`

Generate a new key pair:

```bash
pnpm tauri signer generate -w ~/.tauri/pearltools.key
```

### CI Release Flow

Pushing a `v*` tag triggers `build.yml`. The release job runs as follows:

1. Download build artifacts from all three platforms (including `.exe`/`.dmg`/`.deb` and their `.sig` signature files)
2. Create a GitHub Release (draft); `generate_release_notes` auto-generates the changelog
3. Read each platform's `.sig` signature + Release body, generate `latest.json` via `jq` (with real signatures and release notes)
4. Upload `latest.json` to the Release

### Client Check

- **endpoint**: `https://github.com/nicett/pearltools/releases/latest/download/latest.json`
- Silently checks once on startup, then every 4 hours
- When a new version is found, the user clicks **Update Now** on the Settings page → an update notice dialog appears (with release notes + download progress) → confirm to download and install → restart

## Testing

```bash
# Rust (28 test suites)
cargo test --workspace

# Rust linting
cargo clippy --workspace --all-targets

# Frontend type check + build
pnpm build
```

### Real API Smoke Tests

Smoke tests requiring environment variables:

```bash
# SafeTrade (requires API key)
SAFETRADE_API_KEY=xxx SAFETRADE_API_SECRET=xxx \
  cargo run -p pearl-exchange --example safetrade_smoke

SAFETRADE_API_KEY=xxx SAFETRADE_API_SECRET=xxx \
  cargo run -p pearl-exchange --example ws_smoke

# Pearl Fortune mining pool (no auth required)
cargo run -p pearl-mining --example pool_smoke
```
