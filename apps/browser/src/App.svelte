<script>
  import { onMount, tick, untrack } from 'svelte';
  import { storage } from './store.js';
  import { lookup } from './bridge.js';
  import Icon from './Icon.svelte';
  import Artwork from './Artwork.svelte';

  let { core } = $props();
  const networks = untrack(() => core('networks'));
  const chain = (slug) => networks.find((n) => n.slug === slug);
  let accounts = $state.raw([]),
    stage = $state('add'),
    selected = $state.raw(networks[0]);
  let address = $state(''),
    query = $state(''),
    index = $state(-1);
  let busy = $state(false),
    ready = $state(false),
    storageError = $state(''),
    notice = $state(''),
    quote = $state('');
  let dark = $state(false),
    online = $state(true),
    clock = $state(Date.now());
  let hidden = $state(false),
    filter = $state(''),
    detailIndex = $state(-1),
    copied = $state('');
  let dialog,
    help,
    search,
    details,
    heading = $state(),
    store;
  let portfolio = $derived(core('portfolio', { accounts }));
  let holdings = $derived(
    portfolio.rows
      .map((row, i) => ({ ...row, i }))
      .filter((row) => {
        const n = chain(row.network);
        return [n.name, n.symbol].some((label) =>
          label.toLowerCase().includes(filter.trim().toLowerCase()),
        );
      }),
  );
  let matches = $derived(
    networks.filter((n) =>
      [n.name, n.symbol, n.slug].some((s) => s.toLowerCase().includes(query.trim().toLowerCase())),
    ),
  );
  const money = (s) => {
    if (s == null) return 'Unavailable';
    const [whole, fraction] = s.split('.');
    return '$' + whole.replace(/\B(?=(\d{3})+(?!\d))/g, ',') + '.' + fraction;
  };
  function quantity(balance) {
    if (balance === null) return 'Unavailable';
    return balance.includes('.') ? balance.replace(/0+$/, '').replace(/\.$/, '') : balance;
  }
  async function showDetails(i) {
    copied = '';
    detailIndex = i;
    await tick();
    details.showModal();
  }
  async function copyAddress() {
    try {
      await navigator.clipboard.writeText(accounts[detailIndex].address);
      copied = 'Address copied';
    } catch {
      copied = 'Select and copy the address above.';
    }
  }
  const colors = {
    btc: '#e57904',
    eth: '#5367ce',
    xmr: '#ec6419',
    xbt: '#b25300',
    sol: '#4635a8',
    trx: '#c23434',
    ada: '#1c48b8',
    sui: '#3781bf',
    pol: '#753cce',
  };
  const stamp = (t) => {
    if (!t) return 'No reading';
    const min = Math.floor((clock / 1000 - t) / 60);
    return min < 1 ? 'Just now' : min < 60 ? min + ' min ago' : new Date(t * 1000).toLocaleString();
  };
  onMount(() => {
    try {
      dark = localStorage.getItem('mnyawa-theme') === 'dark';
    } catch {}
    const connectivity = () => (online = navigator.onLine);
    connectivity();
    window.addEventListener('online', connectivity);
    window.addEventListener('offline', connectivity);
    const timer = setInterval(() => (clock = Date.now()), 30000);
    (async () => {
      try {
        store = await storage();
        const saved = await store();
        core('portfolio', { accounts: saved });
        accounts = saved;
        stage = accounts.length ? 'list' : 'add';
        ready = true;
      } catch {
        storageError =
          'Browser storage is unavailable or unreadable. Allow site data and reload. No saved data was replaced.';
      }
    })();
    return () => {
      clearInterval(timer);
      window.removeEventListener('online', connectivity);
      window.removeEventListener('offline', connectivity);
    };
  });
  async function navigate(next) {
    stage = next;
    notice = '';
    quote = '';
    await tick();
    heading?.focus();
  }
  function home() {
    index = -1;
    address = '';
    filter = '';
    navigate(accounts.length ? 'list' : 'add');
  }
  function choose(n) {
    selected = n;
    address = '';
    notice = '';
    quote = '';
    dialog.close();
  }
  async function picker() {
    query = '';
    dialog.showModal();
    await tick();
    search.focus();
  }
  async function paste() {
    try {
      address = (await navigator.clipboard.readText()).trim();
      notice = '';
    } catch {
      notice = 'Paste directly into the public address field.';
    }
  }
  function review(event) {
    event.preventDefault();
    if (!ready || busy || !selected.watch) return;
    try {
      address = address.trim();
      core('review', { network: selected.slug, address, accounts });
      navigate('review');
    } catch (e) {
      notice = e.message;
    }
  }
  function edit(i, action) {
    index = i;
    selected = chain(accounts[i].network);
    address = accounts[i].address;
    navigate(action);
  }
  async function save(next) {
    core('portfolio', { accounts: next });
    accounts = await store(next);
  }
  async function refresh(live) {
    if (busy || !ready) return;
    busy = true;
    notice = '';
    try {
      let i = index;
      if (i === -1) {
        const item = core('review', { network: selected.slug, address, accounts });
        i = accounts.length;
        await save([...accounts, item]);
        index = i;
      }
      let failed = [];
      if (live) {
        const item = { ...accounts[i] };
        const results = await Promise.allSettled(
          ['balance', 'price'].map((op) => lookup(core, op, item)),
        );
        for (const [j, key] of ['balance', 'price'].entries()) {
          if (results[j].status === 'fulfilled') item[key] = results[j].value;
          else failed.push(key);
        }
        if (failed.length < 2) await save(accounts.map((a, j) => (i === j ? item : a)));
      }
      home();
      if (failed.length)
        notice =
          'Could not update ' +
          selected.symbol +
          ' ' +
          failed.join(' or ') +
          '. Your address is saved. A provider may be unavailable or blocking browser requests. Previous readings are retained.';
    } catch (e) {
      notice = e.message;
    } finally {
      busy = false;
    }
  }
  async function remove() {
    busy = true;
    try {
      await save(accounts.filter((_, j) => j !== index));
      home();
    } catch (e) {
      notice = e.message;
    } finally {
      busy = false;
    }
  }
  async function priceOnly() {
    busy = true;
    notice = '';
    quote = '';
    try {
      quote = money((await lookup(core, 'price', { network: selected.slug })).display);
    } catch {
      notice = 'Price unavailable. The provider may be offline or blocking browser requests.';
    } finally {
      busy = false;
    }
  }
