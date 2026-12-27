# Mnyawa agent instructions

Work in the new project. Keep the previous Gem Wallet checkout and user wallet files untouched. Follow the user's current scope. A roadmap item is a proposal, not authorization to implement or publish it.

## Before editing

1. Read [README](README.md) and [Development](docs/DEVELOPMENT.md). Inspect the actual tree and available commands. Use version control status when available. Preserve unrelated work.
2. Read [Architecture](docs/ARCHITECTURE.md) for platform or dependency changes. For wallet work read [Security](docs/SECURITY.md) and the guide for the changed feature. Read [Chains](docs/CHAINS.md) before changing any provider, network or fee rule.
3. Identify the user-visible outcome, privacy boundary and smallest test that proves the change. Ask before resolving a material product or custody decision that these guides leave open.

## Rules for implementation

- Write original code and branding. Check dependency licenses and record required notices. Do not transplant code, assets, private fixtures or configuration from the old wallet.
- Rust owns parsing, address validation, fee accounting, signing policy and state transitions. Keep UI adapters thin. Use established libraries for cryptography and secure key storage.
- Keep the app usable without pairing or a hosted backend. Never introduce automatic address history scans, discovery on onboarding, periodic history polling or silent backfills. Explicit balance refresh and tracking the wallet's own pending sends have separate scopes.
- Identify each transaction by network and canonical hash. Preserve every transfer and distinguish unknown fees from confirmed zero. Never convert atomic amounts to floating point.
- Never ask for real secrets or use a real wallet for testing. Never print sensitive material in tool calls, traces, fixtures, logs, screenshots, analytics or tickets. Never send funds, publish builds or contact live services merely to test a change.
- Treat imported records, provider responses, peer updates, QR codes and webview messages as untrusted input. Peer records cannot sign, authorize spending or change trusted endpoints.
- Keep browser, native and terminal behavior consistent. Explain a platform gap in the UI. Follow the [brand guide](brand/Brand-guide.md) for user-facing text and assets.

## Before handing off

Use [Acceptance tests](docs/TESTING.md). Run applicable checks that exist and report exactly what ran, skipped or failed. Include a migration test for schema changes. Verify the failure path as well as success. Update the relevant guide and chain status with evidence. Never describe a planned command or mockup as working software. Review the final diff. Commit or push only on request.
