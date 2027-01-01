<script>
  import ProviderRoutes from './ProviderRoutes.svelte';
  import CloseButton from './CloseButton.svelte';
  import Coin from './Coin.svelte';
  import Icon from './Icon.svelte';

  let { networks } = $props();
  const hasScan = $derived(networks.some((n) => n.scanNode));
  const hasWatch = $derived(networks.some((n) => n.watch));
  let dialog;

  export function showModal() {
    dialog.showModal();
    dialog.scrollTop = 0;
  }
</script>

<dialog class="provider-dialog" closedby="any" bind:this={dialog} aria-labelledby="provider-title">
  <div class="provider-title">
    <Icon name="network" size={23} />
    <h2 id="provider-title">Network providers</h2>
    <CloseButton label="Close network providers" onclick={() => dialog.close()} />
  </div>
  <div class="provider-content">
    <p class="provider-intro">Opening or switching wallets requests prices and available balances. A backup may handle a request if the primary provider fails.</p>
    <div class="provider-privacy">
      <span>
        <Icon name="wallet" size={19} /><b>Balances</b>
        <small>{!hasWatch ? 'No address shared' : hasScan ? 'Address shared except for XMR' : 'Address shared'}</small>
      </span>
      <span><Icon name="chart" size={19} /><b>Prices</b><small>Asset ID only</small></span>
    </div>
    {#if networks.length}
      <div class="provider-count">Networks <span>{networks.length}</span></div>
      {#each networks as n, i (n.slug)}
        <details class="provider-card" open={i === 0}>
          <summary>
            <Coin {n} size={28} />
            <b>{n.name}</b>
            <span>{n.symbol}</span>
            <Icon name="down" size={16} />
          </summary>
          <ProviderRoutes {n} />
        </details>
      {/each}
    {:else}
      <div class="provider-empty">
        <Icon name="group" size={28} />
        <b>No networks yet</b>
        <small>Add an account to see its network providers here.</small>
      </div>
    {/if}
  </div>
</dialog>
