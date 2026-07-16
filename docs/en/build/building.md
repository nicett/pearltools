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

This project is a Cargo workspace, so build artifacts are located at `target/release/bundle/` in the repository root.

Tauri builds are **platform-native** — the package produced matches the system you run the build on.

### Windows

Artifacts:
- `target/release/bundle/msi/PearlTools_<version>_x64_en-US.msi` — MSI installer
- `target/release/bundle/nsis/PearlTools_<version>_x64-setup.exe` — NSIS installer
- `target/release/PearlTools.exe` — Portable (no installation needed)

**Portable packaging**:

```powershell
$version = "<version>"
$dist = "PearlTools-Portable-v$version"
New-Item -ItemType Directory -Force -Path $dist
Copy-Item "target/release/PearlTools.exe" $dist
Compress-Archive -Path $dist -DestinationPath "$dist.zip" -Force
Remove-Item -Recurse $dist
```

The portable version requires [WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) to be installed (usually pre-installed on Windows 10/11).

### macOS

Artifacts:
- `target/release/bundle/dmg/PearlTools_<version>_aarch64.dmg` — Apple Silicon DMG
- `target/release/bundle/macos/PearlTools.app` — App bundle
- `target/release/bundle/macos/PearlTools.app.tar.gz` and `.sig` — Tauri updater bundle

Universal Binary (Intel + Apple Silicon):
```bash
pnpm tauri build --target universal-apple-darwin
```

### Linux

Artifacts:
- `target/release/bundle/deb/pearltools_<version>_amd64.deb` — Debian/Ubuntu
- `target/release/bundle/rpm/pearltools-<version>-1.x86_64.rpm` — Fedora/RHEL
- `target/release/bundle/appimage/pearltools_<version>_amd64.AppImage` and `.sig` — Universal AppImage/updater bundle

## CI/CD

This project uses GitHub Actions for automated multi-platform builds. See `.github/workflows/build.yml`.

Build configuration is in `src-tauri/tauri.conf.json`:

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

Pushing a `v*` tag triggers `build.yml`. The workflow runs as follows:

1. Verify that the tag matches npm, Tauri, Cargo/Cargo.lock, CHANGELOG, and both README versions; run Rust/frontend tests and the frontend build
2. Build manual installers and updater bundles for all platforms: Windows `.exe`, macOS `.app.tar.gz`, and Linux `.AppImage`, while retaining DMG/DEB installers
3. Strictly require every expected artifact and non-empty `.sig`; abort the release if anything is missing
4. Create a draft GitHub Release and generate its Release body
5. Generate and validate `latest.json` with the three real signatures and matching updater bundle URLs; publish the draft only after the manifest upload succeeds

### Release Checklist

1. Update `package.json`, `src-tauri/tauri.conf.json`, and the workspace version in `Cargo.toml`; let Cargo update `Cargo.lock`
2. Add a dated release section at the top of `CHANGELOG.md`
3. Synchronize the version badges in both READMEs and update release/build documentation
4. Run `pnpm verify:release`, `pnpm test --run`, `pnpm build`, and `cargo test --workspace -- --test-threads=1`
5. Create the exact matching `v<version>` tag only after the release commit is ready; never reuse an existing tag

### Client Check

- **endpoint**: `https://github.com/nicett/pearltools/releases/latest/download/latest.json`
- Silently checks once on startup, then every 4 hours
- When a new version is found, the user clicks **Update Now** on the Settings page → an update notice dialog appears (with release notes + download progress) → confirm to download and install → restart

## Testing

```bash
# Rust
cargo test --workspace

# Rust linting
cargo clippy --workspace --all-targets

# Frontend type check + build
pnpm build

# Frontend regression tests + release metadata verification
pnpm test --run
pnpm verify:release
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
