<script>
  import Icon from './Icon.svelte';

  let { n, scope = 'all' } = $props();
  const solNote = $derived(n.slug === 'sol' ? 'MoltNode may forward requests to QuickNode, PublicNode or Solana.' : null);
</script>

{#snippet route(icon, title, shared, hosts, note = null, together = false)}
  {@const endpoints = hosts.filter(Boolean)}
  <div class="provider-route">
    <div class="provider-kind">
      <Icon name={icon} size={17} />
      <b>{title}</b>
      <small>{shared}</small>
    </div>
    <div class="provider-path">
      {#each endpoints as host, i}
        {#if i}
          {#if together}<Icon name="plus" size={16} />{:else}<Icon name="arrow" size={16} />{/if}
        {/if}
        <div class="provider-host">
          {#if endpoints.length > 1 && !together}
            <small>{i ? 'Backup' : 'Primary'}</small>
          {/if}
          <b>{host}</b>
        </div>
      {/each}
    </div>
    {#if note}<small>{note}</small>{/if}
  </div>
{/snippet}

{#if scope !== 'token'}
  {#if n.watch}
    {@render route('wallet', 'Balance', n.slug === 'hypercore' ? 'Public address for Spot and Earn' : 'Public address', n.balanceProviders, solNote)}
  {:else if n.scanNode}
    {@render route('wallet', 'Balance', 'Manual scan only', [n.scanNode], 'Scans request public blocks without sharing your address. Refresh updates the price only.')}
  {/if}
  {#if scope !== 'scan' && n.staking.length && (!n.stakeLink || scope !== 'review')}
    {@render route('lock', 'Staking', n.stakeLink ? 'Only when linked · ' + n.stakeLink : n.slug === 'near' ? 'Public address and pool IDs' : 'Public address', n.staking, null, n.slug === 'near')}
  {/if}
  {@render route('chart', scope === 'scan' ? 'Price after saving' : 'Price', n.symbol + ' only', n.priceProviders)}
{/if}
{#if n.tokens && (scope === 'all' || scope === 'token')}
  {@render route('wallet', 'Token balance', 'Public address and token ID', n.tokenProviders, scope === 'token' ? solNote : null)}
  {@render route('chart', 'Token price', 'Network and token ID', ['coins.llama.fi'])}
{:else if n.slug === 'hypercore' && scope !== 'scan'}
  {@render route('chart', 'Spot and Earn prices', 'No address', n.balanceProviders)}
{/if}
