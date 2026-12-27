# Third-party dependencies

The Rust workspace resolves dependencies through [Cargo.lock](Cargo.lock). The initial Linux build uses the following direct dependencies.

| Packages | Declared license choices |
| --- | --- |
| bitcoin | CC0-1.0 |
| blake2, bs58, crc32fast, dirs, hex, num-bigint, reqwest, serde, serde_json, sha3 | MIT or Apache-2.0 |
| bech32, crossterm, data-encoding, ratatui | MIT |
| tempfile | MIT or Apache-2.0 |

Before distributing binaries, bundle applicable copyright notices and license texts for the complete target-specific dependency graph. Include ring’s bundled ISC and Apache notices, Unicode data notices, the BSD notice for subtle and the MITNFA notice for hex_lit. Keep the MPL-2.0 source for option-ext available to recipients. Check platform-specific dependencies separately. This inventory describes the source workspace and is not a binary distribution notice bundle.
