<script>
  import { onMount, tick, untrack } from 'svelte';
  import { storage } from './store.js';
  import { lookup } from './bridge.js';
  import { themes, savedTheme } from './themes.js';
  import Icon from './Icon.svelte';
  import Artwork from './Artwork.svelte';

  let { core } = $props();
  const networks = untrack(() => core('networks'));
  const watchNetworks = networks.filter((n) => n.watch);
  const monero = networks.find((n) => n.slug === 'xmr');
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
  let theme = $state('paper'),
    preview = $state(null),
    themeDialog,
    themeWarning = $state('');
  const activeTheme = $derived(preview ?? theme);
  let online = $state(true),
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
  let group = $state('Main'),
    wallet = $state('Watch Only');
  let creating = $state(true),
    draftGroup = $state('Main'),
    draftWallet = $state('Watch Only');
  let newGroup = $state(''),
    renameDialog,
    renameInput,
    groupMenu = $state(),
    walletMenu = $state(),
    renameError = $state('');
  const groups = $derived([...new Set(accounts.map((a) => a.group))].sort());
  const walletsFor = (name) =>
    [...new Set(accounts.filter((a) => a.group === name).map((a) => a.wallet))].sort();
  let portfolio = $derived(core('portfolio', { accounts }));
  let walletRows = $derived(
    portfolio.rows
      .map((row, i) => ({ ...row, i }))
      .filter((row) => row.group === group && row.wallet === wallet)
      .sort((a, b) => a.account - b.account),
  );
  let accountNumbers = $derived([...new Set(walletRows.map((r) => r.account))]);
  let affected = $derived(
    index < 0 ? [] : walletRows.filter((r) => r.account === portfolio.rows[index]?.account),
  );
  let holdings = $derived(
    walletRows.filter((row) => {
      const n = chain(row.network);
      return [n.name, n.symbol].some((label) =>
        label.toLowerCase().includes(filter.trim().toLowerCase()),
      );
    }),
  );
  let matches = $derived(
    watchNetworks.filter((n) =>
      [n.name, n.symbol, n.slug].some((s) => s.toLowerCase().includes(query.trim().toLowerCase())),
    ),
  );
  const money = (s) => {
    if (s == null) return 'Unavailable';
    if (s.startsWith('<')) return s;
    const [whole, fraction] = s.replace(/^\$/, '').split('.');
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
      theme = savedTheme(localStorage.getItem('mnyawa-theme'));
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
        accounts = core('load', { accounts: saved });
        if (accounts.length) selectWallet(accounts[0].group, accounts[0].wallet);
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
    await tick();
    heading?.focus();
  }
  function selectWallet(g, w) {
    group = g;
    wallet = w;
    filter = '';
    notice = '';
  }
  async function chooseTheme() {
    preview = theme;
    await tick();
    themeDialog.showModal();
    themeDialog.querySelector('input:checked')?.focus();
  }
  function applyTheme(event) {
    event.preventDefault();
    theme = preview;
    try {
      localStorage.setItem('mnyawa-theme', theme);
      themeWarning = '';
    } catch {
      themeWarning = 'Theme applied for this tab only. Browser preferences could not be saved.';
    }
    themeDialog.close();
  }
  function shortcut(event) {
    if (
      busy ||
      event.defaultPrevented ||
      event.repeat ||
      event.altKey ||
      event.ctrlKey ||
      event.metaKey ||
      event.shiftKey ||
      event.target.closest('input, textarea, dialog, [contenteditable]')
    )
      return;
    if (event.key === 't' && !event.target.closest('select')) {
      event.preventDefault();
      chooseTheme();
      return;
    }
    if (stage !== 'list') return;
    if (event.target.closest('select') && !['g', 'w', 'e'].includes(event.key)) return;
    switch (event.key) {
      case 'g':
        groupMenu.focus();
        break;
      case 'w':
        walletMenu.focus();
        break;
      case 'e':
        editGroup();
        break;
      case 'n':
        startAdd(true);
        break;
      case 'i':
        startAdd(false);
        break;
      default:
        return;
    }
    event.preventDefault();
  }
  function startAdd(create) {
    creating = create;
    draftGroup = group;
    draftWallet = create ? '' : wallet;
    address = '';
    index = -1;
    selected = watchNetworks[0];
    navigate('add');
  }
  function reviewedAccount() {
    return core('review', {
      network: selected.slug,
      address,
      accounts,
      creating,
      group: draftGroup.trim(),
      wallet: draftWallet.trim(),
    });
  }
  function editGroup() {
    newGroup = group;
    renameError = '';
    renameDialog.showModal();
    renameInput.select();
  }
  async function rename(event) {
    event.preventDefault();
    if (busy) return;
    busy = true;
    try {
      const name = newGroup.trim();
      await save(core('rename', { accounts, group, newGroup: name }));
      selectWallet(name, wallet);
      renameDialog.close();
    } catch (e) {
      renameError = e.message;
    } finally {
      busy = false;
    }
  }
  function home() {
    index = -1;
    address = '';
    filter = '';
    if (!accounts.length) {
      group = draftGroup = 'Main';
      wallet = draftWallet = 'Watch Only';
      creating = true;
    } else if (!accounts.some((a) => a.group === group && a.wallet === wallet)) {
      const next = accounts.find((a) => a.group === group) ?? accounts[0];
      selectWallet(next.group, next.wallet);
    }
    navigate(accounts.length ? 'list' : 'add');
  }
  function choose(n) {
    selected = n;
    address = '';
    notice = '';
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
      reviewedAccount();
      navigate('review');
    } catch (e) {
      notice = e.message;
    }
  }
  function edit(i, action) {
    if (busy) return;
    index = i;
    selected = chain(accounts[i].network);
    address = accounts[i].address;
    if (action === 'refresh') refresh();
    else navigate(action);
  }
  async function save(next) {
    core('portfolio', { accounts: next });
    accounts = await store(next);
  }
  async function refresh() {
    if (busy || !ready) return;
    busy = true;
    notice = '';
    try {
      const fromList = stage === 'list';
      let i = index;
      if (i === -1) {
        const item = reviewedAccount();
        i = accounts.length;
        await save([...accounts, item]);
        selectWallet(item.group, item.wallet);
        index = i;
      }
      const failed = [];
      const item = { ...accounts[i] };
      const results = await Promise.allSettled(
        ['balance', 'price'].map((op) => lookup(core, op, item)),
      );
      for (const [j, key] of ['balance', 'price'].entries()) {
        if (results[j].status === 'fulfilled') item[key] = results[j].value;
        else failed.push(key);
      }
      if (failed.length < 2) await save(accounts.map((a, j) => (i === j ? item : a)));
      if (fromList) {
        index = -1;
        address = '';
        if (!failed.length) notice = selected.name + ' updated.';
      } else home();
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
      await save(core('remove', { accounts, index }));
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
      quote = money((await lookup(core, 'price', { network: monero.slug })).display);
    } catch {
      quote = 'Price unavailable. The provider may be offline or blocking browser requests.';
    } finally {
      busy = false;
    }
  }
