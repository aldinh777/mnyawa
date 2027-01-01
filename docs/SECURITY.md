# Security and privacy

[Home](../README.md) · [Architecture](ARCHITECTURE.md) · [Acceptance tests](TESTING.md)

Threats include malicious RPCs, deceptive token metadata, injected web content, compromised peers, lost devices, clipboard substitution, replayed requests and interrupted writes. Treat the browser origin, native vault, UI, remote network and paired devices as separate trust boundaries.

See the experimental [browser seed wallet security limits](BROWSER-SECURITY.md).

## Custody gates

- Start watch-only. Before enabling custody, document the vault, authenticated encryption, key derivation, entropy, lock and recovery design for each platform. Use maintained audited libraries and platform primitives. Review the [OWASP key management guidance](https://cheatsheetseries.owasp.org/cheatsheets/Key_Management_Cheat_Sheet.html).
- Generate secrets only inside an approved local flow. Minimize copies and lifetime. Clear sensitive form state on exit. Do not put recovery material in SQLite, ordinary preferences, URLs, shell arguments, diagnostic reports, telemetry or peer messages.
- Require explicit local authorization for secret reveal, export, signing, pairing and changing security settings. Lock on the configured timeout and handle background transitions. Refuse sensitive operations if secure storage or authentication fails.
- Verify recovery offline with disposable test accounts before inviting real deposits. Explain which backup restores keys and which restores only data. A reset must never silently overwrite unreadable keys. Refer users to [wallet security basics](https://ethereum.org/en/security/).
- Keep browser signing disabled until origin isolation, dependency integrity, storage persistence, backup, script injection and key handling have independent review. Ship no third-party analytics or remote scripts on wallet screens.

## Input and transaction gates

- Parse addresses and payment requests with the selected chain adapter. Enforce encoding, checksums where applicable, network, decimals, size, memo and tag rules. Never automatically open a link in a scanned payload.
- Verify the endpoint's network before sensitive operations. Validate response sizes, identifiers, receipt linkage, amounts and event origin. Mark provider claims accurately. A matching network ID alone cannot establish provider honesty.
- Display full recipient, asset and contract, requested operation, fee asset and network before signing. Bind approval to a single immutable review. Reject mismatches, stale approvals and unsupported calls. Never sign data received through peer sync.
- Keep data local until the user requests a network action or opts into peer sync. Show the provider and disclosure. Avoid public addresses, hashes and peer identifiers in logs. Strip credentials from errors. Disable hidden fallback to third-party services.
- Lock production releases behind dependency and license review, platform-specific recovery tests, signed builds and an independently reviewed update path.

## When something goes wrong

| Event                                 | Required behavior                                                                    |
| ------------------------------------- | ------------------------------------------------------------------------------------ |
| Wrong password or unreadable vault    | Preserve the existing vault and report the failure                                   |
| Wrong network or inconsistent receipt | Reject the result and leave known state intact                                       |
| Unknown send result                   | Preserve the attempt, block accidental repeats and allow a targeted check            |
| Lost peer                             | Revoke future access and explain remaining local copies                              |
| Storage full or migration interrupted | Roll back, keep the previous database and offer recovery                             |
| Suspected security defect             | Stop the affected release path and report privately with redacted reproduction steps |

Before public release designate a private reporting channel. Never request a user's seed phrase, live database or backup to reproduce a defect.

## Experimental terminal vault

Use disposable test phrases only. This implementation has no independent security review. Redirected prompts stay watch-only. The interactive terminal generates or imports English BIP39 phrases with an empty passphrase. The vault password protects the local file and has no effect on address derivation.

[Terminal seed creation](FLOWS.md#terminal-seed-creation) uses 16 bytes of OS randomness for 12 words. The grid starts masked. Three distinct, randomly chosen positions must be verified before the encrypted vault is written. Creation offers no clipboard action. Esc or timeout discards the pending wallet. Terminal recordings may retain displayed words.

The [vault](../crates/wallet/src/watch/vault.rs) stores encrypted BIP39 entropy, enough to reconstruct the words. Each new or imported wallet draws a 16-byte salt and a 24-byte nonce from the OS. Argon2id v1.3 derives a 32-byte key with 64 MiB, three passes and one lane. [XChaCha20-Poly1305](https://docs.rs/chacha20poly1305/latest/chacha20poly1305/) authenticates the length and padded entropy with associated data `Mnyala vault v1`. The file `vault-v1-<hex salt>.bin` contains the nonce, 33 bytes of ciphertext and a 16-byte tag. See [password storage guidance](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html). A copied vault permits offline password guesses. There is no OS keychain or password reset.

For a fresh terminal profile, the first saved seed wallet sets the password for every group. Later creations and imports authenticate against the first remaining seed vault locally and discard the decrypted buffer immediately. Each wallet still has an independent salt, nonce and encrypted file. If the first vault is missing or damaged, creation and import fail closed. Removing the last seed wallet lets the next seed wallet set a new password. Watch-only wallets require no password. Existing separately encrypted wallets keep their original passwords. There is no automatic reset or re-encryption.

Hiding balances masks the terminal portfolio for the session. The local profile contains public addresses, balances and USD prices in plaintext. Anyone with file access can read or alter these values. Cached readings may be stale. For TON and Starknet, the terminal derives public addresses for fixed deployment parameters. It does not check deployment, current ownership or signer permissions. Offline proofs are disabled for these contracts.

For the browser see [browser scan controls](BROWSER-SECURITY.md#current-controls). Each manual terminal Monero scan unlocks the vault once. The local scan workers share access to spend and view keys to identify receipts and compute key images until completion or cancellation. An authorized scan continues when you switch windows. Pausing or quitting cancels the worker. Pending requests may delay cleanup. Download workers receive only the node client and public chain information. The node sees the IP address, timing and requested block range. Requests exclude wallet addresses, key images and keys. The terminal trusts the node’s view of the chain. Opening the wallet fetches a public XMR price without scanning.

The profile exposes the primary address, balance and presence and size of the encrypted checkpoint. The cache key is SHA3-256 over the fixed label `Mnyala Monero mainnet scan v1`, the vault salt and decrypted entropy. XChaCha20-Poly1305 uses a fresh random 24-byte nonce per checkpoint and the primary address as associated data. Authentication detects modified ciphertext. A local attacker can still replace a checkpoint with an older valid copy or edit public readings.

[Terminal seed export](FLOWS.md#terminal-seed-export) requires a fresh password for the highlighted wallet. The decrypted mnemonic stays in memory for up to 120 seconds. Masking hides the words without locking the view. Explicit copy sends plaintext through the clipboard helper’s standard input. Locking cannot revoke clipboard copies, terminal recordings or screenshots. Switching windows and resizing preserve the reveal setting during both creation and export. Press **u** to mask them before switching.

Secret input fields are hidden. Switching tabs or windows preserves unfinished seed phrases and passwords in memory. Esc, exit and 120 seconds of inactivity clear secret entry state. The TUI clears its phrase and password buffers before allowing network checks. Each proof and each manual address derivation requires fresh authorization. The address preview holds only public data. Saving an imported wallet empty from the preview sends no discovery requests. Confirmed discovery scans, implicit NEAR additions and explicit name checks disclose the NEAR public key to FastNEAR and candidate names to NEAR RPC providers. Names stay watch-only even after full access verification. No unlocked session persists. Zeroization is best effort. Terminal input buffers, clipboard managers, swap, crash dumps and library temporaries may retain copies. Public addresses, paths, proofs and challenges can appear in terminal scrollback. Keep an offline phrase backup. To restore after losing the password, use a fresh profile and the original words. This cannot restore labels or excluded addresses.

### Proof verification

Rebuild the UTF-8 statement from four lines separated by LF, with no trailing newline. Use the literal `Mnyala ownership proof v1`, network slug, exact public address and public challenge, in that order. Require a fresh challenge. Verify the public key maps to the reviewed address with the [selected encoding](CHAINS.md#terminal-bip39-paths). For Taproot apply the BIP86 tweak to the internal key. For Cardano verify the payment credential only.

The terminal displays the public key and signature in hex. Secp256k1 uses a compressed key and compact ECDSA over SHA-256 of the statement. Ed25519 signs the statement bytes directly. Sr25519 uses context `mnyawa`. These are application-specific proofs. No transaction construction, arbitrary message signing, secret export or broadcast is available.
