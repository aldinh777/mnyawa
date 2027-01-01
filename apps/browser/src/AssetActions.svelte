<script>
  import Icon from './Icon.svelte';

  let { receive, addToken, remove, removeLabel, addDisabled, removeDisabled } = $props();
</script>

<div class="asset-actions">
  <button disabled><Icon name="arrow" size={19} /> Send</button>
  <button class="primary" onclick={receive}><Icon name="import" size={19} /> Receive</button>
  <button disabled><Icon name="lock" size={17} /> Stake</button>
</div>
{#if addToken || remove}
  <div class="asset-management">
    {#if addToken}
      <button disabled={addDisabled} onclick={addToken}><Icon name="plus" size={16} /> Add token</button>
    {/if}
    {#if remove}
      <button class="asset-remove" disabled={removeDisabled} onclick={remove}><Icon name="trash" size={16} /> {removeLabel}</button>
    {/if}
  </div>
{/if}
