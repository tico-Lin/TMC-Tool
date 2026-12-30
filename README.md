# Project Chimera (`TMC-Tool`)

High-performance Technical Minecraft (TMC) Java Edition seed-finding suite written in Rust, with an optional CUDA backend, CLI runner, and Tauri desktop GUI.

## Architecture

This repository is organized as a Cargo workspace with three crates:

- **`crates/chimera-core`** — Core seed-finding engine:
  - 48-bit Java LCG implementation with runtime CPU vector dispatch (AVX-512 / AVX2 / scalar fallback)
  - Optional CUDA acceleration via the `cuda` feature
  - Structure, slime chunk, dungeon, stronghold, spawn, and biome scoring/search pipelines
  - Native `cubiomes` C bridge enabled by default via the `cubiomes-native` feature
- **`crates/chimera-cli`** — Command-line interface (`chimera`) providing `inspect` and `mine` subcommands.
- **`crates/chimera-gui`** — Desktop GUI built with Tauri v2 (`src-tauri`) + Vue 3 + TypeScript + Vite + Tailwind CSS.

## Supported Minecraft Java Edition Versions

Defined in `crates/chimera-core/src/features/version.rs`:

- `1.12.2`
- `1.16.5`
- `1.18.2`
- `1.20.4`
- `1.21` *(default)*

## Build & Optional Acceleration Flags

### Rust Core & CLI

```bash
# Debug build (core + CLI)
cargo build --workspace --exclude chimera-gui

# Release build (CLI binary)
cargo build --release -p chimera-cli
```

### Optional AVX2 Codegen (`cubiomes` C library)

By default, `crates/chimera-core/build.rs` does **not** force `-mavx2` / `/arch:AVX2` so builds remain portable across generic `x86_64` CPUs and CI runners. On AVX2-capable `x86_64` hosts, you can opt in via either the `simd-avx2` feature or environment variable:

```bash
# Option 1: Cargo feature
cargo build --release -p chimera-core --features simd-avx2

# Option 2: Environment variable
CHIMERA_ENABLE_AVX2=1 cargo build --release -p chimera-cli
```

### Optional CUDA Backend

```bash
cargo build --release -p chimera-cli --features cuda
```

## Testing & Linting

```bash
# Check formatting
cargo fmt --check

# Run Clippy (core + CLI)
cargo clippy --workspace --exclude chimera-gui -- -D warnings

# Run tests (core + CLI)
cargo test -p chimera-core -p chimera-cli
```

## Frontend / GUI Development

Requires Node.js >= 22 (Vite 8). Run from `crates/chimera-gui`:

```bash
cd crates/chimera-gui

# Install dependencies cleanly
npm ci

# Typecheck and build frontend assets
npx vue-tsc --noEmit
npm run build

# Full Tauri desktop app
npm run tauri dev
npm run tauri build
```
