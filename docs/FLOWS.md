# Wallet flows

[Home](../README.md) · [Data model](STORAGE.md) · [Tests](TESTING.md)

## Onboarding and portfolio

On first launch the browser and interactive terminal offer **Create wallet**. The first group defaults to **Main**. Accept the suggested group, enter an existing name or type a new one. Give the wallet a name unique within that group. The only available source is **Watch Only**. Creating a group or wallet takes effect when you save its first address. Cancelling creates neither.

Press **g** to choose a group with the arrow keys and **Enter**. Switching groups opens the first wallet alphabetically. Press **e** to rename the current group across all its wallets. Use **Ctrl+U** to clear the name, **Enter** to save or **Esc** to cancel. Existing group names are rejected to prevent accidental merges. Renaming stays local. Switching to another wallet in the TUI requests its readings.

Press **w** to switch wallets, **n** to create another or **i** to import into the current wallet. Quick import on an empty profile uses **Main / Watch Only**. Piped prompts list each network entry separately and import into that default wallet.

In the browser, **g** and **w** focus the group and wallet menus. Select a group, then choose a wallet in that group. Use **Edit group** (**e**), **New wallet** (**n**) or **Add account** (**i**). Open a holding to view or copy its public address. Check **Refresh providers** before refreshing a row. The refresh button updates only that network immediately. The trash button lists all networks affected before deletion. Cancel with **Back**. Monero price lookup is separate under **Help**.

Within one wallet, importing the same EVM address on another network adds a network to the account. Use **←/→** to switch networks. **↑/↓** selects an account. The same network and address cannot be imported twice across wallets.

Press **d** to review the selected account. The interactive terminal also accepts **Delete**. Confirm with **y** or press **Enter** to cancel. Deletion removes local addresses and snapshots for every network listed in that wallet. Empty wallets and groups disappear. Other wallets and on-chain funds remain unchanged.

Confirming **Save & fetch** saves the address before requesting the native balance and USD quote. The browser requires a connection to add an account. The browser reopens local snapshots. The TUI loads local addresses and requests fresh readings for the current wallet on launch and wallet switch. The holdings tables hide addresses. The interactive terminal displays the selected asset’s full public address in a bordered panel with the balance scope, providers and ages of both readings. **Total Portfolio** sums holdings before rounding to cents. The TUI covers the current wallet. The browser covers all wallets. The table covers the current wallet. Missing balances or prices make the total partial. If no holdings have both readings, the total is unavailable.

Each holding shows the balance, USD unit price and USD balance. Display up to four fractional digits for coin amounts, trimming extra digits and trailing zeros. Calculate USD balances from the full saved amount and price, then round to cents. Show positive amounts below the display thresholds as **<0.0001** or **<$0.01**. Missing readings show a dash in the terminal and **Unavailable** in the browser. Review the selected providers before pressing **r**. In the interactive terminal, **r** or **R** requests both values for each asset in the current wallet, including every network on shared accounts. Each balance provider may receive the corresponding public address. Price providers receive only asset requests. The terminal shows progress and continues after individual lookup failures. No address history is requested. Piped input selects an entry by number when several exist. Neither terminal mode asks for a second confirmation. Quotes older than an hour are rejected on receipt. The TUI rounds unit prices at $1,000 and above to whole dollars with thousands separators, at $10 to under $1,000 to two decimals, at $1 to under $10 to four decimals and below $1 to six decimals.

For a 24-hour comparison the TUI requests an asset price near the current quote timestamp minus 86,400 seconds from the same provider. It accepts points within 30 minutes of that target. The USD change uses the current quantity multiplied by the unrounded price difference. The total percentage uses the difference between the two full wallet valuations divided by the earlier valuation. Missing readings, missing comparisons for nonzero positions or a zero denominator prevent a complete wallet return. This measures market movement independently of acquisition costs.

In the interactive terminal, each row marks the latest balance and price lookups separately. **✓** includes successful fallback. **✗** indicates a failed lookup and the value becomes unavailable. The price mark describes the current quote. A missing comparison leaves a valid price intact. In the details panel, bracketed providers appear in request order. Green indicates a successful lookup, red a failed attempt and gray an unused provider. Opening a saved profile starts with gray providers and no row marks. These indicators stay in memory only.

The review screen lists any backup that may receive the address or asset ID on failure. The terminal lists only networks that support public address lookups.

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
