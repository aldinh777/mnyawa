<script>
  import { onMount } from 'svelte';
  import CloseButton from './CloseButton.svelte';
  import Coin from './Coin.svelte';
  import Icon from './Icon.svelte';

  let { account, networks, token = null, label, hidden, busy, close, confirm } = $props();
  let dialog;
  let revealed = $state(false);
  let error = $state('');

  onMount(() => dialog.showModal());

  async function remove() {
    error = '';
    try {
      await confirm();
    } catch (e) {
      error = e.message;
    }
  }
</script>

<dialog class="remove-asset" bind:this={dialog} aria-labelledby="remove-title"
  closedby={busy ? 'none' : 'any'} onclose={close}
  oncancel={(event) => { if (busy) event.preventDefault(); }}>
  <div class="row heading">
    <h2 id="remove-title">Remove {token ? 'token' : 'account'}?</h2>
    <CloseButton label="Close removal" disabled={busy} onclick={() => dialog.close()} />
  </div>
  <p>{account.group} / {account.wallet}</p>
  {#if hidden && !revealed}
    <button class="secondary" onclick={() => revealed = true}><Icon name="eye" /> Show address</button>
  {:else}
    <code dir="ltr">{account.address}</code>
  {/if}
  <ul>
    {#each networks as n (n.slug)}
      <li><Coin {n} size={22} /> {n.name}</li>
    {/each}
  </ul>
  {#if token}
    <b><bdi>{token.symbol}</bdi> · {label}</b>
    <code dir="ltr">{token.id}</code>
    <p>Stop tracking this token in this browser. Your account and funds stay intact.</p>
  {:else}
    <p>This removes the account, tracked tokens and saved readings from this browser{networks.length > 1 ? ' on all listed networks' : ''}. Your wallet and funds stay intact.</p>
  {/if}
  {#if error}<p class="failure" role="alert">{error}</p>{/if}
  <div class="row removal-actions">
    <button class="secondary" disabled={busy} onclick={() => dialog.close()}>Cancel</button>
    <button class="primary" disabled={busy} onclick={remove}>
      <Icon name="trash" size={18} /> {busy ? 'Removing…' : 'Remove from browser'}
    </button>
  </div>
</dialog>
