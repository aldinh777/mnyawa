# Browser seed wallet security limits

[Security](SECURITY.md) · [Storage](STORAGE.md) · [Test flows](FLOWS.md#experimental-browser-seed-wallets)

**Disposable test wallets only.** The browser vault has no independent review. Do not publish it or use it with real funds.

## Current controls

- The page requests the core at startup and preloads the vault module immediately after the core is ready, even for watch-only profiles. Preloading runs no seed operation. The static host can observe the timing of those requests. Module URLs include a build hash and no wallet data. The loader rejects redirects and checks SHA-256 integrity against the page. Where Cache Storage is available, it caches only the module binaries and checks their hashes again before reuse. These checks cannot protect against replacement of the page itself.
- The dedicated worker draws random bytes from browser Web Crypto for 128-bit BIP39 generation, a fresh salt and a nonce. The shared Rust vault uses the [terminal encryption parameters](SECURITY.md#experimental-terminal-vault). Only encrypted seed records enter the vault store.
- Every sensitive action requires the profile password. Further imports and creations verify it against the first retained vault. Each worker handles one operation. The page clears secret controls and terminates the worker after completion or cancellation. Secret inputs use transferred buffers outside the public JSON bridge.
- During backup confirmation the page keeps byte copies of the three requested words for live feedback and clears them when setup closes. The vault independently verifies the answers before saving.
- Generating, importing, unlocking and deriving run locally. Import also returns public index-0 candidates to the page for review. Starting the optional balance scan discloses public addresses to the listed providers and backups, and a public key and linked names to FastNEAR and NEAR RPC providers. Saving funded results triggers price requests. Manual address addition requires **Save and fetch**. Opening or switching wallets refreshes saved public holdings while locked. The worker exposes no signing, broadcast, ownership proof or Monero scan.
- Setup uses best-effort IndexedDB storage and verifies new records within the write transaction. Browsers can evict site data under storage pressure. Site deletion, device loss and browser profile loss can still erase every vault. Keep the words offline. There is no password reset.

## Remaining risks and release gates

Seed setup also works over LAN HTTP. A network attacker can replace the page or its embedded worker and capture passwords and recovery words. The page handles plaintext during entry and reveal. Theme transitions can briefly include visible words in browser animation snapshots. JavaScript strings, DOM state, input methods, extensions, password managers and browser memory may retain copies. Wiping is best effort. A compromised page or hosted update can capture words and passwords. A copied vault permits offline password guesses. Local attackers can also replace or roll back public metadata and encrypted records.

Use a separate loopback origin for development. The same static bundle can be assessed on a dedicated HTTPS test origin. Before any release, independently review hosting control, verified delivery and rollback, dependency integrity, CSP and framing headers, scripts, workers, injection resistance, authentication, key lifetime and recovery. Test quota exhaustion, interrupted migration, concurrent tabs, stale backups and hostile records. Rehearse offline recovery in a clean profile, document supported browser versions and resolve findings before product approval. No hosted deployment has been verified.
