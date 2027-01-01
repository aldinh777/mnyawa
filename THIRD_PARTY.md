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
| bech32, crossterm, data-encoding, monero-address, monero-epee, monero-wallet, ratatui | MIT |
| tempfile | MIT or Apache-2.0 |
| qrcode 0.14.1 | MIT or Apache-2.0 |

Before distributing binaries, bundle applicable copyright notices and license texts for the complete target-specific dependency graph. Include ring’s bundled ISC and Apache notices, Unicode data notices, the BSD notice for subtle and the MITNFA notice for hex_lit. Keep the MPL-2.0 source for option-ext available to recipients. Check platform-specific dependencies separately. This inventory describes the source workspace and is not a binary distribution notice bundle.

The Monero dependencies use the MIT license. Copyright (c) 2022–2025 Luke Parker and (c) 2025–2026 monero-oxide Developers. Include the [Monero Oxide license](https://github.com/monero-oxide/monero-oxide/blob/main/LICENSE) and the [curve25519-dalek BSD terms](https://github.com/dalek-cryptography/curve25519-dalek/blob/main/curve25519-dalek/LICENSE) in distributions.

The native contract adapter uses [starknet-crypto](https://github.com/xJonathanLEI/starknet-rs), [starknet-types-core](https://github.com/starknet-io/types-rs) and [crypto-bigint](https://github.com/RustCrypto/crypto-bigint). Include the types-core MIT copyright and license and applicable Apache-2.0 licenses and notices for Starknet and Lambdaworks dependencies. TON code hashes and Starknet class identifiers are public deployment parameters. Reference SDKs used for offline tests are not bundled.

## Browser

The brand wordmarks and identity board use outlines from Dosis. The browser serves the Latin variable WOFF2 file separately from [Fontsource Dosis](https://fontsource.org/fonts/dosis) under the SIL Open Font License 1.1. The build includes the copyright and license in `apps/browser/dist/licenses.txt`.

The [npm lockfile](apps/browser/package-lock.json) pins Svelte 5.60.2 (MIT). The same file includes the MIT notices for Svelte, clsx, esm-env and devalue. The lockfile also includes Apache-2.0 build dependencies aria-query and axobject-query. The remaining npm entries declare MIT. The watch-only browser Rust target excludes reqwest and bitcoin and uses the existing bech32 and bs58 libraries for Bitcoin address validation. The separate test worker uses the existing Rust vault and derivation dependencies listed above, including bitcoin and bip39. It includes the Monero scanner and excludes reqwest. The browser build bundles the [Monero Oxide and curve25519-dalek notices](apps/browser/monero-LICENSE.txt).

### Network logos

The [network icon sheet](brand/svg/network-icons.svg) uses [Web3Icons core 4.1.1](https://www.npmjs.com/package/@web3icons/core/v/4.1.1) (MIT). The logos use the background network variants except for Solana and Internet Computer (branded), and Monero, Zcash and Kaspa (token backgrounds). Hyperliquid and HyperEVM share the HyperEVM mark with contrasting colors. The sheet uses circular backgrounds and local gradient IDs.

Ethereum and Dogecoin come from [Cryptocurrency Icons](https://github.com/spothq/cryptocurrency-icons) (CC0). Bitcoin Blake2b uses its [project icon](https://bitcoin-blake2b.org/media/logo.svg). Bittensor uses the [project header mark](https://bittensor.com/). The browser bundles the [notices and source credits](brand/network-icons-LICENSE.txt) in `licenses.txt`. Network marks identify their respective projects.

## Browser and terminal QR codes

[qrcode 0.14.1](https://github.com/kennytm/qrcode-rust) uses the following MIT license. Include it with distributions.

Copyright (c) 2016 kennytm

Permission is hereby granted, free of charge, to any person obtaining a copy of
this software and associated documentation files (the "Software"), to deal in
the Software without restriction, including without limitation the rights to
use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software is furnished to do so,
subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS
FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER
IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN
CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
