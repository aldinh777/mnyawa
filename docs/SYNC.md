# Optional device sync

[Home](../README.md) · [Storage](STORAGE.md) · [Security](SECURITY.md)

The goal is to set up a portfolio once and carry its data and settings across the owner’s devices. Two devices remain useful offline and converge on shared records after reconnecting. The protocol and transport are still proposals. Never synchronize open SQLite files or copy a signing vault as part of pairing.

## Sharing policy

| Data                                                                                                                      | Proposed treatment                                                               |
| ------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------- |
| Address book, wallet names, groups, pins, public watch addresses and token definitions                                    | Explicitly selected per peer and profile. Show a summary before pairing.         |
| Imported transactions, fee metadata and notes                                                                             | Optional record sync. Preserve provenance and label unverified peer data.        |
| Selected networks and assets, display currency and portfolio preferences                                                  | Share selected settings without enabling network requests on another device.     |
| Acquisition costs and related notes                                                                                       | Optional per profile. Preserve the original currency and flag conflicting edits. |
| Cached balances, fiat rates, pending broadcasts and lock state                                                            | Device-local. Sync never triggers an RPC or broadcast.                           |
| Recovery words, private keys, passphrases, vault references, authentication sessions, signed payloads and RPC credentials | Always excluded from the sync protocol                                           |
| Trusted endpoints, signing permissions, device trust and executable configuration                                         | Local decisions only                                                             |

Default to sharing nothing. A paired device receiving a public account gets watch access only. A user must separately establish signing access on each device.

## Proposed connection flow

1. Start pairing on an unlocked device. Display a short-lived single-use invitation. Never include wallet secrets, reusable credentials or transaction signing requests.
2. Use a reviewed authenticated pairing protocol. Verify the other device and matching confirmation information on both screens. Confirm scopes locally. Refuse expired, replayed or mismatched invitations.
3. Exchange supported versions and only the agreed history and metadata. Apply validated changes atomically. Acknowledge after durable storage. Resume from each peer's last acknowledged sequence after interruption.
4. Keep changes while offline. Attempt reconnection only for enabled peers. Offer a visible **Sync now** action and show the last successful sync, pending items and errors.
5. Revocation stops future sharing, invalidates the old session and excludes that device from future keys. Warn that already received data cannot be remotely erased.

Direct sync requires overlapping online time. An optional store-and-forward relay could queue encrypted changes when devices never overlap. Treat a relay as untrusted and disclose metadata exposure. Evaluate [WebRTC data channels](https://developer.mozilla.org/en-US/docs/Web/API/WebRTC_API/Using_data_channels) for browsers and compatible native implementations. A connection relay alone provides no durable offline mailbox. Browser and mobile suspension must be recoverable.

## Merge and failure cases

- Keep a durable outbox. Detect duplicate operations and missing sequence ranges. Retry delivery without duplicating history. Never use a wall clock alone to decide causality.
- Merge edits to different fields independently. For concurrent edits of the same note keep both versions for review. Preserve deletion markers until all relevant replicas acknowledge them or require a fresh snapshot.
- A peer cannot overwrite a locally verified receipt with a weaker record. Show conflicts and allow an explicit provider check. Ignore unsupported protocol versions safely.
- Enforce record limits and permissions on every incoming message. Reject secrets, executable content and undeclared fields. Treat data from a previously trusted peer as untrusted input.
- Test two offline edits, both delivery orders, repeated delivery, crash before acknowledgment, scope reduction, replay after revocation and a newly paired watch-only device. Assert identical shared records, unchanged local credentials and zero automatic provider calls.
