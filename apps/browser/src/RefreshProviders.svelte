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
      {#each hosts.slice(1).filter(Boolean) as host}
        <dt>Backup</dt>
        <dd>{host}</dd>
      {/each}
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
            {@render providers('wallet', 'Balance', n.slug === 'hypercore' ? 'Public address for Spot and Earn' : 'Public address', n.balanceProviders)}
          {/if}
          {#if n.scanNode}
            <p class="minor">Manual scans request public blocks from {n.scanNode}. Refresh updates the price only.</p>
          {/if}
          {#if n.slug === 'sol'}
            <p class="minor">MoltNode may forward requests to QuickNode, PublicNode or Solana.</p>
          {/if}
          {#if n.staking.length}
            <div class="provider-route">
              <div class="provider-kind"><Icon name="wallet" size={17} /><b>Staking</b>
                <small>{n.stakeLink ? 'Only when linked · ' + n.stakeLink : n.slug === 'near' ? 'Public address and pool IDs' : 'Public address'}</small>
              </div>
              <dl><dt>Providers</dt><dd>{n.staking.join(n.slug === 'near' ? ' and ' : ' then ')}</dd></dl>
            </div>
          {/if}
          {@render providers('chart', 'Price', n.symbol + ' only', n.priceProviders)}
          {#if n.tokens}
            {@render providers('wallet', 'Token balance', 'Public address and token ID', n.tokenProviders)}
            {@render providers('chart', 'Token price', 'Network and token ID', ['coins.llama.fi'])}
          {:else if n.slug === 'hypercore'}
            {@render providers('chart', 'Spot and Earn prices', 'No address', n.balanceProviders)}
          {/if}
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