</script>

{#snippet coin(n)}
  <span class="coin" style:background={colors[n.slug] || '#363439'} aria-hidden="true">
    {#if n.slug === 'eth'}♦{:else if n.slug === 'btc'}₿{:else}{n.symbol.slice(0, 2)}{/if}
  </span>
{/snippet}
{#snippet sources(n)}
  <dl>
    {#if n.watch}<dt>Address shared for balance</dt>
      <dd>{n.balanceHosts}</dd>{/if}
    <dt>Price request · {n.symbol} only</dt>
    <dd>{n.priceHosts}</dd>
  </dl>
{/snippet}

<div class="shell" class:dark class:overview={stage === 'list'}>
  {#if stage !== 'list'}
    <aside>
      <div class="wordmark" role="img" aria-label="Mnyala Wallet"></div>
      <svg class="contours" preserveAspectRatio="none" viewBox="0 0 650 840" aria-hidden="true">
        {#each Array(32) as _, i}
          <path
            d={'M-40 ' +
              (205 + i * 9) +
              ' C180 ' +
              (110 + i * 10) +
              ' 230 ' +
              (780 - i * 3) +
              ' 700 ' +
              (190 + i * 10)}
            fill="none"
            stroke="#ff9c52"
          />
        {/each}
      </svg>
      <Artwork />
      <div class="motto">Your keys.<br /><span>Your devices.</span></div>
    </aside>
  {/if}
  <main aria-busy={busy}>
    <header>
      <div class="wordmark" role="img" aria-label="Mnyala Wallet"></div>
      <div class="tools">
        <span class="mode"><Icon name="eye" size={17} /> Watch only</span>
        <button
          class="icon"
          aria-label={dark ? 'Light theme' : 'Dark theme'}
          onclick={() => {
            dark = !dark;
            try {
              localStorage.setItem('mnyawa-theme', dark ? 'dark' : 'light');
            } catch {}
          }}
        >
          <Icon name={dark ? 'sun' : 'moon'} />
        </button>
        <button class="icon" aria-label="Help" onclick={() => help.showModal()}>
          <Icon name="help" />
        </button>
      </div>
    </header>
    <section>
      {#if stage === 'list'}
        <div class="row heading">
          <h1 tabindex="-1" bind:this={heading}>Portfolio</h1>
          <button
            class="primary small"
            onclick={() => {
              address = '';
              index = -1;
              selected = networks[0];
              navigate('add');
            }}
          >
            <Icon name="plus" /> Add address
          </button>
        </div>
        <div class="summary">
          <div class="row">
            <span>
              {portfolio.priced === accounts.length ? 'Portfolio value' : 'Partial value'} · USD
            </span>
            <button
              class="icon mask"
              aria-label={hidden ? 'Show balances' : 'Hide balances'}
              aria-pressed={hidden}
              onclick={() => (hidden = !hidden)}
            >
              <Icon name={hidden ? 'hidden' : 'eye'} />
            </button>
          </div>
          <strong>{hidden ? '••••••' : money(portfolio.total)}</strong>
          <span>
            {portfolio.priced} of {accounts.length}
            {accounts.length === 1 ? 'address' : 'addresses'} priced · Saved readings
          </span>
        </div>
        <div class="row heading holdings">
          <h2>Holdings</h2>
          <div class="search">
            <Icon name="search" size={18} /><input
              aria-label="Filter holdings"
              type="search"
              bind:value={filter}
              placeholder="Search assets"
            />
          </div>
        </div>
        {#each holdings as row}
          {@const i = row.i}
          {@const n = chain(row.network)}
          <article>
            <button class="identity" title="View details" onclick={() => showDetails(i)}>
              {@render coin(n)}<span>
                <b>{n.name}</b><small>
                  {hidden
                    ? '••••••'
                    : row.address.length > 18
                      ? row.address.slice(0, 8) + '…' + row.address.slice(-6)
                      : row.address}
                </small>
              </span>
            </button>
            <div>
              <b>
                {hidden
                  ? '••••••'
                  : row.balance === null
                    ? 'Unavailable'
                    : quantity(row.balance) + ' ' + n.symbol}
              </b><small>Balance · {stamp(accounts[i].balance?.time)}</small>
            </div>
            <div>
              <b>{hidden ? '••••••' : money(row.value)}</b><small>
                Price {money(row.price)} · {stamp(accounts[i].price?.time)}
              </small>
            </div>
            <div class="row">
              <button
                class="icon"
                aria-label={'Refresh ' + n.name}
                title="Refresh"
                onclick={() => edit(i, 'review')}
              >
                <Icon name="refresh" />
              </button>
              <button
                class="icon"
                aria-label={'Remove ' + n.name}
                title="Remove"
                onclick={() => edit(i, 'remove')}
              >
                <Icon name="trash" />
              </button>
            </div>
          </article>
        {:else}
          <p>
            No matching assets. <button class="link" onclick={() => (filter = '')}>
              Clear search
            </button>
          </p>
        {/each}
      {:else if stage === 'add'}
        {#if accounts.length}<button class="link" disabled={busy} onclick={home}>
            <Icon name="back" /> Portfolio
          </button>{/if}
        <h1 tabindex="-1" bind:this={heading}>
          {selected.watch ? 'Import address' : 'Monero price'}
        </h1>
        <p>
          {selected.watch
            ? 'Track your balance and its USD value using a public wallet address.'
            : 'Monero balances are private. You can check the XMR price without entering an address.'}
        </p>
        <form onsubmit={review}>
          <span class="label" id="net-label">Network</span>
          <button
            type="button"
            class="select"
            disabled={busy}
            aria-haspopup="dialog"
            aria-labelledby="net-label choice"
            onclick={picker}
          >
            {@render coin(selected)}<b id="choice">{selected.name}</b><span>
              {selected.symbol}
            </span><Icon name="down" />
          </button>
          {#if selected.watch}
            <label for="address">Public address</label>
            <div class="entry">
              <textarea
                id="address"
                bind:value={address}
                oninput={() => (notice = '')}
                onkeydown={(event) => {
                  if (event.key === 'Enter' && !event.isComposing) review(event);
                }}
                rows="3"
                placeholder={'Enter your ' + selected.name + ' address'}
                spellcheck="false"
                autocapitalize="off"
                autocomplete="off"
                required></textarea>
              <button class="paste" type="button" onclick={paste}>
                <Icon name="paste" size={15} /> Paste
              </button>
            </div>
            <div class="hint">
              <Icon name="shield" size={17} /> Never enter a private key or recovery phrase.
            </div>
            <button class="primary" disabled={!ready || busy}>
              Review address <Icon name="arrow" />
            </button>
          {:else}
            {@render sources(selected)}
            {#if quote}<h2 aria-live="polite">{quote} USD</h2>{/if}
            <button class="primary" type="button" disabled={!online || busy} onclick={priceOnly}>
              {busy ? 'Fetching…' : 'Fetch USD price'}
              <Icon name="refresh" />
            </button>
          {/if}
        </form>
      {:else}
        <button
          class="link"
          disabled={busy}
          onclick={() => (index === -1 ? navigate('add') : home())}
        >
          <Icon name="back" /> Back
        </button>
        <h1 tabindex="-1" bind:this={heading}>
          {stage === 'remove'
            ? 'Remove address?'
            : index === -1
              ? 'Review address'
              : 'Refresh address'}
        </h1>
        <div class="identity review">
          {@render coin(selected)}
          <div><b>{selected.name} · {selected.symbol}</b><small>{selected.scope}</small></div>
        </div>
        <code>{address}</code>
        {#if stage === 'remove'}
          <p>
            This removes the address and saved readings from this browser. Your funds and other
            devices are unaffected.
          </p>
          <button class="primary" disabled={busy} onclick={remove}>Remove from browser</button>
        {:else}
          {@render sources(selected)}
          <p class="minor">
            The listed backup may be used if the first provider fails. No transaction history is
            requested.
          </p>
          <button class="primary" disabled={busy || !online} onclick={() => refresh(true)}>
            {busy ? 'Updating…' : index === -1 ? 'Save and fetch' : 'Refresh balance and price'}
            <Icon name="arrow" />
          </button>
          {#if index === -1}<button
              class="secondary"
              disabled={busy || !ready}
              onclick={() => refresh(false)}
            >
              Save offline
            </button>{/if}
        {/if}
      {/if}
      {#if storageError}<div class="notice" role="alert">{storageError}</div>{/if}

      {#if notice}<div class="notice" role="alert">{notice}</div>{/if}
      {#if !online}<div class="notice">Offline · Live updates are unavailable.</div>{/if}
    </section>
    <footer>
      <Icon name="shield" size={16} /> Saved only in this browser. Clearing site data removes your portfolio.
    </footer>
  </main>
  <dialog bind:this={dialog} aria-label="Choose a network">
    <div class="row heading">
      <h2>Choose network</h2>
      <button class="icon" aria-label="Close" onclick={() => dialog.close()}>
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
          if (e.key === 'Enter' && matches.length) choose(matches[0]);
        }}
      />
    </div>
    <div class="options">
      {#each matches as n (n.slug)}
        <button class="option" class:active={n.slug === selected.slug} onclick={() => choose(n)}>
          {@render coin(n)}<span>{n.name}{n.watch ? '' : ' · Price only'}</span><small>
            {n.symbol}
          </small>
        </button>
      {:else}<p>No matching network</p>{/each}
    </div>
  </dialog>
  <dialog bind:this={details} aria-label="Holding details" onclose={() => (detailIndex = -1)}>
    {#if detailIndex >= 0 && accounts[detailIndex]}
      {@const a = accounts[detailIndex]}
      {@const n = chain(a.network)}
      {@const row = portfolio.rows[detailIndex]}
      <div class="row heading">
        <div class="identity">
          {@render coin(n)}
          <h2>{n.name}</h2>
        </div>
        <button class="icon" aria-label="Close details" onclick={() => details.close()}>
          <Icon name="close" />
        </button>
      </div>
      <p>{n.scope}</p>
      <dl>
        <dt>Balance</dt>
        <dd>{hidden ? '••••••' : quantity(row.balance)} {n.symbol} · {stamp(a.balance?.time)}</dd>
        <dt>USD price</dt>
        <dd>{money(row.price)} · {stamp(a.price?.time)}</dd>
        <dt>Estimated value</dt>
        <dd>{hidden ? '••••••' : money(row.value)}</dd>
        <dt>Public address</dt>
        <dd><code>{hidden ? '••••••' : a.address}</code></dd>
      </dl>
      {#if hidden}<button class="secondary" onclick={() => (hidden = false)}>
          Show balances and address
        </button>
      {:else}<button class="secondary" onclick={copyAddress}>
          <Icon name="paste" /> Copy address
        </button>
        <div aria-live="polite">{copied}</div>{/if}
    {/if}
  </dialog>
  <dialog bind:this={help} aria-label="About watch-only access">
    <div class="row heading">
      <h2>Watch-only access</h2>
      <button class="icon" aria-label="Close help" onclick={() => help.close()}>
        <Icon name="close" />
      </button>
    </div>
    <p>
      Track native balances on 30 networks and check the Monero price. Mnyala cannot sign or send
      funds.
    </p>
    <p>
      Your public addresses and readings stay unencrypted in this browser profile. They are separate
      from the terminal app. Private browsing or clearing site data can erase them.
    </p>
    <p>
      Saving offline contacts no providers. Review the providers before each refresh. Some services
      block direct requests from browsers.
    </p>
  </dialog>
</div>
