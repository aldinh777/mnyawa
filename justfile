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
