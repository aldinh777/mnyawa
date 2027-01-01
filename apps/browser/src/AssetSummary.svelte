<script>
  import Icon from './Icon.svelte';

  let { children, n, row, item, status, hidden, stamp, money, quantity, changeColor } = $props();
  const symbol = $derived(row.symbol ?? n.symbol);
  const amount = $derived(hidden ? '••••••' : row.balance === null ? '—' : quantity(row.balance));
  const showStake = $derived(row.stake || (!row.id && !item.stake?.balance && n.staking.length && (!n.stakeLink || item.stake)));
</script>

{#snippet reading(time, state)}
  {#if time || state}
    <small class="asset-reading">
      {time ? stamp(time) : ''}
      {#if state}
        {#each state.split(' · ') as part}
          <span class:failure={/failed/i.test(part)} class:success={part.endsWith(' OK')}>{part}</span>
        {/each}
      {/if}
    </small>
  {/if}
{/snippet}

<div class="asset-summary">
  <div class="asset-banner">
    {@render children()}
    <div class="asset-amount" class:long={amount.length > 14}>
      <span class="sr-only">Balance</span>
      <strong>{amount}</strong>
      <b>{symbol}</b>
    </div>
    <div class="asset-worth">
      <span class="sr-only">{row.stake ? 'Native balance value' : 'Estimated value'}</span>
      {#if !hidden && row.value !== null}<b>{money(row.value)}</b>
      {:else if !hidden}<small>{row.balance === null ? 'Balance unavailable' : 'Value unavailable'}</small>{/if}
      {@render reading(item.balance?.time, status?.balance)}
    </div>
  </div>
  <div class="asset-market">
    <div>
      <span class="metric-title"><Icon name="chart" size={17} /> Unit price</span>
      <div class="metric-value">
        <b>{row.price ?? 'Unavailable'}</b>
        {#if row.change}<span class="change-badge {changeColor(row.change)}">{row.change} · 24h</span>{/if}
      </div>
      {@render reading(item.price?.time, status?.price)}
    </div>
    {#if showStake}
      <div>
        <span class="metric-title"><Icon name="lock" size={17} /> Staked{row.stake?.included ? ' · Included' : ''}</span>
        <div class="metric-value">
          <b>{hidden ? '••••••' : row.stake ? quantity(row.stake.balance) + ' ' + symbol : 'Unavailable'}</b>
          {#if row.stake?.value && !hidden}<small>{money(row.stake.value)}</small>{/if}
        </div>
        {@render reading(item.stake?.balance?.time, status?.stake)}
      </div>
    {/if}
  </div>
</div>
