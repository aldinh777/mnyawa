[private]
default:
    @just --list

# Run the terminal wallet
run:
    cargo run --locked

# Build all workspace crates
build:
    cargo build --workspace --locked

# Run all tests or pass a Cargo test filter
[positional-arguments]
test *args:
    cargo test --workspace --locked "$@"

# Format Rust sources
fmt:
    cargo fmt --all

# Check formatting without changing files
fmt-check:
    cargo fmt --all -- --check

# Run Clippy with warnings treated as errors
lint:
    cargo clippy --workspace --all-targets --locked -- -D warnings

# Check required files and local documentation links
docs:
    python3 scripts/check_docs.py

# Run all workspace checks
check: fmt-check lint test docs

# Check live balance and price endpoints with public fixtures, never your profile
[positional-arguments]
providers *networks:
    MNYAWA_PROBE_NETWORKS="$*" cargo test --locked -p mnyawa-chains live_providers -- --ignored --nocapture

# Build the portfolio and experimental seed vault for disposable test wallets
browser-build:
    cargo build --locked -p mnyawa-browser --release --target wasm32-unknown-unknown
    cargo build --locked -p mnyawa-browser-vault --release --target wasm32-unknown-unknown
    cd apps/browser && (test -d node_modules/svelte && test -d node_modules/@fontsource-variable/dosis || npm ci --ignore-scripts --no-audit --no-fund) && bun build.ts

# Serve the browser build on all IPv4 interfaces
browser: browser-build
    python3 -m http.server 4173 --bind 0.0.0.0 --directory apps/browser/dist

# Exercise both WASM modules and onboarding with offline fixtures
browser-check: browser-build
    node scripts/brand-themes.mjs --check
    node apps/browser/test.mjs
    node apps/browser/seed-test.mjs
    cd apps/browser && bun render-test.ts
