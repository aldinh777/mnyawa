# Wallet flows

[Home](../README.md) · [Data model](STORAGE.md) · [Tests](TESTING.md)

## Onboarding and portfolio

On first launch the terminal offers **Import watch-only address**. Confirming **Import and fetch** saves the address before requesting the native balance and USD quote. **Save offline** skips both requests. Reopening loads local snapshots. An explicit refresh requests both values for one account and never requests history. Quotes older than an hour are rejected on receipt. Cached quotes keep their original timestamps.

The review screen lists any backup that may receive the address or asset ID on failure. Saving offline never invokes either provider. Choosing Monero opens a price-only screen without an address field. Confirm to fetch the quote or go back to cancel.

Start with watch-only. Choose the network, validate the address locally and show it for confirmation. For later signing wallets, create or restore locally in a dedicated flow. Show the derivation path and address preview before saving. No RPC requests while the user types a secret. Never use past transaction activity to select addresses automatically.

Let users choose networks and tokens explicitly. An empty balance never hides a saved account. A balance-only lookup never requests history. Show an unavailable value with the last successful timestamp if available. Keep same-symbol tokens distinct. Wallet groups and pins affect presentation only.

### Portfolio value and performance

Show each holding’s balance, network, market price and value in the selected currency. Show portfolio totals with a breakdown by coin. Keep the last balance refresh and quote time visible. When offline, label cached values and identify holdings missing from a partial total.

Keep live pricing separate from balance refresh and history import. When the user enables live quotes, disclose the provider and the assets requested. Calculate values locally without sending addresses, balances or acquisition costs to the price provider.

Show profit or loss separately from market value. A holding with a price but no acquisition cost can contribute to market value while its profit or loss remains unknown. See [product goals](PRODUCT.md) for open calculation decisions.

## Receive and history

Show the network, full receive address, QR code, copy action and any required tag or memo. Open History from the selected asset's receive screen. Load local records immediately with no network traffic. Show 20 transactions per page ordered by time with a stable ID tie-breaker. Group multiple transfers in a transaction. Show the fee once in details and identify the payer when known.

## Import by hash

1. Show the selected network, account, asset filter and provider. Start with one unnumbered input. Typing in the last row adds one blank row. Permit pasting multiple newline-separated hashes. Keep a single trailing blank and a **Fetch hashes** button below the list.
2. On explicit submission trim whitespace and validate using the chain adapter. Preserve case for case-sensitive identifiers. Deduplicate the batch, persistent store and concurrent requests by network and canonical hash.
3. Reuse a complete local record to check another account or asset. Show an unrelated transfer as such. No RPC for an already saved hash. For existing incomplete data offer a separate explicit **Refresh details** action.
4. Fetch independent hashes with bounded concurrency. Confirm the selected network, returned hash and wallet involvement. Decode transfers, lifecycle and fee data. Store one transaction with all supported transfers, even when the view filters to one token. If an unrelated asset is stored, explain where to find it.
5. Commit each hash atomically. One failure leaves successful rows intact. Cancel stops queued work and leaves committed rows saved. Keep results tied to the original wallet if navigation changes.
6. **Clear completed** removes successful and previously saved rows from the form. History stays intact. Retry only corrected or selected failed entries.

| Row                           | Behavior                                                                            |
| ----------------------------- | ----------------------------------------------------------------------------------- |
| Green check · Imported        | Read-only after the database commit                                                 |
| Blue check · Already saved    | Read-only, no second fetch                                                          |
| Duplicate in this batch       | Follow the first result. Never declare a failed first request saved.                |
| Red cross · Could not import  | Editable with a specific reason underneath, including on mobile                     |
| Pending · Receipt unavailable | Show pending only if a matching transaction is known. Leave the actual fee unknown. |

Never scan entire addresses, request history during onboarding, poll imported transactions in the background or use sync to trigger history requests. A manual lookup discloses the requested hash to its provider. Explain this before the first request.

## Send and recovery

Validate network, recipient, asset identity, amount, spendable funds and any tag or memo. Review the exact recipient, amount, fee asset, estimate, maximum cost where applicable and transaction intent. Changes invalidate approval. Reauthenticate locally. Sign only what was approved.

Save a local send attempt before broadcast. Record its transaction identifier as soon as available. On a timeout retain the uncertain state across restarts. Offer a status check for that attempt. Never silently rebroadcast or assume failure. Replace estimated fees with verified actual fees in a separate field. A reverted transaction may still have a fee. Reuse the same transaction if the user later imports its hash.

## Interface conventions

Use compact dialogs with a dim backdrop, focus containment and focus restoration. On narrow screens support scrolling and touch without clipping errors or addresses. Pair colors with labels and icons. In the TUI provide keyboard navigation, clear cancel behavior and a visible network name throughout.
