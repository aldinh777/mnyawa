<script>
  import CloseButton from './CloseButton.svelte';
  import Coin from './Coin.svelte';
  import Icon from './Icon.svelte';

  let { networks, monero, vault, shortcuts = $bindable(), online, fetchingQuote, priceOnly, quote } = $props();
  let dialog;
  const featured = $derived(networks.filter((n) => ['btc', 'eth', 'sol', 'near', 'sui'].includes(n.slug)));
  const keys = [
    ['G', 'Switch group'], ['W', 'Switch wallet'],
    ['E', 'Rename group'], ['N', 'New wallet'],
    ['I', 'Add account'], ['R', 'Refresh wallet'],
    ['T', 'Theme'],
  ];

  export function showModal() {
    dialog.showModal();
    dialog.scrollTop = 0;
  }
</script>

<dialog class="help-dialog" bind:this={dialog} aria-labelledby="help-title">
  <div class="help-title">
    <h2 id="help-title">Wallet help</h2>
    <span>{vault ? 'Experimental' : 'Watch only'}</span>
    <CloseButton label="Close help" onclick={() => dialog.close()} />
  </div>
  <div class="help-content">
    <div class="help-overview">
      <div class="help-networks">
        <div aria-hidden="true">
          {#each featured as n}<Coin {n} size={28} />{/each}
        </div>
        <b>{networks.length} networks</b>
      </div>
      <small>Native balances only · No signing or sending</small>
    </div>

    <div class="help-facts">
      <div>
        <Icon name="wallet" />
        <div>
          <b>Browser only · No terminal sync</b>
          <small>Addresses and balances are unencrypted. Closing private tabs or clearing site data can erase wallets.</small>
        </div>
      </div>
      {#if vault}
        <div>
          <Icon name="lock" />
          <div>
            <b>Seeds encrypted locally</b>
            <small>Keep an offline backup to recover after data loss.</small>
          </div>
        </div>
      {/if}
      <div>
        <Icon name="network" />
        <div>
          <b>Shared on open or switch</b>
          <div class="help-sharing">
            <span>Balances <Icon name="arrow" size={13} /> Address</span>
            <span>Prices <Icon name="arrow" size={13} /> Asset ID</span>
          </div>
          <small>Some providers block browser requests.</small>
        </div>
      </div>
    </div>

    <label class="shortcut-switch">
      Single-key shortcuts
      <input type="checkbox" role="switch" bind:checked={shortcuts} />
    </label>
    {#if shortcuts}
      <div class="help-keys">
        {#each keys as [key, action]}
          <span><kbd>{key}</kbd>{action}</span>
        {/each}
      </div>
    {/if}

    <details class="provider-card help-price">
      <summary>
        {#if monero}<Coin n={monero} size={28} />{/if}
        <b>Monero price</b>
        <span>XMR / USD</span>
        <Icon name="down" size={16} />
      </summary>
      <div class="provider-route">
        <small>A public address cannot show a Monero balance. {#if vault}In a saved seed wallet, choose Add account → Monero to scan locally.{/if}</small>
        {#if monero}
          <dl>
            <dt>Primary</dt><dd>{monero.priceProviders[0]}</dd>
            <dt>Backup</dt><dd>{monero.priceProviders[1]}</dd>
          </dl>
        {/if}
        <button class="secondary" aria-busy={fetchingQuote} disabled={!monero || fetchingQuote || !online} onclick={priceOnly}>
          <Icon name="chart" size={18} /> {fetchingQuote ? 'Fetching XMR price…' : 'Fetch XMR price'}
        </button>
        <output aria-live="polite">{quote}</output>
      </div>
    </details>
  </div>
</dialog>
