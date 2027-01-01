# Architecture

[Home](../README.md) · [Storage](STORAGE.md) · [Security](SECURITY.md)

Each device owns its wallet state. The shared Rust application layer exposes operations such as preview import, import hash, review send and pair device. A local runtime supplies storage, network access and keys. There is no required wallet HTTP server.

| Client          | Proposed interface              | Runtime and storage                                                              |
| --------------- | ------------------------------- | -------------------------------------------------------------------------------- |
| Desktop         | Svelte in Tauri 2               | Native Rust, SQLite, OS-backed secret storage                                    |
| Android         | Shared Svelte views in Tauri 2  | Native Rust, SQLite, platform keystore adapter                                   |
| Browser         | Svelte, served as static assets | Rust WASM, worker-hosted SQLite WASM with OPFS, separate browser security review |
| Terminal        | Ratatui, command name `mnyawa`  | Native Rust, SQLite and native key storage                                       |

## Current browser client

[The browser app](../apps/browser/src/App.svelte) uses Svelte 5 and IndexedDB for public holdings and encrypted seed vaults. SQLite with OPFS remains a proposal. The [Rust WASM bridge](../apps/browser/src/lib.rs) validates records, chooses requests and processes responses using the chain adapters. Browser fetch returns raw response text so Rust can parse exact amounts. Both clients use shared Rust name validation, balance formatting and exact USD totals. The browser bridge groups EVM accounts within each wallet and validates profile edits before IndexedDB writes. The HTML embeds the boot icon, loader styles, page background and wallet flame symbol. The browser loads brand variables, base rules and component styles from `app.css`, all palettes from `themes.css`, and preloads Dosis. The browser fetches `app.js` alongside the stylesheets. The deferred script runs after HTML parsing and stylesheet loading. Its integrity attribute and the page’s script policy pin the same SHA-256 hash. If either fails, the page shows a reload message. Svelte renders the wallet drawing from the app bundle only on the welcome screen. The page loads two same-origin modules through the [WASM loader](../apps/browser/src/wasm.js). The core loads in parallel with the IndexedDB read. Svelte can show onboarding early when the local profile has no accounts or groups. An empty wallet still has a group and waits for validation. Rust validates the profile before wallet controls become available. The vault starts loading and compiling in the background as soon as the core is ready. Seed forms share that request and retry a failed preload. Each operation passes the compiled module to a fresh worker with its own memory. External connections remain limited to registry providers. No proxy, signing or automatic polling is involved.

A manual browser Monero scan keeps a [vault session](../apps/browser/vault/src/monero.rs) in one dedicated worker until pause, failure or completion. The worker fetches bounded batches. Rust shares the [wire format](../crates/chains/src/monero/wire.rs) and ordered balance accounting with the terminal. The [browser scanner](../crates/chains/src/monero/browser.rs) yields between blocks for progress and cancellation. The page acknowledges each encrypted checkpoint after the IndexedDB transaction commits.

## Workspace layout

The workspace contains `crates/domain`, `crates/chains`, `crates/wallet` and the [Ratatui terminal client](../apps/tui/src/tui/mod.rs) in `apps/tui`. Crossterm handles input, paste events and terminal mode. Redirected streams use line prompts. Terminal watch profiles currently use a versioned JSON file. Shared [derivation](../crates/chains/src/recovery.rs) constructs addresses and domain-specific ownership proofs. The [terminal vault](../crates/wallet/src/watch/vault.rs) handles password encryption, bounded balance checks, saving and one-operation unlock. A password allows a portable local vault but exposes offline password guessing if files are copied. Piped prompts stay watch-only. The experimental [vault worker](../apps/browser/vault/src/lib.rs) uses [shared encryption](../crates/wallet/src/seal.rs) and exposes only seed setup, verification, reveal, contract choices, receiving addresses and public import scan candidates. It has no signing or provider interface. The tree below shows the proposed architecture as the project grows.

```text
crates/
  domain/       typed identities, exact amounts, transfer and fee rules
  wallet/       use cases, permissions, confirmation and state transitions
  chains/       adapters by protocol family and network capabilities
  storage/      migrations, record queries and atomic writes
  vault/        local key operations and lock lifecycle
  sync/         pairing, changes, conflicts and protocol versions
apps/
  ui/           shared Svelte screens and typed client bindings
  native/       Tauri commands and platform services
  browser/      WASM bindings, browser worker and storage adapter
  tui/          terminal rendering and input
fixtures/       synthetic, public, versioned protocol examples
```

This is a layout proposal. Add a crate when there is a working consumer. Keep platform imports out of the domain. Share the database schema and behavior tests even when drivers differ.

## Boundaries

1. A client sends typed input. Rust validates it again at the boundary. The selected account and network travel with every operation.
2. A use case checks permissions and capabilities, then calls an adapter. The adapter validates the remote network and response. No UI parses receipts or picks a fee currency.
3. Storage writes complete records in one transaction. The UI reads a projection and receives structured errors. The sync service reads only changes allowed by the user's sharing settings.
4. The vault returns only the result of an authorized operation. Viewing, importing and peer sync never require signing permission. Keep secret export behind a dedicated local flow.

## Platform constraints

- **Browser.** Check that IndexedDB accepts writes before creating a profile. [SQLite WASM persistence](https://sqlite.org/wasm/doc/trunk/persistence.md) has different worker and isolation requirements for different drivers. Choose one after a compatibility test. [Clearing site data can remove OPFS files](https://developer.mozilla.org/en-US/docs/Web/API/File_System_API/Origin_private_file_system). Explain this before setup. A failed persistence check blocks durable profile creation. Never silently fall back to an ephemeral vault.
- **RPC access.** A browser endpoint may reject cross-origin requests. Offer a compatible endpoint and show what data leaves the device. No silent proxy. Use explicit timeouts and bounded concurrency.
- **Native clients.** Restrict [Tauri capabilities](https://v2.tauri.app/security/capabilities/) to the commands each view needs. Coordinate writers on one profile. Start with one writer per profile and a clear busy message for concurrent launches.
- **Offline.** Show saved history and the age of cached balances. Disable live actions with an explanation. Reconnection alone never sends funds, retries an import or scans history.
- **Local deletion.** Removing a profile from one device must not silently erase peers. Describe exactly what will be removed before the user confirms.
