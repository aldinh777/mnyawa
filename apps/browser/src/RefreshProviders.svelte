<script>
  import CloseButton from './CloseButton.svelte';
  import Coin from './Coin.svelte';
  import Icon from './Icon.svelte';

  let { networks } = $props();
  let dialog;

  export function showModal() {
    dialog.showModal();
    dialog.scrollTop = 0;
  }
</script>

{#snippet providers(icon, title, shared, hosts)}
  <div class="provider-route">
    <div class="provider-kind">
      <Icon name={icon} size={17} />
      <b>{title}</b>
      <small>{shared}</small>
    </div>
    <dl>
      <dt>Primary</dt>
      <dd>{hosts[0]}</dd>
      {#if hosts[1]}
        <dt>Backup</dt>
        <dd>{hosts[1]}</dd>
      {/if}
    </dl>
  </div>
{/snippet}

<dialog class="provider-dialog" bind:this={dialog} aria-labelledby="provider-title">
  <div class="provider-title">
    <Icon name="network" size={23} />
    <h2 id="provider-title">Refresh providers</h2>
    <CloseButton label="Close refresh providers" onclick={() => dialog.close()} />
  </div>
  <div class="provider-content">
    <p class="provider-intro">Opening or switching wallets refreshes all holdings. A backup may handle a request if the primary provider fails.</p>
    <div class="provider-privacy">
      <span><Icon name="wallet" size={19} /><b>Balances</b><small>Address shared</small></span>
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
          {#if n.watch}
            {@render providers('wallet', 'Balance', 'Public address', n.balanceProviders)}
          {/if}
          {@render providers('chart', 'Price', n.symbol + ' only', n.priceProviders)}
        </details>
      {/each}
    {:else}
      <div class="provider-empty">
        <Icon name="group" size={28} />
        <b>No networks yet</b>
        <small>Add an account to see its refresh providers here.</small>
      </div>
    {/if}
  </div>
</dialog>
