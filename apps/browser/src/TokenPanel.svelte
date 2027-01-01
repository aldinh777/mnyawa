<script>
  import ProviderRoutes from './ProviderRoutes.svelte';
  import { onMount, onDestroy } from 'svelte';
  import { lookup, tokenFailure } from './bridge.js';
  import CloseButton from './CloseButton.svelte';
  import RemoveAsset from './RemoveAsset.svelte';
  import AssetAccount from './AssetAccount.svelte';
  import AssetActions from './AssetActions.svelte';
  import Icon from './Icon.svelte';
  import TokenReview from './TokenReview.svelte';
  import Coin from './Coin.svelte';

  let { core, accounts, portfolio, chain, online, progress, status, hidden = $bindable(),
    quantity, commit, identity, receive, index, id = '', addToken, close,
    saving = $bindable(false) } = $props();
  let dialog = $state(), controller;
  let localLabel = $state('');
  let input = $state(''), preview = $state.raw(null);
  let removing = $state(false), working = $state(false);
  let message = $state('');
  const account = $derived(accounts[index]);
  const token = $derived(preview?.token ?? account?.tokens?.find((t) => t.id === id));
  const row = $derived(preview?.row ?? portfolio.rows[index]?.tokens.find((r) => r.id === id));

  onMount(() => dialog?.showModal());
  onDestroy(() => controller?.abort());

  async function removeToken() {
    if (working || progress) return;
    working = saving = true;
    try {
      await commit(index, 'remove', token);
      close();
    } finally {
      working = saving = false;
    }
  }

  async function run(action) {
    if (working || progress) return;
    working = true;
    message = '';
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
          localLabel = '';
          preview = result;
          dialog.scrollTop = 0;
          return;
        }
      }
      saving = true;
      const saved = action === 'add' && preview.missingSymbol
        ? { ...token, symbol: localLabel.trim() }
        : result?.token ?? token;
      await commit(index, action, saved, result && tokenFailure(result));
      if (result?.splFailure) message = result.splFailure;
      if (action === 'add') dialog.close();
    } catch (e) {
      if (!signal.aborted) message = e.message;
    } finally {
      working = saving = false;
    }
  }

</script>

{#snippet content()}
  {#if account}
    {@const n = chain(account.network)}
    {@const automatic = n.slug === 'hypercore'}
    {@const label = n.slug === 'sol' ? 'Solana mint' : n.slug === 'near' ? 'NEP-141 contract' : 'ERC-20 contract'}
    {#if !id && !preview}
      <div class="identity review"><Coin {n} /><b>{n.name}</b></div>
      <ProviderRoutes {n} scope="token" />
      <small>Saved tokens refresh with this account.</small>
    {/if}
    {#if id && !token}
      <p>This position is no longer held.</p>
    {:else if !token}
      <small>Your account</small>
      <code>{hidden ? '••••••' : account.address}</code>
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
      {#if id}
        <AssetActions receive={() => receive(index, row)}
          addToken={n.tokens && !hidden ? addToken : undefined}
          addDisabled={working || !!progress || !online}
          remove={automatic ? undefined : () => removing = true}
          removeLabel="Remove token" removeDisabled={working || !!progress} />
        {#if removing}
          <RemoveAsset {account} networks={[n]} {token} {label} {hidden} busy={working}
            close={() => removing = false} confirm={removeToken} />
        {/if}
        <AssetAccount {account} row={portfolio.rows[index]} bind:hidden {token} {label} kind={row.kind} />
      {/if}
      {#if automatic}
        <p class="minor">
          {row.kind === 'Earn' ? 'Supplied balance including accrued interest. Borrowing is excluded.' : 'Spot balance including amounts on hold.'}
          {#if row.included}Included in Spot. Counted once in the portfolio total.{/if}
        </p>
        {#if status[index]?.[id]}<p class="failure">{status[index][id]}</p>{/if}
      {:else if preview}
        <TokenReview {n} {preview} {label} {account} {hidden} {quantity} />
        {#if preview.missingSymbol}
          <label>Local token label
            <input class="token-input" bind:value={localLabel} maxlength="16" required
              disabled={working} spellcheck="false" autocapitalize="none" autocomplete="off"
              oninput={() => (message = '')} />
            <small>No symbol found. Choose a label for this browser.</small>
          </label>
        {/if}
        <button class="primary" disabled={working || !!progress || (preview.missingSymbol && !localLabel.trim())} onclick={() => run('add')}>Save token</button>
        <button class="secondary" disabled={working} onclick={() => { preview = null; message = ''; }}>Back</button>
      {:else}
        {#if status[index]?.[id]}<p class="failure">{status[index][id]}</p>{/if}
        <details class="asset-providers">
          <summary><Icon name="network" size={20} /> Network providers <Icon name="down" size={18} /></summary>
          <ProviderRoutes {n} scope="token" />
        </details>
      {/if}
    {/if}
    {#if message}<p class="notice failure" role="alert">{message}</p>{/if}
  {/if}
{/snippet}

{#if id}
  {@render identity(account.network === 'hypercore' ? null : () => run('refresh'), working)}
  {@render content()}
{:else}
  <dialog bind:this={dialog} aria-labelledby="token-title"
    oncancel={(e) => { if (saving) e.preventDefault(); else controller?.abort(); }}
    onclose={close}>
    <div class="row heading">
      <h2 id="token-title">{preview ? 'Review token' : 'Add token'}</h2>
      <CloseButton disabled={saving} onclick={() => dialog.close()} />
    </div>
    {@render content()}
  </dialog>
{/if}
