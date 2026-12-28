[private]
default:
    @just --list

# Run the watch-only terminal wallet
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

# Build the self-contained watch-only browser page
browser-build:
    cargo build --locked -p mnyawa-browser --release --target wasm32-unknown-unknown
    cd apps/browser && (test -d node_modules/svelte || npm ci --ignore-scripts --no-audit --no-fund) && bun build.ts

# Serve the local build at http://127.0.0.1:4173 (build it first if missing)
browser:
    test -f apps/browser/dist/index.html || just browser-build
    python3 -m http.server 4173 --bind 127.0.0.1 --directory apps/browser/dist

# Exercise the actual bundled WASM with synthetic responses
browser-check: browser-build
    node apps/browser/test.mjs
    cd apps/browser && bun render-test.ts
