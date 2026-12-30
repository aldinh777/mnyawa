# Development guide

[Home](../README.md) · [Architecture](ARCHITECTURE.md) · [Acceptance tests](TESTING.md)

## Today

The workspace pins Rust 1.100.0 with rustfmt and Clippy. Run `just run` or `cargo run --locked` for the terminal wallet. After fetching dependencies, Cargo can build offline. Cargo’s offline flag affects dependency downloads only. The interactive terminal requests balances and prices on wallet open, switch, confirmed import and **r**. Use a disposable profile for development. The TUI uses up to four concurrent requests for asset updates and never polls on a timer.

The domain crate defines exact atomic amounts. The chains crate validates addresses, builds HTTPS requests and decodes provider responses. The wallet crate manages the local watch profile. Use a dedicated temporary directory via `MNYAWA_DATA_DIR` for manual development with synthetic accounts.

Linux dependency license review uses `cargo metadata --locked --format-version 1 --filter-platform x86_64-unknown-linux-gnu`. See [dependency notices](../THIRD_PARTY.md).

Use Python 3.9+ for the documentation check. From the project root run `python3 scripts/check_docs.py`. No wallet, RPC access, Git checkout or dependency installation is needed for this check.

Use the [product goals](PRODUCT.md) for future pricing preferences and cost accounting. Current watch-only quotes are on-demand USD snapshots.

## Browser development

Install Clang with a wasm32 backend for secp256k1. The build emits separate public bridge and vault modules. The Cargo `browser` profile optimizes for size, links across crates and strips symbols. This can slow rebuilds and makes binary debugging harder. Keep `licenses.txt` alongside `index.html` for the frontend and font notices. Seed setup requires writable IndexedDB and a vault worker. Use disposable test wallets only. Do not publish the build.

Install the pinned Rust toolchain and run `rustup target add wasm32-unknown-unknown` at the repository root. The browser build uses npm with [one lockfile](../apps/browser/package-lock.json) for Svelte 5.60.2 and Bun for bundling. Tested locally with Bun 1.5.0, Node 26.15.1 and npm 12.2.3.

- Run `just browser-build` for unminified browser assets. It builds Rust WASM, installs missing frontend dependencies and writes HTML, JavaScript, CSS, SVGs, Dosis and both WASM modules to `apps/browser/dist/`. Serve the whole directory over HTTP or HTTPS. The page pins the hashes of `app.js`, its modules, stylesheets and shared SVG sprite. Run it again after edits. After lockfile changes run `npm ci --ignore-scripts` in `apps/browser`.
- `just browser-build-prod` minifies the app, vault worker and styles in the same output directory. Both builds use the same optimized WASM modules.
- `just browser` rebuilds and serves the unminified build on `0.0.0.0:4173` with the [Python development server](../scripts/browser_server.py). It serves only the files listed in `TYPES`, skips gzip for WOFF2 and checks ETags on reload. Restart the server after changing its file list. Open [localhost](http://127.0.0.1:4173) or use the host’s LAN IP. Each origin has separate storage. LAN HTTP supports setup but cannot protect the page against tampering.
- `just browser-check` rebuilds and runs offline portfolio and vault fixtures and a Svelte render check. Run this separately from `just check`.

## Proposed SQLite and transaction milestone

**Prove one portfolio can track assets across networks offline.** Start with synthetic watch-only accounts and balances from two distinct chain families. This task needs no keys, live network, account signup or signing code.

1. Extend the workspace with two fixture adapters, SQLite storage and an integration test.
2. Add a typed transaction hash alongside the existing network and asset IDs. Follow the [storage contract](STORAGE.md). Create versioned migration 001 and enable foreign keys on every connection.
3. Save and reopen the portfolio. Verify that same-symbol assets on different networks keep their own balances. Add a synthetic transaction with two transfers on one network. Count provider calls. The [worked example](STORAGE.md) illustrates fee assertions for Ethereum.
4. Import the hash for the watched account. Close the database, reopen it and import the same hash again. Expect one transaction, two transfers, one fee and zero additional RPC requests.
5. Simulate a write failing after the first transfer. Verify complete rollback, retry and unchanged existing records. Add the real workspace commands here once tested.

## Proposed milestones

| Stage                 | Outcome the user can verify                                                                                            | Exit condition                                                                 |
| --------------------- | ---------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------ |
| 0 · Offline portfolio | View saved balances across networks and import a synthetic transaction                                                 | Asset identity, restart, duplicate and rollback tests pass                     |
| 1 · Read-only wallet  | Track watch addresses across portfolio networks, refresh balances explicitly, receive and batch import where supported | Terminal and desktop show identical fees and states, including offline results |
| 2 · Platform parity   | Use the same records on Android and a browser                                                                          | Each client passes storage, restart and privacy checks locally                 |
| 3 · Custody           | Create or restore, lock, back up, recover and sign on an isolated test network                                         | Independent security review and recovery rehearsal on each signing platform    |
| 4 · Mainnet           | Enable individual capabilities on selected production networks                                                         | [Network gates](CHAINS.md) pass per feature and platform                       |
| 5 · Optional sync     | Pair two devices and reconcile offline changes                                                                         | [Sync tests](SYNC.md) pass, including revocation and duplicate delivery        |

Build stable record IDs and schema versions in stage 0. Additional chain families, swaps, staking, NFT galleries and automatic token discovery have no scheduled milestone. Automatic history discovery is outside the design.

## Tooling once implementation begins

Use Rust stable with rustfmt and Clippy. For the browser install the `wasm32-unknown-unknown` target. For Svelte choose a package manager and pin it with one lockfile. Follow [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for each native target. Record the versions actually tested. Keep platform SDKs optional for core development.

## Workspace checks

Run `just` to list recipes or `just check` to run the checks below plus `python3 scripts/check_docs.py`. Use `just test` for the full suite or `just test formats_base_units` to filter by test name.

```sh
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

Check browser-compatible crates separately against WASM. Add frontend lint, type checks, UI tests and native builds as their manifests land. Exclude native-only dependencies from the browser build. Never claim an unrun platform passed.

## Release preparation

Record architecture decisions with the problem, alternatives, privacy impact, chosen behavior and a test. Review dependencies, licenses, signing identity, update verification, supported feature matrix, recovery guide and rollback strategy. Version database and sync protocol changes independently of app releases. Preserve the last working data until migrations and recovery are verified.
