<script>
  import { tick } from 'svelte';
  import Coin from './Coin.svelte';
  import Icon from './Icon.svelte';

  let { networks, selected, disabled, onchoose } = $props();
  let dialog, search;
  let query = $state('');
  const matches = $derived(
    networks.filter((n) =>
      [n.name, n.symbol, n.slug].some((s) => s.toLowerCase().includes(query.trim().toLowerCase())),
    ),
  );

  async function picker() {
    query = '';
    dialog.showModal();
    await tick();
    search?.focus();
  }

  function choose(n) {
    dialog.close();
    onchoose(n);
  }
</script>

<span class="label" id="net-label">Network</span>
<button
  type="button"
  class="select"
  {disabled}
  aria-haspopup="dialog"
  aria-labelledby="net-label choice"
  onclick={picker}
>
  {#if selected}
    <Coin n={selected} /><b id="choice">{selected.name}</b><span>{selected.symbol}</span>
  {:else}
    <b id="choice">Choose network</b>
  {/if}
  <Icon name="down" />
</button>
<dialog bind:this={dialog} aria-label="Choose a network">
  <div class="row heading">
    <h2>Choose network</h2>
    <button type="button" class="icon" aria-label="Close" onclick={() => dialog.close()}>
      <Icon name="close" />
    </button>
  </div>
  <div class="search">
    <Icon name="search" /><input
      aria-label="Search networks"
      bind:this={search}
      bind:value={query}
      placeholder="Search by network or ticker"
      onkeydown={(e) => {
        if (e.key !== 'Enter' || e.isComposing) return;
        e.preventDefault();
        if (matches.length) choose(matches[0]);
      }}
    />
  </div>
  <div class="options">
    {#each matches as n (n.slug)}
      <button type="button" class="option" class:active={n.slug === selected?.slug} onclick={() => choose(n)}>
        <Coin {n} /><span>{n.name}</span><small>{n.symbol}</small>
      </button>
    {:else}<p>No matching network</p>{/each}
  </div>
</dialog>
