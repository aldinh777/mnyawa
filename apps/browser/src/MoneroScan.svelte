<script>
  import { onDestroy, tick } from 'svelte';
  import CloseButton from './CloseButton.svelte';
  import Coin from './Coin.svelte';

  let { network, seed, account, store, loadVault, online, commit,
    active = $bindable(''), scanState = $bindable('') } = $props();
  let dialog, password = $state(), worker;
  let restart = $state(false), height = $state(''), error = $state('');
  let stats = $state.raw(null), saved = $state(null), initialized = $state(false);
  let first = $state(null), owner = $state('');
  const running = $derived(!!active);
  const starting = $derived(!account || restart);
  const remaining = $derived(stats ? stats.height - stats.next : 0);
  const eta = $derived(stats?.rate ? Math.ceil(remaining / stats.rate) : 0);

  let timer;
  function idle() {
    clearTimeout(timer);
    if (!running && dialog.open) timer = setTimeout(() => dialog.close(), 120000);
  }
  export async function open() {
    if (!running) {
      height = '';
      restart = false;
      if (!account || owner !== seed?.id) reset();
    }
    await tick();
    dialog.showModal();
    idle();
    dialog.scrollTop = 0;
  }
  function reset() {
    stats = saved = first = null;
    error = scanState = '';
    initialized = false;
  }
  function finish(label, message = '') {
    worker?.terminate();
    worker = undefined;
    active = '';
    scanState = label;
    error = message;
    idle();
    restart = false;
    height = '';
  }
  export function pause() {
    if (!running || scanState === 'Pausing') return;
    scanState = 'Pausing';
    worker?.postMessage('pause');
  }
  $effect(() => {
    if (active && active !== seed?.id) pause();
    if (!active && owner !== seed?.id) reset();
  });
  onDestroy(() => { clearTimeout(timer); worker?.terminate(); });

  async function start(event) {
    event.preventDefault();
    if (running || !seed || !online) return;
    clearTimeout(timer);
    const id = seed.id;
    const address = account?.address;
    const restore = starting ? Number(height) : null;
    const pass = new TextEncoder().encode(password.value);
    password.value = '';
    reset();
    owner = active = id;
    scanState = 'Unlocking';
    try {
      const [{ script, module }, record, checkpoint] = await Promise.all([
        loadVault(), store.readVault(id), restore === null ? store.readScan(id) : null,
      ]);
      if (active !== seed?.id || scanState === 'Pausing') return finish('Paused');
      const url = URL.createObjectURL(new Blob([script], { type: 'text/javascript' }));
      try { worker = new Worker(url); } finally { URL.revokeObjectURL(url); }
      const scan = worker;
      scan.onerror = (event) => {
        event.preventDefault();
        finish('Stopped', 'Scan worker stopped. Resume from the last saved block.');
      };
      scan.onmessage = async ({ data }) => {
        if (scan !== worker) return;
        if (data.type === 'progress') {
          initialized = true;
          if (scanState !== 'Pausing') scanState = 'Scanning';
          first = Math.min(first ?? data.next, data.next);
          stats = data;
        } else if (data.type === 'checkpoint') {
          try {
            await commit(id, data, !address && !initialized);
            if (scan !== worker) return;
            initialized = true;
            saved = data.next;
            if (scanState !== 'Pausing') scanState = 'Scanning';
            scan.postMessage('saved');
          } catch (e) {
            finish('Stopped', e.message);
          }
        } else if (data.type === 'complete') finish('Complete');
        else if (data.type === 'paused') finish('Paused');
        else finish('Stopped', data.message || 'Could not start the scan worker.');
      };
      scan.postMessage({ module, op: 9, pass, record, checkpoint, options: { address, restore } },
        [pass.buffer, record.buffer, ...(checkpoint ? [checkpoint.buffer] : [])]);
    } catch (e) {
      finish('Stopped', e.message);
    } finally {
      if (pass.byteLength) pass.fill(0);
    }
  }
</script>

<svelte:window onpagehide={pause} />
<dialog bind:this={dialog} aria-labelledby="scan-title" class="xmr-dialog"
  oncancel={(e) => { if (running && !initialized) e.preventDefault(); }}
  onclose={() => { clearTimeout(timer); if (password) password.value = ''; }}>
  <div class="row heading">
    <div class="identity"><Coin n={network} /><h2 id="scan-title">Monero scan</h2></div>
    <CloseButton disabled={running && !initialized} onclick={() => dialog.close()} />
  </div>
  {#if running || stats}
    <div class="xmr-progress">
      <div class="row heading"><b role="status">{scanState}</b>
        {#if stats}<span>{stats.next.toLocaleString()} / {stats.height.toLocaleString()} blocks</span>{/if}
      </div>
      {#if stats}
        <progress aria-label="Blocks scanned from restore point"
          max={Math.max(1, stats.height - first)} value={remaining ? stats.next - first : Math.max(1, stats.height - first)}></progress>
        <small>{remaining.toLocaleString()} remaining · {stats.rate.toFixed(1)} blocks/s
          {#if running && eta} · About {eta < 60 ? eta + ' s' : Math.ceil(eta / 60) + ' min'} left{/if}</small>
      {:else}
        <progress aria-label="Preparing scan"></progress>
      {/if}
      {#if saved != null && saved > 0 && stats && saved > first}
        <small>Last saved block #{(saved - 1).toLocaleString()}</small>
      {/if}
    </div>
  {/if}
  {#if running}
    <p>Closing this panel keeps the scan running. Switching wallets pauses it. Keep this tab open.</p>
    <button class="secondary" disabled={scanState === 'Pausing'} onclick={pause}>Pause scan</button>
  {:else}
    {#if error}<p class="notice failure" role="alert">{error}</p>{/if}
    <form onsubmit={start} oninput={idle}>
      <p>Scan this seed’s Cake Wallet BIP39 primary address only. Other accounts and subaddresses are excluded.</p>
      <p class="minor">Cake Wallet ({network.scanNode}) sees your IP address and block range. Keys and address stay local. The browser stores encrypted progress every 256 blocks. The address and completed balance are public on this device.</p>
      {#if starting}
        {#if account}<p class="notice">Restarting replaces saved progress after the first verified blocks. The last balance stays until completion.</p>{/if}
        <label>Restore height<input required type="number" inputmode="numeric" min="0" max="499999999" step="1" bind:value={height} /></label>
        <small>Choose a block before your first payment. Starting later misses funds. Height 0 can take days and use substantial data.</small>
      {/if}
      <label>Profile password<input required type="password" maxlength="128" autocomplete="off" bind:this={password} /></label>
      <button class="primary" disabled={!online || !seed}>{starting ? account ? 'Restart scan' : 'Start scan' : 'Resume scan'}</button>
      {#if account}
        <button type="button" class="secondary" onclick={() => { restart = !restart; password.value = ''; }}>
          {restart ? 'Keep saved progress' : 'Change restore height'}</button>
      {/if}
      {#if !online}<small>Reconnect to scan.</small>{/if}
    </form>
  {/if}
</dialog>
