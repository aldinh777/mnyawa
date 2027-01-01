# Wallet flows

[Home](../README.md) · [Data model](STORAGE.md) · [Tests](TESTING.md)

## Onboarding and portfolio

The browser reads IndexedDB and loads the core in parallel. An empty profile shows onboarding immediately after the read. Wallet actions become available after the core validates the profile. A saved wallet shows the wordmark while validation finishes, then opens the portfolio before balances refresh.

On screens wider than 700 px, the browser header shows **Wallet Setup** until you choose **Create Seed Phrase Wallet**, **Import Seed Phrase Wallet** or **Add Watch Only Wallet**. In the portfolio it shows **Seed Phrase Wallet** with a lock or **Watch Only Wallet** with an eye. Renaming a wallet does not change its type.

The browser offers **Create a new wallet**, **Import recovery phrase** and **Watch a public address**. The interactive terminal offers **Create wallet**. The terminal uses the current group without prompting. With no active wallet it uses **Main** if present, otherwise the first group in Wallet Management. If there are no groups, saving the wallet creates **Main** in the same write. Cancelling creates neither. The browser shows the current group below **Wallet name** and uses **Main** on first setup. To change groups, return to the portfolio. For a watch-only wallet, choose **Create empty wallet** to save without an address. Give the wallet a name unique within that group. The terminal selects [Create Seed Phrase Wallet](#terminal-seed-creation) by default, followed by [Import Seed Phrase Wallet](#terminal-bip39-import), **Watch Only Wallet** and **Empty watch wallet**.

The terminal header shows **Seed Phrase Wallet** or **Watch Only Wallet** for the active portfolio. In Wallet Management it follows the highlighted wallet. Group rows have no wallet type. **Private Key Wallet** is unavailable.

Press **w** for **Wallet Management**, even before creating a wallet. Groups start expanded with the active wallet highlighted. Move with **↑/↓**. Press **←** on a wallet to highlight its group. On a group, **←** collapses it and **→** expands it.

**Shift+↑** and **Shift+↓** move the highlighted group or wallet and save immediately. Groups move with their wallets. Moving the last wallet down places it first in the next group. Moving the first wallet up places it last in the previous group. The destination expands and the highlight follows the wallet. A duplicate wallet name blocks the move. Empty groups remain available.

| Press **Enter** on | What happens |
| --- | --- |
| **+ New group** | Starts group creation |
| A group | Expands or collapses its wallets |
| **+ New wallet** | Creates a wallet in that group |
| A populated wallet | Opens the wallet and refreshes its holdings if you switched wallets |
| An empty wallet | Opens network selection to add its first account |

The terminal reopens the last active wallet on launch. Highlighting an entry, reordering it or cancelling a selection leaves that preference unchanged. If the saved wallet is empty or no preference exists, startup uses the first stored account and its [saved selection](STORAGE.md#current-terminal-profile).

Press **a** to add a wallet in the highlighted group or to create a group on **+ New group**. Press **e** to rename or **d** or **Delete** to remove an empty entry. **Ctrl+U** clears a name. **Enter** saves the name and **Esc** cancels. Confirm deletion with **y** or cancel with **Enter**. Group names must be unique, and wallet names must be unique within their group. Renaming a group updates its wallets. Deleting an empty wallet preserves its group and any encrypted vault.

Choose **Empty watch wallet** to save a name without importing an address.

The portfolio sorts accounts by descending USD value before rounding. EVM and NEAR groups use the sum of available values. Entries within each group also sort by value. Unpriced entries come last.

In the terminal portfolio, **h** masks balances, stake amounts, dollar values, wallet returns and addresses for the session. Unit prices remain visible. Press **h** again before opening details. Press **/** to search the current wallet by network, symbol or visible address. Use **↑/↓** and **Enter** to select a result or **Esc** to cancel. Search includes collapsed tokens and selecting one expands its account. **Space** saves the expanded or collapsed state per account. Collapsing keeps tokens in totals and refreshes.

On the portfolio screen, **i** adds an account to the current wallet. Watch wallets ask for a public address. For a seed wallet, select a supported network and enter the local password. Check the first unsaved receiving address, path and providers. **Esc** discards the preview. **y** saves even a zero-balance address and requests readings. Quick import on an empty profile uses **Main / Watch Only**. Piped prompts list each network entry separately and import into that default wallet.

In the browser, open the group or wallet dropdown above the total. Groups show wallet counts and wallets show their type. Use the arrow keys or type the start of a name, then press **Enter** to switch or **Esc** to cancel. Switching groups opens the first wallet in the saved order. Empty groups show **No wallets**. Choose **Manage** for **Wallet Management**. Use the top-right **×** or **Esc** to return to the portfolio.

- Select the avatar beside a wallet name to edit it. Choose a JPEG, PNG or WebP up to 10 MB and 32 megapixels. Drag or use arrow keys to position it and use the zoom slider to adjust the square crop. The rounded square previews how it will appear. **Save avatar** stores the crop in this browser. **Esc** cancels. Reopen the editor to replace or remove the avatar. The portfolio uses the active wallet’s avatar as a faded background behind the balance. Wallets without an image show initials and keep the standard portfolio background.
- Expand or collapse a group by its name. The count shows how many wallets it contains. **Active** marks the current wallet. Select a wallet name to switch to its group and open its portfolio. Selecting the active wallet returns to the portfolio without refreshing.
- Choose **New group** above the list to create a group or **New wallet** inside a group to use it for setup.
- Drag a dotted handle to preview the new order. Drop a wallet between rows in another group, on an empty group or on a collapsed group to append it there. Press **Esc** or release outside the list to cancel. Tap a handle for move buttons and **Move to group**. With the handle focused, **↑/↓** reorders within its list.
- Wallet names must be unique within the destination group. Rename a conflicting wallet before moving. The active wallet follows a move. Moving the first wallet into the selected empty group makes it active. Moves and renames do not request balances.
- Use the pencil to rename a row. The trash button requires an empty wallet or group and asks for confirmation. Removing an inactive entry leaves the current portfolio unchanged.

Use **Add account** beside Holdings. Open search to filter by network or symbol. Press **Esc** to clear and close search. Select a holding to open its details page. The **×** above the banner or **Esc** restores the search, scroll position and focus on the selected asset. The banner shows the exact balance and estimated USD value. Unit price, available 24-hour price change and stake appear below. Use the copy icon beside the public address, contract or mint. Derived accounts show the saved derivation path. TON and Starknet show the wallet contract name when recorded. **Send** and **Stake** are disabled. Use the refresh icon at the top right of the asset header to update the account or selected token. For Monero it updates only the price. The network icon beside wallet refresh opens **Network providers**. Expand a network to see what each provider receives. An arrow links a primary provider to its backup. A plus sign marks providers used together for NEAR staking. Opening the dialog makes no requests. Click or tap outside it, press **Esc** or select **×** to close it. **Refresh wallet** updates all holdings, including hidden group members. Each shared EVM address shows its network count and subtotal above all saved networks, including zero and unavailable balances. Open any network directly. All grouped NEAR accounts appear together. Search by address or open any address directly. Hiding balances replaces the addresses with numbered labels. Open an implicit NEAR holding and choose **Check linked names** to share the public key with FastNEAR and review verified funded names. Only **Save all** adds them. Choose **Remove account** to review the address and affected networks in a popup. **Remove from browser** confirms removal. **Cancel**, **Esc** or a tap outside returns to the same asset.

Choose **Receive** in asset details to see the selected network, wallet, public address and a locally generated QR code. The black-and-white QR code shows the Mnyala flame when the center is clear of alignment patterns. Choose **Download PNG** below the code to save a copy locally. The image and **Copy address** use the same address, without a network identifier, amount, tag or memo. Check the network and verify control of the address before sharing it. For tokens, use the parent account address. Token details show the contract or mint separately. **Back to details** returns to the same asset. Opening Receive needs no unlock or provider request. When balances are hidden, **Show address and QR code** reveals only this address until you close Receive.

A rounded border wraps each shared EVM address, its networks and their tracked tokens. The NEAR group uses the same border around all its addresses. A tinted header shows the group subtotal. Single accounts keep the default background.

A single NEAR address uses a plain row. Two or more in one wallet appear under **[Near Accounts]** with shortened labels. The group sums available USD values and sorts addresses by USD balance. Use **←/→** to select an address and see it in full. Grouping does not imply a common signing key. Deletion affects only the selected NEAR address.

For a NEAR implicit address, confirming **Add** saves the address and checks linked names in the background. Select an already saved implicit account and press **n** then **y** to check that key again. This works in seed and watch-only wallets. [FastNEAR](CHAINS.md#terminal-bip39-paths) receives the public key and can link up to eight candidate names. Review new, funded names with **↑/↓**. Press **s** to save all verified matches as watch-only entries in the same wallet. **Esc** discards the name results and keeps the implicit address. Reopening the wallet and regular balance refreshes do not repeat name discovery.

Within one wallet, importing the same EVM address on another network adds a network to the account. A single network appears as a plain row. With two or more networks, the terminal lists them as indented rows under **[EVM Accounts]**. Use **←/→** to switch networks. **↑/↓** visits every visible row. The terminal remembers the selected network across restarts and USD order changes. The same network and address cannot be imported twice across wallets.

Press **d** to review the selected account. The interactive terminal also accepts **Delete**. Confirm with **y** or press **Enter** to cancel. Deletion removes the selected address and its cached readings. For a shared EVM address, the confirmation lists every affected network in the current wallet. The terminal keeps empty wallets and groups until you delete them. Remove all wallets before deleting a group. The browser also keeps empty entries. Use **Manage groups and wallets** to rename, reorder or delete empty entries. **Create empty wallet** saves just the names. Other wallets and on-chain funds remain unchanged.

In the browser, **Save and fetch** saves a watch address or derived account locally before requesting the native balance and USD quote. Offline, it saves without contacting providers. Refresh after reconnecting to fetch readings. Both clients display saved readings and request fresh readings for the active wallet on launch and wallet switch. Browser refresh runs in the background with up to four requests at once. The summary shows progress. You can open holdings, manage wallets and use other controls while a refresh runs. Switching wallets cancels outstanding requests for the previous wallet. Refresh buttons become available again when the current refresh finishes. Neither polls on a timer. The holdings tables hide full addresses. The interactive terminal displays the selected asset’s full public address in a bordered panel with the balance scope, providers and ages of both readings. **Total Portfolio** sums holdings before rounding to cents. Both cover the current wallet. Missing balances or prices make the total partial. If no holdings have both readings, the total is unavailable.

Each holding shows the balance, USD unit price and USD balance. Display up to four fractional digits for coin amounts, trimming extra digits and trailing zeros. Calculate USD balances from the full saved amount and price, then round to cents. Show positive amounts below the display thresholds as **<0.0001** or **<$0.01**. Missing readings show a dash in the terminal and **Unavailable** in the browser. Review the selected providers before pressing **r**. In the interactive terminal, **r** requests both values for each asset in the current wallet, including every network on shared accounts. **R** refreshes just the selected network account and its tokens or the selected manual token alone. Automatic Hyperliquid positions refresh together. Monero refreshes only its price. Each balance provider may receive the corresponding public address. Price providers receive only asset requests. The terminal requests balances and prices concurrently. It requests the 24-hour comparison once the current price arrives. It shows progress and continues after individual lookup failures. No address history is requested. Piped input selects an entry by number when several exist. Neither terminal mode asks for a second confirmation. Quotes older than an hour are rejected on receipt. The TUI rounds unit prices at $1,000 and above to whole dollars with thousands separators, at $10 to under $1,000 to two decimals, at $1 to under $10 to four decimals and below $1 to six decimals.

In the browser, each holding shows its USD value with the 24-hour dollar change, then the unit price with the percentage change. The wallet summary combines both changes and ends with **24h**. Gains and losses use the theme colors and explicit signs. Flat readings stay neutral. Missing comparisons are omitted. Hiding balances also hides dollar changes and the wallet return. Public unit prices and their percentage changes remain visible.

For a 24-hour comparison each client requests an asset price near the current quote timestamp minus 86,400 seconds from the same provider. It accepts points within 30 minutes of that target. The USD change uses the current quantity multiplied by the unrounded price difference. The total percentage uses the difference between the two full wallet valuations divided by the earlier valuation. Missing readings, missing comparisons for nonzero positions or a zero denominator prevent a complete wallet return. This measures market movement independently of acquisition costs.

In the interactive terminal, each row marks the latest balance and price lookups separately. **✓** includes successful fallback. **✗** indicates a failed lookup. **~** marks the last saved value and totals that include it. The terminal retains balance and price independently until a successful update or account deletion. Check the age of both before relying on a valuation. The price mark describes the current quote. A missing comparison leaves a valid price intact. In the details panel, bracketed providers appear in request order. Green indicates a successful lookup, red a failed attempt and gray an unused provider. Opening a saved profile starts with gray providers and no success or failure marks. These indicators stay in memory only.

The review screen lists any backup that may receive the address or asset ID on failure. The terminal lists only networks that support public address lookups.

Start with watch-only. Choose the network, validate the address locally and show it for confirmation. For later signing wallets, create or restore locally in a dedicated flow. Show the derivation path and address preview before saving. No RPC requests while the user types a secret. Never use past transaction activity to select addresses automatically.

Let users choose networks and tokens explicitly. An empty balance never hides a saved account. A balance-only lookup never requests history. Show an unavailable value with the last successful timestamp if available. Keep same-symbol tokens distinct. Wallet groups and pins affect presentation only.

### Terminal account details

Press **Enter** on a portfolio row to open the selected asset, token or Hyperliquid position. The banner shows its network, wallet, exact balance and USD value. Unit price, 24-hour change and any tracked stake appear below. Scroll with **↑/↓**, **Page Up/Down**, **Home** or **End** to check the account, token identifier, derivation path and wallet contract where available.

Press **r** to refresh the selection. Network providers appear below the account information. Press **End** to jump to them. On supported accounts, **a** adds a token, **s** manages a staking link and **n** checks linked names after confirmation. **d** opens a removal confirmation for a manual token or account. Automatic positions refresh with the parent and cannot be removed manually. **Send** and **Stake** are disabled.

Press **Enter** again for **Receive**. **Tab** also switches between details and Receive. **Esc** returns from Receive to details, then to the selected portfolio row. **C** in token details copies the contract or mint. Lowercase **c** in either view copies the receiving address.

The QR colors follow the terminal theme. The border is two modules wide. If the code needs more space, the terminal shows the minimum size. A full-screen QR code can hide the shortcuts. **Esc** returns to details.

The QR code is generated locally. **c** copies the same public address using `wl-copy` on Wayland, `xclip` on X11 or `pbcopy` on macOS. If copying fails, use the displayed address. Check the pasted or scanned address and network. No network ID, payment amount, tag or memo is encoded. A token row uses the parent account address. Its contract or mint is listed separately. Opening details and copying need no unlock or additional provider request.

## Hyperliquid in the interactive terminal

On open, switch or **r**, the selected wallet checks [Spot and Earn](CHAINS.md#hyperliquid-spot-and-earn) through Hyperliquid. Spot HYPE stays on the main row. Other positive spot balances and supplied assets appear underneath with separate **Spot** and **Earn** labels. These rows update automatically and disappear when a successful refresh returns zero. Use **↑/↓** and **Enter** to inspect them. **Included** means the amount is already counted in spot. Prices are USDC-based estimates. When Hyperliquid quotes its base USDC at $1 without a previous-day price, Spot and Earn USDC contribute zero price change and their full value counts toward the portfolio percentage. The total represents gross holdings before debt.

## Native staking in the interactive terminal

A **Staked** line under the network shows its native staking balance. Press **Enter** then **Tab** for the exact amount. The line shares its parent’s selection and price. Its 24-hour USD change uses the current staked amount times the change in unit price. It excludes newly earned rewards as a source of profit. Portfolio totals and 24-hour change include stake once. **Included** marks amounts already in the parent balance. The staked amount shows **✓** after a successful staking check and **✗** after a failed one. A failed check shows **?** or the last cached amount marked **~**. Before the first check, cached amounts have no status mark. Zero automatic positions disappear.

Opening, switching, importing an address or refreshing a wallet checks [supported positions](CHAINS.md#native-staking) through existing balance providers. For a network with **[s] Stake link**, press **s** and enter the public ID. **Enter** reviews the provider and **y** permits this and future refreshes. **Esc** cancels. Repeat to replace the link, or submit a blank entry and confirm to unlink. Check the ID and provider before linking. These watch-only readings cannot stake or withdraw funds.

### Browser staking

Opening, switching or refreshing a wallet checks stake for [11 supported networks](CHAINS.md#native-staking) using the saved public address. **Staked** shows the amount, estimated USD value and 24-hour USD gain or loss beneath each native balance, even with tokens collapsed. The USD gain or loss uses the current staked amount and excludes rewards earned during the day. Open the holding for the exact amount and reading time. **Included** marks ADA and DOT already counted in the native balance. Other stakes contribute to totals and price changes once. A confirmed zero replaces the old amount and hides the staking line in the list and details. Linked IDs remain editable. A failed check shows **Unavailable** or **Saved** and marks the total partial.

For Ethereum, Avalanche, Polygon, Starknet, TON or Internet Computer, open the holding and choose **Link staking**. Check the public ID, provider and shared data before selecting **Link and refresh**. That provider receives the linked ID on future account refreshes. Verify ownership independently, especially for a P-Chain address or neuron account. **Replace link** clears the previous reading. **Unlink** removes the local ID and its cached balance. These actions only track balances.

## Browser tokens

Open a watch-only or seed-derived EVM, Solana or NEAR holding with balances visible. Choose **Add token**, enter the public ERC-20 contract, Solana mint or NEP-141 contract ID (for example, `wrap.near`) and check the account and providers. **Review token** sends the owner and token ID to the balance provider and the network and token ID to DefiLlama. Review the symbol, network, decimals, balance and full identifier. Expand **Your account** to double-check the address before choosing **Save token**. Anyone can reuse a symbol. If a symbol is unavailable, choose a local label of 1–16 ASCII letters, digits or `._-$` with at least one letter or digit. Refresh keeps this label. Zero balances and missing prices are allowed.

Browser SOL, SPL and staking lookups send the public address to MoltNode and fall back to Pocket Network on failure. SPL queries also share the mint. MoltNode may forward requests to its upstream providers. If the mint is verified but neither provider can read the balance, you can still choose **Save token**. The balance shows **Unavailable** and totals remain partial until a refresh succeeds. Failed refreshes preserve previous balances. A mint that cannot be verified cannot be added.

Select the count beneath the network or NEAR address to collapse or expand its tokens. Each account remembers that choice. Select the rest of the native row to open account details. Search by symbol or identifier to reveal matches temporarily. Priced holdings count once toward network, group and wallet totals even when collapsed. A missing price leaves the balance visible and the total incomplete.

Open a token to check its exact balance, reading times, unit price and value. Copy either address, choose **Refresh token** or choose **Remove token**. Review the network and contract or mint in the popup. **Remove from browser** confirms. **Cancel**, **Esc** or a tap outside returns to token details. Removing a token stops local tracking. Removing the parent account also removes its tokens. Opening, switching or refreshing a wallet updates saved tokens. **Refresh account** includes its tokens. Failed updates preserve saved readings.

For a saved Hyperliquid account, opening, switching or refreshing the wallet requests [Spot and Earn](CHAINS.md#hyperliquid-spot-and-earn). The main balance is spot HYPE. Expand the position count to see other positive spot balances and supplied assets. **Included** marks Earn already counted in Spot. Values are gross and exclude debts. Open a position for its index and exact balance. **Refresh account** updates all positions. The browser removes closed positions after a successful refresh. The optional seed import scan still checks only native balances.

### Terminal tokens

Select an EVM, Solana or Near Protocol account in the interactive portfolio and press **a**. Watch-only and seed-derived accounts use the same public lookup. Paste the ERC-20 contract address, Solana mint or NEP-141 contract ID (for example, `wrap.near`). For grouped NEAR addresses, select the address that holds the token. Review the providers before pressing **Enter**. Balance providers receive both the account and token addresses. DefiLlama receives the network and token address. These requests repeat for saved tokens when you open or switch wallets or press **r**.

Under **Review token**, check the network, exact balance, unit price and USD value. Verify the **ERC-20 contract**, **NEP-141 contract** or **Solana mint** and its decimals separately from **Your account**. Anyone can copy a symbol. If no usable symbol is available, enter a local label of 1–16 ASCII letters, digits or `._-$` with at least one letter or digit. Press **Enter** to review it. Press **y** to save or **Esc** to discard. A zero balance or missing price is allowed. An invalid contract or missing decimals prevents saving. A failed balance lookup blocks saving except when Solana verified the mint and its owner query was unavailable. In that case the balance stays unknown and the total incomplete until a successful refresh.

Tokens follow any **Staked** row and appear in insertion order under their network as **├─ Token** or **└─ Token**. Each terminal theme gives **Staked**, **Spot**, **Earn** and **Token** distinct colors that extend through their amounts, even when selected. Gains use green and losses use red or pink. The terminal adjusts these shades for contrast on grouped and selected rows. Provider status marks keep their separate colors. The selected row’s detail panel and account details show **ERC-20** for EVM, **NEP-141** for NEAR or **SPL** for Solana. SPL covers both the original Token Program and Token-2022. **↑/↓** visits each row. **←/→** jumps between EVM networks or grouped NEAR addresses. Select a token to inspect its full identifier and exact balance. Press **c** on its portfolio row to copy the contract or mint. Inside the QR and details views **c** copies the receiving address. Priced tokens count toward network ordering, total USD value and 24-hour comparisons. Missing quotes make totals partial. **d** then **y** removes only the selected token. Removing a parent removes its tokens on every affected network.

Piped prompts have no token management controls. There is no automatic discovery, timed polling or token signing.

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

## Browser Monero scan

1. Open a saved browser BIP39 test wallet and choose **Add account → Monero**. This scans the Cake Wallet primary address only. Import discovery skips XMR. Public addresses, other accounts, subaddresses, legacy Monero seeds and Polyseed are unsupported.
2. Enter a restore height before your first payment. A later height can miss funds. Starting at 0 can take days and use substantial data. Cake Wallet sees your IP address and requested block range. The browser keeps the keys local and stores the primary address and completed balance in plaintext.
3. Enter the profile password and choose **Start scan**. Keep the tab open. You can close the monitor and reopen it from the XMR holding with **View scan**. One scan runs per tab. Switching wallets requests a pause.
4. Choose **Pause scan** before leaving. The browser saves encrypted progress every 256 verified blocks and on pause. Mobile browsers can suspend or close the tab and lose unsaved progress. Open the XMR holding, choose **Resume or restart scan**, unlock and select **Resume scan**. Opening a wallet and refreshing only request the XMR price.
5. Use **Change restore height** and **Restart scan** to replace progress. The previous checkpoint remains until the replacement scan saves verified blocks. The last balance stays visible until the scan reaches the node’s confirmed tip. It includes locked outputs and excludes pending transactions. Deleting the account removes its checkpoint.

## Monero balance

1. Open an empty terminal seed wallet in Wallet Management or press **i** in an active seed wallet. Select **Monero**. For a saved Monero row, press **m**. Line prompts cannot start scans.
2. Enter a block height before the first payment. Height **0** scans from genesis and can take days and substantial bandwidth. Starting late misses earlier receipts. On a saved account, **m** opens the resume confirmation. Press **y** and unlock to continue at the first unscanned block. To replace progress, press **r** on that confirmation screen and enter a new height. The first verified block replaces the old checkpoint.
3. Check whether you are starting, resuming or replacing a scan. Review **Remote node**, **Local storage** and **Primary address only**. Press **y**, enter the vault password and press **Enter**. The scanner checks only account 0, primary address 0. Subaddresses, other accounts, Polyseed and legacy Monero mnemonics are unsupported.
4. The wallet shows the Monero row immediately after unlock. During a scan, the asset row shows **Scanning** in the balance column. The Monero details header shows the current and latest block numbers, for example `[#3123456/#3456789]`. It shows `[#…/#…]` until the node responds. The Monero details panel shows average verified blocks/s since unlock, including network waits. Press **s** on the active account to open the scan monitor. **Esc** returns without stopping the scan. **p** pauses from the monitor. Progress saves every 256 blocks. The balance provider turns yellow during an active scan, green on completion and red on failure. Gray means idle or paused. The row details distinguish a failed scan from a pause. Switching terminal tabs or windows keeps the scan running. Press **Esc** on the portfolio to pause it. One active download may finish. Pausing or quitting saves the most recent completed block. If the checkpoint fails authentication, press **r** on the resume confirmation to rebuild it.
5. The monitor shows the latest chain height, remaining blocks, estimated time, download ranges, block assignments for up to 16 CPU workers and last saved block. Rates average over this session. Download rows show KB received and the total when the node supplies a size. One KB is 1,000 bytes. A request turns red after 15 seconds and can still succeed. The queue shows how many of four slots are in use. Each slot holds one batch from download through its last merge. Workers take the oldest unassigned block and can process several batches at once. The monitor shows the latest request size in blocks. Requests start at 120 blocks and range from 20 to 1,000. After the first download, one occupied slot halves the next request, four double it, and two or three leave it unchanged. The final request can be smaller. Ready blocks await a worker. Scanned blocks await their turn to merge in chain order. Closing the monitor keeps all workers running.
6. Only reaching the reported tip updates the balance. It includes locked outputs and excludes pending transactions. Until then the previous reading stays cached, or the balance remains unavailable. Opening the wallet and pressing **r** refresh only the XMR quote. Removing the row deletes scan progress and leaves the encrypted vault in place.

## Experimental browser seed wallets

Use only disposable test wallets in `just browser`. Creation and import work over LAN HTTP with writable IndexedDB. HTTP allows page tampering. Keep an offline backup because the browser can evict site data. First launch and **New wallet** offer three choices.

- **Create a new wallet** generates 12 English BIP39 words locally. Write them down offline. Enter the three randomly requested words in the order shown, then enter the profile password to save. This checks only those three positions.
- **Import recovery phrase** checks the English word list and checksum for 12, 15, 18, 21 or 24 words. Only the empty BIP39 passphrase is supported.
- **Watch a public address** accepts public data without a password.

Use the **Close** button at the top right to leave seed setup and clear unfinished entries. Recovery words appear in a numbered grid, masked by default. **Show words** and **Hide words** toggle visibility. For import, choose the word count before typing or paste the full phrase into word 1. Space advances, and Backspace on an empty field returns to the preceding word. Clipboard managers can retain pasted words. During backup confirmation, ✓ means the word matches the requested position. During import, ✓ means the word is in the English BIP39 list. A mismatch shows ! even when masked. The vault checks the requested positions on creation and the full phrase on import.

After **Encrypt and save**, compare the Bitcoin, Ethereum and Solana previews. Expand the list for every path, public address and provider. **Skip scan** keeps the encrypted wallet empty. **Start balance scan** authorizes the [same index-0 checks as the terminal](#terminal-bip39-import), including NEAR name verification. Providers may link addresses. Each network shows an icon and status. Gray means queued, blue means checking, green means funded, amber means funded with errors, purple means zero and red means unknown. **Cancel scan** stops queued work and discards results. Requests already sent cannot be recalled. Review unknown checks and new funded addresses. **Save funded accounts** adds only new positive balances and fetches prices by market. **Discard results** keeps the wallet empty. Creation and reload never start discovery.

The first seed wallet sets the profile password. Later sensitive actions require fresh authorization. Wallets start empty in the active group or **Main**. **Add account** derives a public receiving address offline. As in **Watch a public address**, open **Choose network** and search by name or ticker. Press Enter to select the first match. Select a contract for TON or Starknet. Review the path, address and providers before **Save and fetch**. No automatic account discovery occurs.

In **Wallet Management**, the key button beside a seed wallet opens **Reveal recovery phrase**, which displays the words after a warning and password check. Close the view or press **Esc** to clear it. Sensitive screens close after 120 seconds of inactivity. Remove all holdings before deleting a seed wallet. Confirm the offline backup and enter the password to delete its local vault.

## Terminal seed creation

**Use disposable test wallets only. Never deposit funds.** Stop terminal recording before revealing words.

1. Choose **Create wallet** on first launch or press **w** then **a** within a group. Name the wallet and select **Create Seed Phrase Wallet**. A blank name defaults to **BIP39**.
2. Set and repeat a vault password of 12–128 printable ASCII characters, or enter the existing profile password. The terminal generates 12 English BIP39 words locally with an empty BIP39 passphrase.
3. Press **u** to reveal the numbered words. Write them down in order. Press **Enter** while the words are visible to start verification.
4. Enter the three requested words in the order shown, separated by spaces. **Tab** returns to the masked grid. **Enter** verifies the backup and saves an encrypted empty wallet. A mismatch clears the answers and leaves the wallet unsaved.
5. Press **Enter** on the highlighted wallet to choose its first network. Creation makes no provider requests. [Monero](#monero-balance) can be the first account.

Switching windows or resizing preserves the phrase and its visibility. **Esc** or timeout discards an unfinished creation. If you restart, the terminal generates a different phrase. The [import flow](#terminal-bip39-import) also supports an empty wallet.

## Terminal seed export

A highlighted password field shows where to type. Four dots indicate input regardless of length. **Ctrl+U** clears the field.

In **Wallet Management** highlight a seed wallet and press **x**. Verify the group and wallet name before entering its vault password. This works even if the selected wallet has no remaining holdings. The active portfolio stays unchanged.

The grid numbers words from left to right. Press **u** to unmask or mask them. Press **c** to mask the grid and review the clipboard warning. **y** copies all words in order without numbers. **n** cancels copying. Use **Esc** to return to the wallet list. Switching windows and resizing preserve the current view. The export locks 120 seconds after unlock. Reopening requires the password again.

Copy uses `wl-copy` with sensitive and single-paste options on Wayland, `xclip` on X11 or `pbcopy` on macOS. If the helper is unavailable, use **u** for a manual backup. Clipboard managers can retain the phrase. Export is unavailable in piped prompts and watch-only wallets.

## Terminal BIP39 import

Use disposable test phrases only. Keep your own offline backup. Redirected input remains watch-only.

1. Choose **Create wallet** on first launch or press **w** then **a** in the current group. Name the wallet and select **Import Seed Phrase Wallet**. A blank name defaults to **BIP39** for this source.
2. Enter 12, 15, 18, 21 or 24 English words. Only an empty BIP39 passphrase is supported. The numbered grid masks every word. Red cells marked **!** flag invalid English BIP39 words. A partial word stays unmarked while it can still become a valid word. **Space** advances to the next slot. **Backspace** erases a character or returns to the preceding word from an empty slot. Pasting splits words on whitespace. Avoid clipboard history. Press **Enter** after the final word to check the checksum locally.
3. For the first seed wallet, create and repeat a global vault password of 12–128 printable ASCII characters. Once saved, all further seed imports across groups require this password once per import. Cancelling before the first save leaves the password unset. Use a long, unique password. **Ctrl+U** clears the active field. **Esc** cancels.
4. Compare the Bitcoin native SegWit, Ethereum and Solana addresses with your source wallet. New imports use index 0 on every path. **Tab** opens the full list of [paths](CHAINS.md#terminal-bip39-paths), addresses and providers. Move with **↑/↓**, **Page Up/Down** or **Home/End**. **Tab** returns to the preview. Press **e** in either view to save the encrypted wallet offline without checking addresses. Press **Enter** on the saved wallet to add its first account. Press **y** only if you accept 51 base checks including two TON and three Starknet contracts and [NEAR name discovery](CHAINS.md#terminal-bip39-paths). FastNEAR receives your public key and can link up to eight additional named accounts. Only verified full-access names with positive native balances can be saved. Providers may link addresses across networks. A backup may receive the same address after a failed primary request. Up to four background workers fetch balances across networks, one request at a time per network, and report progress as each check finishes. Cancelling stops queued checks and discards results. Active requests may finish.
5. The grid shows all 30 networks. **·** means queued, a spinner means fetching, **✓** means funded, **○** means all checks returned zero, **✗** means a lookup failed with no confirmed funds, and **!** means funds were found alongside errors. The bar counts finished networks. The separate check count includes individual paths and verified NEAR names.
6. On completion, press **Enter** for details. Review failures and positive balances with **↑/↓**. **Tab** returns to the grid. Failed checks remain unknown. Press **s** to save new positive entries and their encrypted vault together. Zero balances and duplicates are skipped. After a successful save, the terminal requests USD quotes and 24-hour comparisons in the background. It shares a quote across entries with the same market and keeps the scanned balances. Only the asset identifier goes to price providers. Press **e** on the grid or details after completion to save only the encrypted wallet, even if no new funded entries were found. This discards scan results and skips price requests. **r** refreshes prices and balances. Reopening or switching wallets refreshes saved entries.

For a saved seed wallet, press **i** and select **TON** or **Starknet**. Choose the [contract](CHAINS.md#ton-and-starknet-contract-addresses) with **↑/↓**, press **Enter** and unlock. Review the path, contract and address before pressing **y**. Each contract uses its own first unsaved index. These entries support address and balance checks only.

Press **p** on a supported derived entry. Enter a public challenge of 8–32 ASCII letters or digits, review the full statement and path, then enter the vault password and press **Enter** to sign once. **Esc** closes the public proof. See [verification and limits](SECURITY.md#experimental-terminal-vault).
