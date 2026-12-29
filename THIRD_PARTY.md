# Third-party dependencies

The Rust workspace resolves dependencies through [Cargo.lock](Cargo.lock). The initial Linux build uses the following direct dependencies.

| Packages | Declared license choices |
| --- | --- |
| bitcoin, bip39 | CC0-1.0 |
| crypto-bigint, starknet-crypto, starknet-curve | MIT or Apache-2.0 |
| starknet-types-core | MIT |
| lambdaworks-math, lambdaworks-crypto | Apache-2.0 |
| argon2, chacha20poly1305, ed25519-bip32, getrandom, hmac, pbkdf2, sha2, zeroize | MIT or Apache-2.0 |
| curve25519-dalek, ed25519-dalek, schnorrkel | BSD-3-Clause |
| substrate-bip39 | Apache-2.0 |
| blake2, bs58, crc32fast, dirs, hex, num-bigint, reqwest, serde, serde_json, sha3 | MIT or Apache-2.0 |
| bech32, crossterm, data-encoding, monero-epee, monero-wallet, ratatui | MIT |
| tempfile | MIT or Apache-2.0 |

Before distributing binaries, bundle applicable copyright notices and license texts for the complete target-specific dependency graph. Include ring’s bundled ISC and Apache notices, Unicode data notices, the BSD notice for subtle and the MITNFA notice for hex_lit. Keep the MPL-2.0 source for option-ext available to recipients. Check platform-specific dependencies separately. This inventory describes the source workspace and is not a binary distribution notice bundle.

The native Monero dependencies use the MIT license. Copyright (c) 2022–2025 Luke Parker and (c) 2025–2026 monero-oxide Developers. Include the [Monero Oxide license](https://github.com/monero-oxide/monero-oxide/blob/main/LICENSE) and the [curve25519-dalek BSD terms](https://github.com/dalek-cryptography/curve25519-dalek/blob/main/curve25519-dalek/LICENSE) in distributions.

The native contract adapter uses [starknet-crypto](https://github.com/xJonathanLEI/starknet-rs), [starknet-types-core](https://github.com/starknet-io/types-rs) and [crypto-bigint](https://github.com/RustCrypto/crypto-bigint). Include the types-core MIT copyright and license and applicable Apache-2.0 licenses and notices for Starknet and Lambdaworks dependencies. TON code hashes and Starknet class identifiers are public deployment parameters. Reference SDKs used for offline tests are not bundled.

## Browser

The [npm lockfile](apps/browser/package-lock.json) pins Svelte 5.60.2 (MIT). The build embeds the MIT notices for Svelte, clsx, esm-env and devalue in the page. The lockfile also includes Apache-2.0 build dependencies aria-query and axobject-query. The remaining npm entries declare MIT. The watch-only browser Rust target excludes reqwest and bitcoin and uses the existing bech32 and bs58 libraries for Bitcoin address validation. The separate test worker uses the existing Rust vault and derivation dependencies listed above, including bitcoin and bip39. It excludes reqwest and the Monero scanner.
