<script>
  import { tick } from 'svelte';
  import { lookup, tokenFailure } from './bridge.js';
  import CloseButton from './CloseButton.svelte';
  import Coin from './Coin.svelte';

  let { core, accounts, portfolio, chain, online, progress, status, hidden = $bindable(),
    stamp, money, quantity, commit, refresh } = $props();
  let dialog, controller;
  let index = $state(-1), id = $state(''), input = $state(''), preview = $state.raw(null);
  let removing = $state(false), working = $state(false), saving = $state(false);
  let message = $state(''), copied = $state('');
  const account = $derived(accounts[index]);
  const token = $derived(preview?.token ?? account?.tokens?.find((t) => t.id === id));
  const row = $derived(preview?.row ?? portfolio.rows[index]?.tokens.find((r) => r.id === id));

  export async function open(i, tokenId = '') {
    index = i;
    id = tokenId;
    input = message = copied = '';
    preview = null;
    removing = false;
    await tick();
    dialog.showModal();
    dialog.scrollTop = 0;
  }

  async function run(action) {
    if (working || progress) return;
    working = true;
    message = copied = '';
    controller = new AbortController();
    const { signal } = controller;
    try {
      let result;
      if (action === 'preview' || action === 'refresh') {
        result = await lookup(core, 'token', {
          network: account.network, address: account.address, id: id || input.trim(), token,
        }, undefined, signal);
        signal.throwIfAborted();
        if (action === 'preview') {
          if (account.tokens?.some((t) => t.id === result.token.id))
            throw new Error('Token already tracked.');
          preview = result;
          dialog.scrollTop = 0;
          return;
        }
      }
      saving = true;
      await commit(index, action, result?.token ?? token, result && tokenFailure(result));
      if (result?.splFailure) message = result.splFailure;
      if (action !== 'refresh') dialog.close();
    } catch (e) {
      if (!signal.aborted) message = e.message;
    } finally {
      working = saving = false;
    }
  }

  async function copy(value, label) {
    try {
      await navigator.clipboard.writeText(value);
      copied = label + ' copied';
    } catch {
      copied = 'Select and copy the address above.';
    }
  }
</script>

<dialog bind:this={dialog} aria-labelledby="token-title"
  oncancel={(e) => { if (saving) e.preventDefault(); else controller?.abort(); }}
  onclose={() => { controller?.abort(); index = -1; }}>
  {#if account}
    {@const n = chain(account.network)}
    {@const automatic = n.slug === 'hypercore'}
    {@const label = n.slug === 'sol' ? 'Solana mint' : n.slug === 'near' ? 'NEP-141 contract' : 'ERC-20 contract'}
    <div class="row heading">
      <h2 id="token-title">{removing ? 'Remove token?' : preview ? 'Review token' : id ? (token?.symbol ?? 'Position') : 'Add token'}</h2>
      <CloseButton disabled={saving} onclick={() => { controller?.abort(); dialog.close(); }} />
    </div>
    <div class="identity review"><Coin {n} /><b>{n.name}</b></div>
    {#if !id}
      <p class="minor">{n.tokenProviders[0]} receives the public address and token ID.
        {#if n.tokenProviders.length > 1}
          If the lookup fails, we try {n.tokenProviders.slice(1).join(' then ')}.
        {/if}
        {#if n.slug === 'sol'}MoltNode forwards requests to its RPC providers.{/if}
        coins.llama.fi receives only the network and token ID. Saved tokens refresh with this account.</p>
    {/if}
    {#if id && !token}
      <p>This position is no longer held.</p>
    {:else if !token}
      <small>Your account</small>
      <code>{account.address}</code>
      <form onsubmit={(event) => { event.preventDefault(); run('preview'); }}>
        <label>{label}
          <input required bind:value={input} disabled={working} spellcheck="false"
            oninput={() => (message = '')}
            autocapitalize="none" autocomplete="off" class="token-input" />
        </label>
        <button class="primary" disabled={working || !!progress || !online || !input.trim()}>
          {working ? 'Checking…' : 'Review token'}
        </button>
      </form>
    {:else}
      <dl>
        {#if automatic}
          <dt>{row.kind} · Token index</dt><dd>#{token.id.split(':')[1]}</dd>
        {:else}
          <dt>{label}</dt><dd><code>{token.id}</code></dd>
        {/if}
        <dt>Your account</dt><dd><code>{hidden ? '••••••' : account.address}</code></dd>
        {#if !automatic}<dt>Symbol · Decimals</dt><dd>{token.symbol} · {token.decimals}</dd>{/if}
        <dt>Balance</dt><dd>{hidden ? '••••••' : row.balance === null ? 'Unavailable' : quantity(row.balance) + ' ' + token.symbol + ' · ' + stamp(token.balance.time)}</dd>
        <dt>USD price</dt><dd>{row.price ?? 'Unavailable'} · {stamp(token.price?.time)}</dd>
        <dt>Estimated value</dt><dd>{hidden ? '••••••' : money(row.value)}</dd>
      </dl>
      {#if automatic}
        <p class="minor">
          {row.kind === 'Earn' ? 'Supplied balance including accrued interest. Borrowing is excluded.' : 'Spot balance including amounts on hold.'}
          {#if row.included}Included in Spot. Counted once in the portfolio total.{/if}
        </p>
        {#if status[index]?.[id]}<p class="failure">{status[index][id]}</p>{/if}
        <button class="secondary" disabled={!!progress || !online} onclick={() => {
          refresh([index]);
          dialog.close();
        }}>Refresh account</button>
      {:else if preview}
        {#if preview.balanceFailed}
          <p class="notice">Mint verified. The balance is unavailable. You can save this token and retry on refresh. Your total will be partial until the balance loads.</p>
        {/if}
        <p class="minor">Anyone can reuse a symbol. Verify the {label} before saving.</p>
        <button class="primary" disabled={working || !!progress} onclick={() => run('add')}>Save token</button>
        <button class="secondary" disabled={working} onclick={() => { preview = null; message = ''; }}>Back</button>
      {:else if removing}
        <p>Stop tracking {token.symbol} in this browser? Your funds are unaffected.</p>
        <button class="primary" disabled={working || !!progress} onclick={() => run('remove')}>Confirm removal</button>
        <button class="secondary" disabled={working} onclick={() => (removing = false)}>Cancel</button>
      {:else}
        {#if status[index]?.[id]}<p class="failure">{status[index][id]}</p>{/if}
        <div class="controls">
          <button onclick={() => copy(id, label)}>Copy {label}</button>
          {#if hidden}
            <button onclick={() => (hidden = false)}>Show balances and address</button>
          {:else}
            <button onclick={() => copy(account.address, 'Address')}>Copy address</button>
          {/if}
        </div>
        <div aria-live="polite">{copied}</div>
        <div class="controls">
          <button disabled={working || !!progress || !online} onclick={() => run('refresh')}>
            {working ? 'Updating…' : 'Refresh token'}
          </button>
          <button disabled={working || !!progress} onclick={() => (removing = true)}>Remove token</button>
        </div>
      {/if}
    {/if}
    {#if message}<p class="notice failure" role="alert">{message}</p>{/if}
  {/if}
</dialog>
