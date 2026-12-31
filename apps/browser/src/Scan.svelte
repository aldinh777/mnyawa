<script>
  import { onDestroy, onMount, tick } from 'svelte';
  import Coin from './Coin.svelte';
  import { scanBalances, newAccounts } from './scan.js';
  let { core, candidates, chain, accounts, group, wallet, online, accept, close } = $props();
  const markers = {
    Queued: '…',
    Checking: '↻',
    Funded: '✓',
    'Funded, partial': '!',
    Zero: '○',
    Unknown: '×',
  };
  const samples = $derived(
    candidates.filter(
      (t) =>
        (t.network === 'btc' && t.path.startsWith("m/84'/0'/0'/0/")) ||
        ['eth', 'sol'].includes(t.network),
    ),
  );
  const networks = $derived([...new Set(candidates.map((c) => c.network))]);
  let phase = $state('review'),
    results = $state({}),
    additions = $state.raw([]),
    message = $state(''),
    heading = $state();
  const done = $derived(Object.values(results).filter((r) => r.funded).length);
  const failures = $derived(networks.filter((n) => results[n]?.failed?.length));
  const balances = $derived(core('portfolio', { accounts: additions }).rows);
  const controller = new AbortController();
  onDestroy(() => controller.abort());
  onMount(() => heading.focus());
  async function focusTitle() {
    await tick();
    heading?.focus();
  }
  async function start() {
    phase = 'running';
    focusTitle();
    try {
      await scanBalances(core, candidates, controller.signal, (n, result) => (results[n] = result));
      controller.signal.throwIfAborted();
      additions = newAccounts(
        core,
        networks.flatMap((n) => results[n].funded),
        accounts,
        group,
        wallet,
      );
      phase = 'done';
      focusTitle();
    } catch {
      if (controller.signal.aborted) return;
      message = 'Could not complete the scan. No accounts were added.';
      phase = 'error';
    }
  }
  async function save() {
    phase = 'saving';
    message = '';
    try {
      await accept(additions);
    } catch (e) {
      phase = 'done';
      message = e.message;
    }
  }
</script>

<h1 tabindex="-1" bind:this={heading}>
  {phase === 'review'
    ? 'Scan for balances?'
    : phase === 'running'
      ? 'Checking balances'
      : 'Scan results'}
</h1>
<p>{group} / {wallet} · <span class="success">Encrypted wallet saved</span></p>
{#if phase === 'review'}
  <p>
    Check these addresses against your wallet. Native balances at index 0 only · {networks.length}
    networks. No tokens or history.
  </p>
  <div class="scan-list">
    {#each samples as t}
      <div><b><Coin n={chain(t.network)} size={20} />{chain(t.network).name}</b><small>{t.path}</small><code>{t.address}</code></div>
    {/each}
  </div>
  <details class="providers">
    <summary>{candidates.length} addresses, paths and providers</summary>
    {#each candidates as t}
      <p><b><Coin n={chain(t.network)} size={20} />{chain(t.network).name}</b> · {t.path}</p>
      <code>{t.address}</code>
      <small>Balance · {chain(t.network).balanceHosts}</small>
      <small>Price after saving · {chain(t.network).priceHosts}</small>
    {/each}
  </details>
  <p class="notice">
    Providers and backups may link addresses. FastNEAR gets your public key. NEAR RPC providers
    verify up to eight names. Recovery words stay local.
  </p>
  <button class="primary" disabled={!online} onclick={start}>Start balance scan</button>
  <button class="secondary" onclick={close}>Skip scan</button>
{:else}
  <p role="status">{done} of {networks.length} networks checked · {failures.length} with errors</p>
  <progress aria-label="Networks checked" value={done} max={networks.length}></progress>
  {#if phase === 'running'}
    <button class="secondary" onclick={close}>Cancel scan</button>
  {:else}
    {#if phase !== 'error'}
      <h2>{additions.length ? 'New funded accounts' : 'No new funded accounts found'}</h2>
      {#if failures.length === networks.length}<p class="notice">
          Every network had errors. Funds may be missing from results.
        </p>{/if}
      <p>Zero balances and saved addresses are hidden. Failed checks remain unknown.</p>
      {#if failures.length}
        <details class="providers">
          <summary class="failure">Review failed checks</summary>
          {#each failures as n}<p>{chain(n).name} · {results[n].failed.join(', ')}</p>{/each}
        </details>
      {/if}
      <div class="scan-list">
        {#each additions as t, i}
          <div>
            <b><Coin n={chain(t.network)} size={20} />{chain(t.network).name} · {balances[i].balance} {chain(t.network).symbol}</b>
            <small>{t.path ?? 'Verified NEAR name'}</small><code>{t.address}</code>
          </div>
        {/each}
      </div>
      {#if additions.length}
        <p>
          Saving fetches USD prices. Opening or switching wallets refreshes balances and prices.
        </p>
        <button class="primary" disabled={phase === 'saving'} onclick={save}
          >Save funded accounts ({additions.length})</button
        >
      {/if}
    {/if}
    <button class="secondary" disabled={phase === 'saving'} onclick={close}
      >{additions.length ? 'Discard results' : 'Go to wallet'}</button
    >
  {/if}
  {#if message}<p class="notice failure" role="alert">{message}</p>{/if}
  <ul class="network-grid">
    {#each networks as n}
      {@const state = results[n]?.state ?? 'Queued'}
      <li data-state={state}>
        <b><Coin n={chain(n)} size={20} />{chain(n).name}</b>
        <small><span aria-hidden="true">{markers[state]}</span>{state}</small>
      </li>
    {/each}
  </ul>
{/if}
