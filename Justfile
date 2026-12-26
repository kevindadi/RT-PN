# RT-PN unified build entry. Run `just` (or `just --list`) to see all recipes.
#
# Desktop application: native Zed GPUI workbench (`crates/rt-pn-gpui` + `crates/rt-pn-core`).
# Analysis engines (git submodules under engines/):
#   engines/prioritized-tpn  C++20 / CMake + Ninja / MSVC static -> ptpn CLI
#   engines/elf2tdg          Rust / cargo release                -> elf2tdg CLI
#
# Machine-local tool paths can be placed in .env.local (see .env.local.example).
# Scripts under scripts/ are dependency-free Node >= 20 ES modules.

set dotenv-load := true
set dotenv-filename := ".env.local"
set windows-shell := ["powershell.exe", "-NoProfile", "-NonInteractive", "-Command"]

default:
    @just --list

# Check the host toolchain and engine checkouts.
doctor:
    node scripts/env.mjs --check

# Write local VS Code CMake Tools presets for engine-only debugging.
vscode-setup:
    node scripts/vscode-cmake-setup.mjs

# Initialize the engine submodules and report the toolchain.
setup:
    node scripts/git-engines.mjs init
    node scripts/env.mjs --check

# Build both analysis engines.
engines:
    node scripts/engines.mjs

engine-ptpn:
    node scripts/engines.mjs ptpn

engine-elf2tdg:
    node scripts/engines.mjs elf2tdg

# Stage built engine CLIs into build/bin/.
stage: engines
    node scripts/stage-sidecars.mjs

# Run the native GPUI workbench in debug mode with staged engines.
dev: stage
    cargo run -p rt-pn-gpui

# Build the optimized release binary (target/release/rt-pn).
build: stage
    cargo build -p rt-pn-gpui --release
    node scripts/stage-sidecars.mjs

# Assemble the self-contained portable package and zip archive under dist/.
dist: build
    node scripts/package-portable.mjs

# Regenerate the build manifest only (build/versions.json + portable copy).
versions:
    node scripts/versions.mjs

# Run shared Rust core tests (engines, report indexer, P-TPN simulator, schema, layout).
test-core:
    cargo test --workspace

# Run engine unit and smoke tests.
test-engines:
    node scripts/test-engines.mjs

# Fast end-to-end smoke test through staged engine binaries (requires `just stage`).
e2e:
    node scripts/e2e.mjs

# Full verification suite: engine tests, workspace tests, and e2e smoke test.
test: test-engines test-core e2e

# Move both engine submodules to the heads of their tracked branches.
update-engines:
    node scripts/git-engines.mjs update

# Remove generated build outputs. Engine checkouts remain in place.
clean:
    node scripts/clean.mjs
