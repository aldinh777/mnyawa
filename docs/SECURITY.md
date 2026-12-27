# Security and privacy

[Home](../README.md) · [Architecture](ARCHITECTURE.md) · [Acceptance tests](TESTING.md)

Threats include malicious RPCs, deceptive token metadata, injected web content, compromised peers, lost devices, clipboard substitution, replayed requests and interrupted writes. Treat the browser origin, native vault, UI, remote network and paired devices as separate trust boundaries.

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
