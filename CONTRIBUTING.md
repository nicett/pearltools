# Contributing to PearlTools

Thanks for your interest in contributing!

## Development Setup

**Prerequisites:** Rust, Node.js 22+, pnpm

```bash
pnpm install
cargo build
```

## Running

```bash
pnpm tauri dev     # development mode
pnpm tauri build   # production build
```

## Testing

```bash
cargo test --workspace           # Rust tests
pnpm build                       # TypeScript type-check
```

## Code Style

- **Rust:** `cargo clippy --workspace --all-targets` before committing
- **TypeScript:** `tsc -b` for type checking (strict mode enabled)

## Pull Requests

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Ensure tests pass (`cargo test --workspace`)
5. Submit a PR with a clear description

## Commit Messages

Follow conventional commits:
- `feat:` — new feature
- `fix:` — bug fix
- `docs:` — documentation
- `refactor:` — code restructure
- `chore:` — maintenance