</script>

<svelte:window onkeydown={shortcut} />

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

<div
  class="shell"
  data-theme={activeTheme}
  class:dark={activeTheme !== 'paper'}
  class:overview={stage === 'list'}
>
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
            stroke="var(--highlight)"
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
          class="theme-button"
          aria-label="Choose theme"
          aria-haspopup="dialog"
          aria-keyshortcuts="t"
          title="Choose theme (T)"
          onclick={chooseTheme}
        >
          <Icon name="palette" /><span>{themes.find((t) => t.id === activeTheme).name}</span><Icon
            name="down"
            size={15}
          />
        </button>
        <button class="icon" disabled={busy} aria-label="Help" onclick={() => help.showModal()}>
          <Icon name="help" />
        </button>
      </div>
    </header>
    <section>
      {#if themeWarning}<div class="notice" role="status">{themeWarning}</div>{/if}
      {#if stage === 'list'}
        <div class="row heading portfolio-title">
          <h1 tabindex="-1" bind:this={heading}>Portfolio</h1>
          <div class="row actions">
            <button
              class="small outline"
              aria-keyshortcuts="n"
              title="New wallet (n)"
              disabled={busy}
              onclick={() => startAdd(true)}><Icon name="wallet" size={18} />New wallet</button
            >
            <button
              class="primary small"
              aria-keyshortcuts="i"
              title="Add account (i)"
              disabled={busy}
              onclick={() => startAdd(false)}
            >
              <Icon name="plus" /> Add account
            </button>
          </div>
        </div>
        <div class="summary">
          <div class="row">
            <span class="caption"
              ><Icon name="chart" size={17} />Total Portfolio · USD · All wallets</span
            >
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
          <span
            >{portfolio.priced === accounts.length
              ? 'Saved readings'
              : portfolio.priced
                ? 'Partial total'
                : 'No readings yet'} · {portfolio.priced}
            of {accounts.length} holdings priced</span
          >
          <div class="selectors">
            <label
              ><span class="caption"><Icon name="group" size={16} />Group</span>
              <select
                disabled={busy}
                bind:this={groupMenu}
                aria-keyshortcuts="g"
                title="Switch group (g)"
                value={group}
                onchange={(e) =>
                  selectWallet(e.currentTarget.value, walletsFor(e.currentTarget.value)[0])}
              >
                {#each groups as g}<option value={g}>{g}</option>{/each}
              </select>
            </label>
            <button
              class="rename"
              aria-keyshortcuts="e"
              title="Edit group (e)"
              disabled={busy}
              onclick={editGroup}><Icon name="edit" size={15} />Edit group</button
            >
            <label
              ><span class="caption"><Icon name="wallet" size={16} />Wallet</span>
              <select
                disabled={busy}
                bind:this={walletMenu}
                aria-keyshortcuts="w"
                title="Switch wallet (w)"
                value={wallet}
                onchange={(e) => selectWallet(group, e.currentTarget.value)}
              >
                {#each walletsFor(group) as w}<option value={w}>{w}</option>{/each}
              </select>
            </label>
          </div>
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
        <details class="providers">
          <summary
            ><span class="caption"><Icon name="network" size={16} />Refresh providers</span
            ></summary
          >
          <p class="minor">
            Refresh sends the public address to the balance provider and only the asset to the price
            provider. Backups may be used on failure.
          </p>
          {#each [...new Set(walletRows.map((r) => r.network))] as slug}
            <b>{chain(slug).name}</b>{@render sources(chain(slug))}
          {/each}
        </details>
        {#each holdings as row}
          {@const i = row.i}
          {@const n = chain(row.network)}
          <article>
            <button
              class="identity"
              disabled={busy}
              title="View details"
              onclick={() => showDetails(i)}
            >
              {@render coin(n)}<span>
                <b>{n.name}</b><small>
                  Account {accountNumbers.indexOf(row.account) + 1} · {n.kind}
                </small>
              </span>
            </button>
            <div>
              <b>
                {hidden
                  ? '••••••'
                  : row.balance === null
                    ? 'Unavailable'
                    : row.compact + ' ' + n.symbol}
              </b><small>Balance · {stamp(accounts[i].balance?.time)}</small>
            </div>
            <div>
              <b>{money(row.price)}</b><small>Unit price · {stamp(accounts[i].price?.time)}</small>
            </div>
            <div class="usd">
              <b>{hidden ? '••••••' : money(row.value)}</b><small>USD balance</small>
            </div>
            <div class="row">
              <button
                class="icon"
                aria-label={'Refresh ' + n.name}
                title={'Refresh now · Address to ' +
                  n.balanceHosts +
                  ' · Price via ' +
                  n.priceHosts}
                disabled={busy || !online}
                class:updating={busy && index === i}
                onclick={() => edit(i, 'refresh')}
              >
                <Icon name="refresh" />
              </button>
              <button
                class="icon"
                aria-label={'Delete account for ' + n.name}
                title="Delete account"
                disabled={busy}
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
        <h1 tabindex="-1" bind:this={heading}>{creating ? 'Create wallet' : 'Add account'}</h1>
        <p>
          {creating ? 'Track a public address in a watch-only wallet.' : group + ' / ' + wallet}
        </p>
        <form onsubmit={review}>
          {#if creating}
            <div class="names">
              <label
                >Group name<input
                  required
                  maxlength="18"
                  autocomplete="off"
                  bind:value={draftGroup}
                  list="groups"
                /></label
              >
              <datalist id="groups"
                >{#each groups as g}<option value={g}></option>{/each}</datalist
              >
              <label
                >Wallet name<input
                  required
                  maxlength="18"
                  autocomplete="off"
                  placeholder="Wallet name"
                  bind:value={draftWallet}
                /></label
              >
            </div>
            <small>Use an existing group or enter a new name.</small>
          {/if}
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
              required
            ></textarea>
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
        </form>
      {:else}
        <button
          class="link"
          disabled={busy}
          onclick={() => (stage === 'review' ? navigate('add') : home())}
        >
          <Icon name="back" /> Back
        </button>
        <h1 tabindex="-1" bind:this={heading}>
          {stage === 'remove' ? 'Delete account?' : 'Review address'}
        </h1>
        <p>
          {stage === 'remove' ? group : draftGroup} / {stage === 'remove' ? wallet : draftWallet}
        </p>
        <div class="identity review">
          {@render coin(selected)}
          <div><b>{selected.name} · {selected.symbol}</b><small>{selected.scope}</small></div>
        </div>
        <code>{address}</code>
        {#if stage === 'remove'}
          <p>
            Delete this account and saved readings from this browser for {affected
              .map((r) => chain(r.network).name)
              .join(', ')}.
            {#if affected.length === walletRows.length}This wallet will also disappear.{/if}
            Funds and other devices are unaffected.
          </p>
          <button class="primary" disabled={busy} onclick={remove}>Remove from browser</button>
        {:else}
          {@render sources(selected)}
          <p class="minor">
            The listed backup may be used if the first provider fails. No transaction history is
            requested.
          </p>
          <button class="primary" disabled={busy || !online} onclick={refresh}>
            {busy ? 'Updating…' : 'Save and fetch'}
            <Icon name="arrow" />
          </button>
        {/if}
      {/if}
      {#if storageError}<div class="notice" role="alert">{storageError}</div>{/if}

      {#if notice}<div class="notice" role="alert">{notice}</div>{/if}
      {#if !online}<div class="notice">Offline · Connect to add an account or refresh balances.</div>{/if}
    </section>
    <footer>
      <Icon name="shield" size={16} /> Saved only in this browser. Clearing site data removes your portfolio.
    </footer>
  </main>
  <dialog
    class="appearance"
    bind:this={themeDialog}
    aria-labelledby="theme-heading"
    onclose={() => (preview = null)}
  >
    <div class="row heading">
      <h2 id="theme-heading">Choose theme</h2>
      <button class="icon" aria-label="Cancel theme preview" onclick={() => themeDialog.close()}
        ><Icon name="close" /></button
      >
    </div>
    <form onsubmit={applyTheme}>
      <div class="themes">
        {#each themes as option}
          <label data-theme={option.id} class:chosen={preview === option.id}>
            <input
              type="radio"
              name="appearance"
              value={option.id}
              bind:group={preview}
              aria-label={option.name}
            />
            <span class="sample" aria-hidden="true">
              <i></i><i></i><i></i>
            </span>
            <span class="row heading"
              >{option.name}{#if preview === option.id}<Icon name="check" size={17} />{/if}</span
            >
            <small>{option.description}</small>
          </label>
        {/each}
      </div>
      <button class="primary">Apply theme</button>
      <button type="button" class="secondary" onclick={() => themeDialog.close()}>Cancel</button>
    </form>
  </dialog>
  <dialog
    bind:this={renameDialog}
    aria-label="Rename group"
    oncancel={(e) => {
      if (busy) e.preventDefault();
    }}
  >
    <h2>Rename group</h2>
    <p>This changes the group name for every wallet in {group}.</p>
    <form onsubmit={rename}>
      <label
        >New group name<input
          required
          maxlength="18"
          bind:this={renameInput}
          bind:value={newGroup}
          autocomplete="off"
        /></label
      >
      {#if renameError}<p role="alert">{renameError}</p>{/if}
      <button class="primary" disabled={busy}>Save name</button>
      <button type="button" class="secondary" disabled={busy} onclick={() => renameDialog.close()}
        >Cancel</button
      >
    </form>
  </dialog>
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
          {@render coin(n)}<span>{n.name}</span><small>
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
          <Icon name="copy" /> Copy address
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
      Opening your portfolio contacts no providers. Check Refresh providers before using the refresh button.
      Some services block direct requests from browsers.
    </p>
    <p>
      Press T to choose a theme. Portfolio keys · G for group, W for wallet, E to rename the group,
      N for a new wallet and I to add an account.
    </p>
    <h2 class="quote-title">Monero price</h2>
    <p>Public addresses cannot reveal Monero balances. This lookup requests only the USD price.</p>
    {@render sources(monero)}
    <button class="secondary" disabled={busy || !online} onclick={priceOnly}>Fetch XMR price</button
    >
    <p aria-live="polite">{quote}</p>
  </dialog>
</div>
