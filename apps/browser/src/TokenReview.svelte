<script>
  import Coin from './Coin.svelte';

  let { n, preview, label, account, hidden, quantity } = $props();
  const token = $derived(preview.token);
</script>

<div class="token-review">
  <div class="identity review">
    <Coin {n} size={40} />
    <div>
      <strong><bdi>{token.symbol}</bdi></strong>
      <small>{n.name} · {token.decimals} decimals</small>
    </div>
  </div>
  {#if preview.balanceFailed || preview.row.balance === null}
    <p class="notice">Balance unavailable. Save now and refresh later for a complete total.</p>
  {:else if !hidden}
    <p>Balance <b>{quantity(preview.row.balance)}</b></p>
  {/if}
  <small>Verify the {label}. Symbols can be reused.</small>
  <code dir="ltr">{token.id}</code>
  {#if !hidden}
    <details>
      <summary>Your account</summary>
      <code dir="ltr">{account.address}</code>
    </details>
  {/if}
</div>
