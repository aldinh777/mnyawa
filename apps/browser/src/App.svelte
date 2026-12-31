<script>
  import { onMount, tick, untrack } from 'svelte';
  import { lookup, refreshRows } from './bridge.js';
  import { themes, savedTheme } from './themes.js';
  import CloseButton from './CloseButton.svelte';
  import Icon from './Icon.svelte';
  import WordmarkGradient from './WordmarkGradient.svelte';
  import Artwork from './Artwork.svelte';
  import { fieldFlames, flare } from './flames.js';
  import CursorTrail from './CursorTrail.svelte';

  import Scan from './Scan.svelte';
  import Seed from './Seed.svelte';

  let { core, store, profile, loadVault, initialTheme = savedTheme(null) } = $props();
  let candidates = $state.raw([]);
  function imported(targets) {
    candidates = targets;
    navigate('scan');
  }
  async function saveScanned(additions) {
    await save([...accounts, ...additions]);
    home();
    if (!online) return;
    busy = true;
    try {
      await updateRows(
        walletRows.map((r) => r.i),
        true,
      );
    } catch (e) {
      notice = e.message;
    } finally {
      busy = false;
    }
  }
  let seedAction = $state(''),
    path = $state('');
  const initial = untrack(() => (loadVault ? 'welcome' : 'add'));
  let motionPaused = $state(false);
  const networks = $derived(core ? core('networks') : []);
  const watchNetworks = $derived(networks.filter((n) => n.watch));
  const monero = $derived(networks.find((n) => n.slug === 'xmr'));
  const chain = (slug) => networks.find((n) => n.slug === slug);
  let updated = $state.raw(null);
  const current = $derived(updated ?? profile);
  const accounts = $derived(current?.accounts ?? []);
  const menu = $derived(current?.menu);
  const group = $derived(menu?.group || 'Main');
  const wallet = $derived(menu?.wallet ?? 'Watch Only');
  const ready = $derived(Boolean(core && store && profile));
  let stage = $state(untrack(() => profile?.menu.groups.length ? 'list' : initial)),
    selected = $state.raw(null);
  let addressField = $state();
  let address = $state(''),
    query = $state(''),
    index = $state(-1);
  let busy = $state(false),
    notice = $state(''),
    quote = $state('');
  let theme = $state(untrack(() => initialTheme)),
    themePicker = $state(),
    themeOpen = $state(false),
    themeWarning = $state('');
  let online = $state(true),
    clock = $state(Date.now());
  let hidden = $state(false),
    filter = $state(''),
    detailIndex = $state(-1),
    copied = $state(null);
  let dialog = $state(),
    help,
    search = $state(),
    details,
    heading = $state();
  let creating = $state(true),
    draftGroup = $state('Main'),
    draftWallet = $state('Watch Only');
  let newGroup = $state(''),
    renameDialog,
    renameInput = $state(),
    groupMenu = $state(),
    walletMenu = $state(),
    renameError = $state('');
  let target = $state('group'),
    action = $state('rename'),
    status = $state({}),
    progress = $state(''),
    namesDialog,
    found = $state.raw([]),
    incomplete = $state(false);
  const seed = $derived(menu?.seeds.find((s) => s.group === group && s.wallet === wallet));
  function startSeed(action) {
    if (!loadVault || busy || !ready) return;
    notice = '';
    if (!globalThis.Worker) {
      notice = 'This browser cannot run the vault worker. Use watch-only access.';
      return;
    }
    seedAction = action;
    navigate('seed');
  }
  function cancelSeed() {
    if (seedAction === 'create' || seedAction === 'import') navigate('welcome');
    else home();
  }
  function finishSeed(deleted = false) {
    home();
    if (deleted) refreshWallet();
  }
  function previewSeed(slug, candidate) {
    selected = chain(slug);
    draftGroup = group;
    draftWallet = wallet;
    creating = false;
    index = -1;
    address = candidate.address;
    reviewedAccount();
    path = candidate.path;
    navigate('review');
  }
  const groups = $derived(menu?.groups.map((g) => g.name) ?? []);
  const walletsFor = (name) => menu?.groups.find((g) => g.name === name)?.wallets ?? [];
  let portfolio = $derived(core('portfolio', { accounts, group, wallet }));
  let walletRows = $derived(portfolio.sections.flat().map((i) => ({ ...portfolio.rows[i], i })));
  let affected = $derived(
    index < 0 ? [] : walletRows.filter((r) => r.account === portfolio.rows[index]?.account),
  );
  let sections = $derived(
    portfolio.sections
      .map((ids, j) => {
        const visible = ids.filter((i) => {
          const n = chain(accounts[i].network);
          return [n.name, n.symbol].some((label) =>
            label.toLowerCase().includes(filter.trim().toLowerCase()),
          );
        });
        return {
          ids,
          visible,
          total: portfolio.subtotals[j],
          i: visible.find((i) => accounts[i].selected === true) ?? visible[0],
        };
      })
      .filter((s) => s.visible.length),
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
    copied = null;
    detailIndex = i;
    await tick();
    details.showModal();
  }
  async function copyAddress() {
    try {
      await navigator.clipboard.writeText(accounts[detailIndex].address);
      copied = true;
    } catch {
      copied = false;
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
    const connectivity = () => (online = navigator.onLine);
    connectivity();
    window.addEventListener('online', connectivity);
    window.addEventListener('offline', connectivity);
    const timer = setInterval(() => (clock = Date.now()), 30000);
    if (online) refreshWallet();
    return () => {
      clearInterval(timer);
      window.removeEventListener('online', connectivity);
      window.removeEventListener('offline', connectivity);
    };
  });
  let welcomeLogo = $state(), headerLogo = $state(), headerTools = $state();
  let navigationAnimations = [], pageTransition;
  let footer = $state();
  const navigationDuration = 460;
  function navigationMotion() {
    return !motionPaused && !matchMedia('(prefers-reduced-motion: reduce)').matches;
  }
  function visibleLogo() {
    return welcomeLogo?.offsetWidth ? welcomeLogo : headerLogo;
  }
  function navigationOffset(node, from, edge) {
    const to = node.getBoundingClientRect();
    if (edge === 'center') {
      return [
        from.left - to.left + (from.width - to.width) / 2,
        from.top - to.top + (from.height - to.height) / 2,
      ];
    }
    return [from[edge] - to[edge], from.top - to.top];
  }
  function moveNavigationPart(node, from, edge, part) {
    const [x, y] = navigationOffset(node, from, edge);
    if (part) {
      document.documentElement.style.setProperty(`--${part}-offset`, `${x}px ${y}px`);
      return;
    }
    if (!x && !y) return;
    navigationAnimations.push(
      node.animate(
        [{ transform: `translate(${x}px, ${y}px)` }, { transform: 'none' }],
        { duration: navigationDuration, easing: 'cubic-bezier(0.37, 0, 0.63, 1)' },
      ),
    );
  }
  function clearSlide() {
    pageTransition = undefined;
    document.documentElement.classList.remove('onboarding-slide');
    for (const part of ['logo', 'tools', 'footer']) {
      document.documentElement.style.removeProperty(`--${part}-offset`);
    }
  }
  function slideAnimations() {
    return document.getAnimations().filter((a) => a.effect?.pseudoElement?.startsWith('::view-transition-'));
  }
  function navigate(next) {
    let elapsed;
    if (pageTransition) {
      elapsed = slideAnimations().find((a) => a.animationName === 'setup-slide')?.currentTime;
      pageTransition.skipTransition();
      clearSlide();
    }
    const opening = stage === 'welcome' && (next === 'seed' || next === 'add');
    const returning = next === 'welcome' && (stage === 'seed' || stage === 'add');
    if (!(opening || returning) || !navigationMotion() || !document.startViewTransition) {
      return changeStage(next);
    }
    document.documentElement.classList.add('onboarding-slide');
    const transition = document.startViewTransition(() => {
      if (pageTransition === transition) return changeStage(next, transition);
    });
    pageTransition = transition;
    // Reverse from the current position if Close interrupts the slide.
    transition.ready.then(() => {
      if (pageTransition !== transition || elapsed == null) return;
      for (const animation of slideAnimations()) animation.currentTime = navigationDuration - elapsed;
    }, () => {});
    transition.finished.finally(() => {
      if (pageTransition === transition) clearSlide();
    });
  }
  async function changeStage(next, transition) {
    const animate = stage !== next && navigationMotion();
    // Measure before cancelling so a quick return starts at the current position.
    const logo = animate && visibleLogo().getBoundingClientRect();
    const tools = animate && headerTools.getBoundingClientRect();
    const bottom = animate && footer.getBoundingClientRect();
    for (const animation of navigationAnimations) animation.cancel();
    navigationAnimations = [];
    stage = next;
    notice = '';
    await tick();
    if (stage !== next) return;
    heading?.focus();
    if (animate && (!transition || transition === pageTransition)) {
      moveNavigationPart(visibleLogo(), logo, 'left', transition && 'logo');
      moveNavigationPart(headerTools, tools, 'right', transition && 'tools');
      moveNavigationPart(footer, bottom, 'center', transition && 'footer');
    }
  }
  async function save(next, changes = {}, vaultChange) {
    const profile = core('profile', { accounts: next, menu, ...changes });
    await store(profile.accounts, profile.menu, vaultChange);
    updated = profile;
  }
  async function manage(changes, dialog) {
    if (busy || !ready) return;
    busy = true;
    notice = renameError = '';
    try {
      await save(accounts, changes);
      dialog?.close();
      home();
      if (online && ['select', 'delete'].includes(changes.action))
        await updateRows(walletRows.map((r) => r.i));
    } catch (e) {
      if (changes.action === 'select') {
        groupMenu.value = group;
        walletMenu.value = wallet;
      }
      if (dialog?.open) renameError = e.message;
      else notice = e.message;
    } finally {
      busy = false;
    }
  }
  function selectWallet(group, wallet = '') {
    manage({ action: 'select', group, wallet });
  }
  async function selectMember(ids, i) {
    if (busy) return;
    busy = true;
    try {
      await save(accounts.map((a, j) => (ids.includes(j) ? { ...a, selected: j === i } : a)));
    } catch (e) {
      notice = e.message;
    } finally {
      busy = false;
    }
  }
  async function toggleThemePicker() {
    themeTransition?.skipTransition();
    themeOpen = !themeOpen;
    if (themeOpen) {
      await tick();
      themePicker?.querySelector('input:checked')?.focus();
    }
  }
  function closeThemePicker() {
    themeTransition?.skipTransition();
    themeOpen = false;
    themePicker?.querySelector('button')?.focus();
  }
  function dismissThemePicker(event) {
    if (!themePicker?.contains(event.target)) {
      themeTransition?.skipTransition();
      themeOpen = false;
    }
  }
  let pendingTheme, themeTransition;
  function toggleMode(event) {
    const mode = (pendingTheme ?? theme).mode === 'dark' ? 'light' : 'dark';
    applyTheme({ mode }, event.currentTarget);
  }
  function applyTheme(change, button = themePicker?.querySelector('.theme-button')) {
    const current = pendingTheme ?? theme;
    const next = { ...current, ...change };
    if (current.id === next.id && current.mode === next.mode) return;
    try {
      localStorage.setItem('mnyawa-theme', next.id + ':' + next.mode);
      themeWarning = '';
    } catch {
      themeWarning = 'Theme changed for this tab only. Could not save.';
    }

    // A skipped transition still runs its update callback. Only paint the latest choice.
    pendingTheme = next;
    const update = () => {
      if (pendingTheme !== next) return;
      pendingTheme = undefined;
      theme = next;
      return tick();
    };
    if (!button || !document.startViewTransition || matchMedia('(prefers-reduced-motion: reduce)').matches) {
      update();
      return;
    }
    const { left, top, width, height } = button.getBoundingClientRect();
    const x = left + width / 2;
    const y = top + height / 2;
    const radius = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y));
    const style = document.documentElement.style;
    style.setProperty('--theme-origin', `${x}px ${y}px`);
    style.setProperty('--theme-radius', `${Math.ceil(radius)}px`);
    const transition = document.startViewTransition(update);
    themeTransition = transition;
    transition.ready.catch(() => {}); // Rapid selections can interrupt the capture.
    transition.finished.then(() => {
      if (themeTransition !== transition) return;
      themeTransition = undefined;
      style.removeProperty('--theme-origin');
      style.removeProperty('--theme-radius');
    });
  }
  let shortcuts = $state(true);
  function handleThemeEscape(event) {
    if (themeOpen && event.key === 'Escape') {
      event.preventDefault();
      closeThemePicker();
    }
  }
  function shortcut(event) {
    if (
      themeOpen ||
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
    if (
      stage === 'list' &&
      event.target.closest('.members') &&
      ['ArrowLeft', 'ArrowRight'].includes(event.key)
    ) {
      event.preventDefault();
      const buttons = [...event.target.closest('.members').querySelectorAll('button')];
      const offset = event.key === 'ArrowRight' ? 1 : -1;
      const next =
        buttons[(buttons.indexOf(event.target) + offset + buttons.length) % buttons.length];
      next.focus();
      next.click();
      return;
    }
    if (!shortcuts || event.target.closest('select')) return;
    if (event.key === 't') {
      event.preventDefault();
      toggleThemePicker();
      return;
    }
    if (stage !== 'list') return;
    switch (event.key) {
      case 'g':
        groupMenu.focus();
        break;
      case 'w':
        walletMenu.focus();
        break;
      case 'e':
        editName('group');
        break;
      case 'r':
        refreshWallet();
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
  function startAdd(create, watch = false) {
    if ((create || !wallet) && loadVault && !watch) return navigate('welcome');
    if (!create && seed) {
      if (!loadVault) {
        notice = 'Seed access is unavailable in this watch-only build.';
        return;
      }
      return startSeed('derive');
    }
    path = '';
    creating = create || !wallet;
    draftGroup = group;
    draftWallet = creating
      ? walletsFor(group).includes('Watch Only')
        ? ''
        : 'Watch Only'
      : wallet;
    address = '';
    index = -1;
    selected = null;
    navigate('add');
  }
  function reviewedAccount() {
    if (creating && walletsFor(draftGroup.trim()).includes(draftWallet.trim()))
      throw new Error('Wallet already exists. Add an account from that wallet instead.');
    return core('review', {
      network: selected.slug,
      address,
      accounts,
      creating,
      group: draftGroup.trim(),
      wallet: draftWallet.trim(),
    });
  }
  async function editName(kind, mode = 'rename') {
    target = kind;
    action = mode;
    newGroup = mode === 'group' ? '' : kind === 'group' ? group : wallet;
    renameError = '';
    await tick();
    renameDialog.showModal();
    renameInput?.select();
  }
  function rename(event) {
    event.preventDefault();
    manage({ action, target, name: newGroup.trim(), group: newGroup.trim() }, renameDialog);
  }
  function home() {
    candidates = [];
    path = '';
    selected = null;
    index = -1;
    address = filter = '';
    if (!groups.length) {
      draftGroup = 'Main';
      draftWallet = 'Watch Only';
      creating = true;
    }
    navigate(groups.length ? 'list' : initial);
  }
  function choose(n) {
    selected = n;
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
    const field = addressField;
    try {
      const pasted = (await navigator.clipboard.readText()).trim();
      if (!field?.isConnected) return;
      address = pasted;
      field.focus();
      flare(field);
      notice = '';
    } catch {
      notice = 'Paste directly into the public address field.';
    }
  }
  function review(event) {
    event.preventDefault();
    if (!ready || busy) return;
    if (!selected?.watch) {
      notice = 'Choose a network first.';
      return;
    }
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
    path = '';
    selected = chain(accounts[i].network);
    address = accounts[i].address;
    if (action === 'refresh') refresh();
    else navigate(action);
  }
  async function updateRows(indices, pricesOnly = false) {
    if (!indices.length) return;
    let done = 0;
    progress = 'Updating 0 / ' + indices.length;
    const results = {};
    try {
      const next = await refreshRows(
        core,
        accounts,
        indices,
        (i, state) => {
          results[i] = state;
          progress = 'Updating ' + ++done + ' / ' + indices.length;
        },
        undefined,
        pricesOnly ? (n) => chain(n).market : undefined,
      );
      if (
        indices.some(
          (i) => next[i].balance !== accounts[i].balance || next[i].price !== accounts[i].price,
        )
      ) {
        await save(next);
      }
      status = { ...status, ...results };
      const failed = Object.values(results).filter((row) =>
        Object.values(row).some((s) => s.startsWith('Failed')),
      ).length;
      notice = failed
        ? `Could not fully update ${failed} ${failed === 1 ? 'holding' : 'holdings'}. Any saved readings were kept.`
        : '';
    } finally {
      progress = '';
    }
  }
  async function refreshWallet() {
    if (busy || !ready || !online || !walletRows.length) return;
    busy = true;
    notice = '';
    try {
      await updateRows(walletRows.map((r) => r.i));
    } catch (e) {
      notice = e.message;
    } finally {
      busy = false;
    }
  }
  async function refresh() {
    if (busy || !ready || !online) return;
    busy = true;
    notice = '';
    try {
      let i = index;
      if (i === -1) {
        const item = reviewedAccount();
        if (path) item.path = path;
        i = accounts.length;
        await save([...accounts, item], {
          action: 'select',
          group: item.group,
          wallet: item.wallet,
        });
        home();
      }
      await updateRows([i]);
    } catch (e) {
      notice = e.message;
    } finally {
      index = -1;
      busy = false;
    }
  }
  async function findNames() {
    if (busy || !online) return;
    busy = true;
    notice = '';
    const item = accounts[detailIndex];
    details.close();
    try {
      progress = 'Checking linked NEAR names…';
      const result = await lookup(core, 'names', item);
      incomplete = result.incomplete;
      found = result.matches.filter(
        (m) => !accounts.some((a) => a.network === 'near' && a.address === m.address),
      );
      await tick();
      namesDialog.showModal();
    } catch {
      notice = 'Could not verify linked names. Try again later.';
    } finally {
      progress = '';
      busy = false;
    }
  }
  async function saveNames() {
    if (busy) return;
    busy = true;
    namesDialog.close();
    try {
      const next = accounts.slice();
      for (const match of found) {
        const a = core('review', {
          accounts: next,
          group,
          wallet,
          network: 'near',
          address: match.address,
        });
        next.push({ ...a, balance: match.balance });
      }
      await save(next);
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
      status = {};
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

<svelte:window
  onkeydowncapture={handleThemeEscape}
  onkeydown={shortcut}
  onpointerdown={dismissThemePicker}
  onfocusin={dismissThemePicker}
/>

{#snippet coin(n)}
  <span class="coin" style:background={colors[n.slug] || '#363439'} aria-hidden="true">
    {#if n.slug === 'eth'}♦{:else if n.slug === 'btc'}₿{:else}{n.symbol.slice(0, 2)}{/if}
  </span>
{/snippet}
{#snippet readingStatus(value)}
  {#if value}
    {#each value.split(' · ') as part, i}
      {#if i} · {/if}<span class:failure={/failed/i.test(part)} class:success={part.endsWith(' OK')}>{part}</span>
    {/each}
  {/if}
{/snippet}
{#snippet sources(n)}
  <dl>
    {#if n.watch}<dt>Address shared for balance</dt>
      <dd>{n.balanceHosts}</dd>{/if}
    <dt>Price request · {n.symbol} only</dt>
    <dd>{n.priceHosts}</dd>
  </dl>
{/snippet}

{#snippet wordmark()}
  <svg width="100%" height="100%" aria-hidden="true">
    <use href="#mnyala-full-name" />
    <use href="#mnyala-signature" />
  </svg>
{/snippet}

<div
  class="shell"
  use:fieldFlames={!motionPaused}
  data-theme={theme.id}
  data-mode={theme.mode}
  class:overview={stage === 'list'}
  class:workspace={stage !== 'list' && stage !== 'welcome'}
>
  <div class="atmosphere" class:paused={motionPaused} aria-hidden="true">
    {#each Array(24) as _, i}
      <i
        class="ember"
        style:left={((i * 75.4878 + 5) % 100) + '%'}
        style:top={((i * 63.821 + 8) % 112) + '%'}
        style:--drift={((i * 31) % 79) - 39 + 'px'}
        style:animation-duration={6 + (i % 7) + 's'}
        style:animation-delay={-(i * 2.73) + 's'}
      ></i>
    {/each}
  </div>
  <WordmarkGradient />
  <a class="skip" href="#content">Skip to content</a>
  {#if !motionPaused && (stage !== 'seed' || seedAction === 'create' || seedAction === 'import')}
    <CursorTrail sparks={stage !== 'seed'} />
  {/if}
  {#if stage === 'welcome'}
    <aside>
      <div class="wordmark" bind:this={welcomeLogo} role="img" aria-label="Mnyala Wallet">{@render wordmark()}</div>
      <div class="art-panel">
        <Artwork bind:paused={motionPaused} />
        <div class="motto">Your keys.<br /><span>Your devices.</span></div>
      </div>
    </aside>
  {/if}
  <main aria-busy={busy}>
    <header>
      <div class="wordmark" bind:this={headerLogo} role="img" aria-label="Mnyala Wallet">{@render wordmark()}</div>
      <div class="tools" bind:this={headerTools}>
        <span class="mode">
          {#if stage === 'welcome'}
            <Icon name="wallet" size={16} /> Wallet Setup
          {:else if stage === 'seed' && seedAction === 'create'}
            <Icon name="plus" size={16} /> Create Seed Phrase Wallet
          {:else if stage === 'seed' && seedAction === 'import'}
            <Icon name="import" size={16} /> Import Seed Phrase Wallet
          {:else if creating && (stage === 'add' || stage === 'review')}
            <Icon name="eye-plus" size={16} /> Add Watch Only Wallet
          {:else if seed}
            {#if stage === 'list'}
              <span role="img" aria-label="Locked" title="Locked"><Icon name="lock" size={16} /></span>
            {:else}
              <Icon name="wallet" size={16} />
            {/if}
            Seed Phrase Wallet
          {:else if wallet}
            <Icon name="eye" size={16} /> Watch Only Wallet
          {:else}
            <Icon name="wallet" size={16} /> Wallet Setup
          {/if}
        </span>
        <div class="theme-picker" bind:this={themePicker}>
          <button
            class="theme-button"
            aria-label="Choose theme"
            aria-expanded={themeOpen}
            aria-controls="theme-options"
            aria-keyshortcuts={shortcuts ? 't' : undefined}
            title="Choose theme (T)"
            onclick={toggleThemePicker}
          >
            <Icon name="palette" /><span>{themes.find((t) => t.id === theme.id).name}</span><Icon
              name="down"
              size={15}
            />
          </button>
          <div id="theme-options" class="theme-options" hidden={!themeOpen}>
            <div class="themes" role="radiogroup" aria-label="Theme">
              {#each themes as option}
                <label data-theme={option.id} class:chosen={theme.id === option.id}>
                  <input
                    type="radio"
                    name="appearance"
                    value={option.id}
                    checked={theme.id === option.id}
                    onchange={() => applyTheme({ id: option.id })}
                    onclick={(event) => {
                      if (event.detail > 0) closeThemePicker();
                    }}
                    onkeydown={(event) => {
                      if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
                        event.preventDefault();
                        applyTheme({ mode: event.key === 'ArrowLeft' ? 'dark' : 'light' });
                      }
                      if (event.key === 'Enter') closeThemePicker();
                    }}
                    aria-label={option.name}
                  />
                  <span class="sample" aria-hidden="true">
                    <i></i><i></i><i></i>
                  </span>
                  <span>{option.name}<small>{option[theme.mode]}</small></span>
                  {#if theme.id === option.id}<Icon name="check" size={17} />{/if}
                </label>
              {/each}
            </div>
          </div>
        </div>
        <button
          class="icon"
          aria-label="Dark mode"
          aria-pressed={theme.mode === 'dark'}
          title={theme.mode === 'dark' ? 'Switch to light mode' : 'Switch to dark mode'}
          onclick={toggleMode}
        >
          <Icon name={theme.mode === 'dark' ? 'sun' : 'moon'} />
        </button>
      </div>
    </header>
    <section id="content" tabindex="-1">
      {#if themeWarning}<div class="notice" role="status">{themeWarning}</div>{/if}
      {#if stage === 'welcome'}
        <div class="row heading">
          <h1 tabindex="-1" bind:this={heading}>
            {groups.length ? 'New wallet' : 'Welcome to Mnyala'}
          </h1>
          {#if groups.length}<CloseButton disabled={busy} onclick={home} />{/if}
        </div>
        <div class="start-choices">
          <button
            aria-label="Create a new wallet"
            class="primary"
            disabled={!ready || busy}
            onclick={() => startSeed('create')}
            ><Icon name="plus" /><span>Create a new wallet</span><Icon name="arrow" /></button
          >
          <button
            aria-label="Import recovery phrase"
            class="secondary"
            disabled={!ready || busy}
            onclick={() => startSeed('import')}
            ><Icon name="wallet" /><span>Import recovery phrase</span><Icon name="arrow" /></button
          >
          <button
            aria-label="Watch a public address"
            class="secondary"
            disabled={!ready || busy}
            onclick={() => startAdd(true, true)}
            ><Icon name="eye" /><span>Watch a public address</span><Icon name="arrow" /></button
          >
        </div>
        <p class="notice">
          Test wallets only. Never use real recovery words or funds.
        </p>
      {:else if stage === 'seed'}
        {#await loadVault()}
          <div class="row heading">
            <p role="status">Loading local vault…</p>
            <CloseButton onclick={cancelSeed} />
          </div>
        {:then source}
          <Seed
            {source}
            action={seedAction}
            {menu}
            {group}
            {wallet}
            {seed}
            networks={watchNetworks}
            {accounts}
            {store}
            {save}
            {imported}
            close={finishSeed}
            {cancelSeed}
            preview={previewSeed}
            validate={(name) =>
              core('profile', { accounts, menu, action: 'create', group, wallet: name })}
          />
        {:catch}
          <div class="row heading">
            <p role="alert">Could not load the vault. Check your connection and try again.</p>
            <CloseButton onclick={cancelSeed} />
          </div>
        {/await}
      {:else if stage === 'scan'}
        <Scan
          {core}
          {candidates}
          {chain}
          {accounts}
          {group}
          {wallet}
          {online}
          accept={saveScanned}
          close={home}
        />
      {:else if stage === 'list'}
        <div class="row heading portfolio-title">
          <h1 tabindex="-1" bind:this={heading}>Portfolio</h1>
          <div class="row actions">
            <button
              class="small outline"
              aria-keyshortcuts={shortcuts ? 'n' : undefined}
              title="New wallet (n)"
              disabled={busy}
              onclick={() => startAdd(true)}><Icon name="wallet" size={18} />New wallet</button
            >
            <button
              class="primary small"
              aria-keyshortcuts={shortcuts ? 'i' : undefined}
              title="Add account (i)"
              disabled={busy || !wallet || (seed && !loadVault)}
              onclick={() => startAdd(false)}
            >
              <Icon name="plus" /> Add account
            </button>
          </div>
        </div>
        <div class="summary">
          <div class="row">
            <span class="caption"
              ><Icon name="chart" size={17} />Total Portfolio · USD · {wallet || group}</span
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
            >{portfolio.priced && portfolio.priced === walletRows.length
              ? 'Saved readings'
              : portfolio.priced
                ? 'Partial total'
                : 'No readings yet'} · {portfolio.priced}
            of {walletRows.length} holdings priced</span
          >
          <div class="change">
            24h change · {hidden
              ? '••••••'
              : portfolio.change
                ? portfolio.change.usd + ' (' + portfolio.change.percent + ')'
                : 'Unavailable'}
          </div>
          {#if walletRows.some((r) => status[r.i]?.price.startsWith('Failed') || status[r.i]?.balance.startsWith('Failed'))}
            <small class="failure">Some updates failed. Check reading times.</small>
          {/if}
          <div class="selectors">
            <label
              ><span class="caption"><Icon name="group" size={16} />Group</span>
              <select
                disabled={busy}
                bind:this={groupMenu}
                aria-keyshortcuts={shortcuts ? 'g' : undefined}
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
              aria-keyshortcuts={shortcuts ? 'e' : undefined}
              title="Edit group (e)"
              disabled={busy}
              onclick={() => editName('group')}><Icon name="edit" size={15} />Edit group</button
            >
            <label
              ><span class="caption"><Icon name="wallet" size={16} />Wallet</span>
              <select
                disabled={busy || !wallet}
                bind:this={walletMenu}
                aria-keyshortcuts={shortcuts ? 'w' : undefined}
                title="Switch wallet (w)"
                value={wallet}
                onchange={(e) => selectWallet(group, e.currentTarget.value)}
              >
                {#if !wallet}<option value="">No wallets</option>{/if}
                {#each walletsFor(group) as w}<option value={w}>{w}</option>{/each}
              </select>
            </label>
          </div>
        </div>
        {#if seed}
          {#if loadVault}
            <div class="controls locked-wallet">
              <b>Seed wallet · Password required</b>
              <button disabled={busy} onclick={() => startSeed('reveal')}
                >Reveal recovery phrase</button
              >
            </div>
          {:else}<p>Seed access is unavailable in this watch-only build.</p>{/if}
        {/if}
        <details class="providers manage">
          <summary>Manage groups and wallets</summary>
          <button class="link" disabled={busy} onclick={() => editName('group', 'group')}
            >New group</button
          >
          {#each ['group', 'wallet'] as kind}
            {@const list = kind === 'group' ? groups : walletsFor(group)}
            {@const current = kind === 'group' ? group : wallet}
            {#if current}
              <div class="controls">
                <b>{kind === 'group' ? 'Group' : 'Wallet'} · {current}</b>
                <button disabled={busy} onclick={() => editName(kind)}>Rename {kind}</button>
                {#each ['up', 'down'] as move}
                  <button
                    disabled={busy ||
                      list.indexOf(current) === (move === 'up' ? 0 : list.length - 1)}
                    onclick={() => manage({ action: move, target: kind })}
                    >Move {kind} {move}</button
                  >
                {/each}
                <button
                  disabled={busy ||
                    (kind === 'group'
                      ? walletsFor(group).length > 0
                      : walletRows.length > 0 || (seed && !loadVault))}
                  onclick={() =>
                    kind === 'wallet' && seed ? startSeed('delete') : editName(kind, 'delete')}
                  >Delete {kind}</button
                >
              </div>
            {/if}
          {/each}
          <small>Delete empty wallets or groups only.</small>
        </details>
        <div class="row heading holdings">
          <h2>Holdings</h2>
          <button
            class="small outline"
            disabled={busy || !online || !walletRows.length}
            onclick={refreshWallet}
            aria-keyshortcuts={shortcuts ? 'r' : undefined}
            ><Icon name="refresh" size={16} />Refresh wallet</button
          >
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
            Opening or switching wallets refreshes all holdings. Balance providers receive addresses.
            Price providers receive asset IDs. Backups may handle failed requests.
          </p>
          {#each [...new Set(walletRows.map((r) => r.network))] as slug}
            <b>{chain(slug).name}</b>{@render sources(chain(slug))}
          {/each}
        </details>
        {#if progress}<p role="status">{progress}</p>{/if}
        {#each sections as section, position}
          {@const i = section.i}
          {@const row = portfolio.rows[i]}
          {@const n = chain(row.network)}
          {#if section.ids.length > 1}
            <div class="controls members">
              <b
                >{row.network === 'near' ? 'NEAR accounts' : 'EVM accounts'}{hidden
                  ? ''
                  : ' · ' + money(section.total)}</b
              >
              {#each section.visible as id}
                {@const a = accounts[id]}
                <button
                  aria-pressed={id === i}
                  disabled={busy}
                  onclick={() => selectMember(section.ids, id)}
                >
                  {a.network !== 'near'
                    ? chain(a.network).name
                    : hidden
                      ? 'Account ' + (id + 1)
                      : a.address.length > 20
                        ? a.address.slice(0, 8) + '…' + a.address.slice(-6)
                        : a.address}
                  {#if !hidden}
                    · {money(portfolio.rows[id].value)}{/if}
                </button>
              {/each}
            </div>
          {/if}
          <article aria-label={n.name + ' account ' + (position + 1)}>
            <button
              class="identity"
              disabled={busy}
              title="View details"
              onclick={() => showDetails(i)}
            >
              {@render coin(n)}<span>
                <b>{n.name}</b><small>
                  Account {position + 1} · {n.kind}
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
              </b><small
                >Balance · {stamp(accounts[i].balance?.time)} {@render readingStatus(status[i]?.balance)}</small
              >
            </div>
            <div>
              <b>{row.price ?? 'Unavailable'}</b><small
                >Unit price · {stamp(accounts[i].price?.time)} {@render readingStatus(status[i]?.price)}</small
              >
            </div>
            <div class="usd">
              <b>{hidden ? '••••••' : money(row.value)}</b><small
                >24h · {row.change ?? 'Unavailable'}</small
              >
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
          {#if !wallet}<p>Create a wallet in this group.</p>
          {:else if !walletRows.length}<p>
              {seed
                ? 'Add an account for a receiving address.'
                : 'Add a public address to this wallet.'}
            </p>
          {:else}<p>
              No matching assets. <button class="link" onclick={() => (filter = '')}>
                Clear search
              </button>
            </p>{/if}
        {/each}
      {:else if stage === 'add'}
        <div class="row heading">
          <h1 tabindex="-1" bind:this={heading}>
            {creating ? 'Watch a public address' : 'Add account'}
          </h1>
          {#if groups.length || loadVault}
            <CloseButton
              disabled={busy}
              onclick={() => (creating && loadVault ? navigate('welcome') : home())}
            />
          {/if}
        </div>
        {#if !creating}<p>{group} / {wallet}</p>{/if}
        <form
          onsubmit={review}
          oninvalidcapture={(e) => {
            const parent = e.target.closest('details');
            if (parent) parent.open = true;
          }}
        >
          {#if creating}
            <details class="providers" open={groups.length > 0}>
              <summary>Wallet settings · {draftGroup} / {draftWallet}</summary>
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
              <small>Choose or name a group.</small>
              <button
                type="button"
                class="link"
                disabled={!ready || busy || !!address.trim()}
                onclick={() =>
                  manage({
                    action: 'create',
                    group: draftGroup.trim(),
                    wallet: draftWallet.trim(),
                  })}>Create empty wallet</button
              >
              {#if !groups.length}<button
                  type="button"
                  class="link"
                  disabled={!ready || busy || !!address.trim()}
                  onclick={() => manage({ action: 'group', group: draftGroup.trim() })}
                  >Create empty group</button
                >{/if}
            </details>{/if}
          <span class="label" id="net-label">Network</span>
          <button
            type="button"
            class="select"
            disabled={busy}
            aria-haspopup="dialog"
            aria-labelledby="net-label choice"
            onclick={picker}
          >
            {#if selected}{@render coin(selected)}<b id="choice">{selected.name}</b><span
                >{selected.symbol}</span
              >
            {:else}<b id="choice">Choose network</b>{/if}<Icon name="down" />
          </button>
          <label for="address">Public address</label>
          <div class="entry">
            <textarea
              id="address"
              bind:this={addressField}
              bind:value={address}
              oninput={() => (notice = '')}
              onkeydown={(event) => {
                if (event.key === 'Enter' && !event.isComposing) review(event);
              }}
              rows="3"
              placeholder={selected
                ? 'Enter your ' + selected.name + ' address'
                : 'Paste your public address'}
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
        <div class="row heading">
          <h1 tabindex="-1" bind:this={heading}>
            {stage === 'remove' ? 'Delete account?' : 'Review address'}
          </h1>
          <CloseButton
            disabled={busy}
            onclick={() => (stage === 'review' && !path ? navigate('add') : home())}
          />
        </div>
        <p>
          {stage === 'remove' ? group : draftGroup} / {stage === 'remove' ? wallet : draftWallet}
        </p>
        <div class="identity review">
          {@render coin(selected)}
          <div><b>{selected.name} · {selected.symbol}</b><small>{selected.scope}</small></div>
        </div>
        <code>{address}</code>
        {#if path}<p>Receiving path · {path}</p>{/if}
        {#if stage === 'remove'}
          <p>
            Remove this account and local readings for {affected
              .map((r) => chain(r.network).name)
              .join(', ')}. The wallet stays. Funds and other devices are unaffected.
          </p>
          <button class="primary" disabled={busy} onclick={remove}>Remove from browser</button>
        {:else}
          {@render sources(selected)}
          <p class="minor">
            Opening or switching wallets refreshes balances and prices, never history.
            Failed requests may use backup providers.
          </p>
          <button class="primary" disabled={busy || !online} onclick={refresh}>
            {busy ? 'Updating…' : 'Save and fetch'}
            <Icon name="arrow" />
          </button>
        {/if}
      {/if}
      {#if core && !ready}
        <div class="notice failure" role="alert">
          Browser storage is unavailable or unreadable. Allow site data and reload. No saved data was replaced.
        </div>
      {/if}

      {#if notice}<div class="notice failure" role="alert">{notice}</div>{/if}
      {#if !online && stage !== 'seed' && stage !== 'welcome'}<div class="notice">
          Offline · Connect to add or refresh.
        </div>{/if}
    </section>
    <footer bind:this={footer}>
      <Icon name="shield" size={16} /> Clearing site data erases local wallets.
      <button disabled={busy} onclick={() => help.showModal()}>Help</button>
      <button
        class="art-motion"
        aria-label={motionPaused ? 'Resume animations' : 'Pause animations'}
        onclick={() => (motionPaused = !motionPaused)}
      >
        <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
          <path d={motionPaused ? 'M6 4L20 12 6 20Z' : 'M6 5h4v14H6zM14 5h4v14h-4z'} />
        </svg>
      </button>
    </footer>
  </main>
  <dialog
    bind:this={renameDialog}
    aria-labelledby="manage-heading"
    oncancel={(e) => {
      if (busy) e.preventDefault();
    }}
  >
    <div class="row heading">
      <h2 id="manage-heading">
        {action === 'delete'
          ? 'Delete empty ' + target + '?'
          : action === 'group'
            ? 'New group'
            : 'Rename ' + target}
      </h2>
      <CloseButton disabled={busy} onclick={() => renameDialog.close()} />
    </div>
    <form onsubmit={rename}>
      {#if action === 'delete'}
        <p>Remove {target === 'group' ? group : wallet} from this browser?</p>
      {:else}
        <label
          >New {target} name<input
            required
            maxlength="18"
            bind:this={renameInput}
            bind:value={newGroup}
            autocomplete="off"
          /></label
        >
      {/if}
      {#if renameError}<p class="failure" role="alert">{renameError}</p>{/if}
      <button class="primary" disabled={busy}
        >{action === 'delete' ? 'Confirm deletion' : 'Save name'}</button
      >
    </form>
  </dialog>
  {#if stage === 'add'}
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
          <button class="option" class:active={n.slug === selected?.slug} onclick={() => choose(n)}>
            {@render coin(n)}<span>{n.name}</span><small>
              {n.symbol}
            </small>
          </button>
        {:else}<p>No matching network</p>{/each}
      </div>
    </dialog>
  {/if}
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
      {@render sources(n)}
      {#if row.implicit && !hidden}
        <p>
          FastNEAR receives the public key and up to eight candidate names to verify access and
          balances.
        </p>
        <button class="secondary" disabled={!online || busy} onclick={findNames}
          >Check linked names</button
        >
      {/if}
      <dl>
        <dt>Balance</dt>
        <dd>{hidden ? '••••••' : quantity(row.balance)} {n.symbol} · {stamp(a.balance?.time)}</dd>
        <dt>USD price</dt>
        <dd>{row.price ?? 'Unavailable'} · {stamp(a.price?.time)}</dd>
        <dt>Estimated value</dt>
        <dd>{hidden ? '••••••' : money(row.value)}</dd>
        {#if a.path}<dt>Receiving path</dt>
          <dd>{a.path}</dd>{/if}
        <dt>Public address</dt>
        <dd><code>{hidden ? '••••••' : a.address}</code></dd>
      </dl>
      {#if hidden}<button class="secondary" onclick={() => (hidden = false)}>
          Show balances and address
        </button>
      {:else}<button class="secondary" onclick={copyAddress}>
          <Icon name="copy" /> Copy address
        </button>
        <div aria-live="polite" class:success={copied === true} class:failure={copied === false}>
          {#if copied}Address copied{:else if copied === false}Select and copy the address above.{/if}
        </div>{/if}
    {/if}
  </dialog>
  <dialog bind:this={namesDialog} aria-label="Linked NEAR names">
    <h2>Linked NEAR names</h2>
    {#each found as match}<p><code>{match.address}</code></p>
    {:else}<p>No new funded names verified.</p>{/each}
    {#if incomplete}<p>Some names could not be checked.</p>{/if}
    {#if found.length}<button class="primary" disabled={busy} onclick={saveNames}
        >Save all to {wallet}</button
      >{/if}
    <button class="secondary" onclick={() => namesDialog.close()}>Close</button>
  </dialog>
  <dialog bind:this={help} aria-label="Wallet help">
    <div class="row heading">
      <h2>{loadVault ? 'Experimental access' : 'Watch-only access'}</h2>
      <CloseButton label="Close help" onclick={() => help.close()} />
    </div>
    <p>
      30 networks · Native balances only. No signing or sending.
    </p>
    <p>
      Addresses and balances stay unencrypted in this browser, separate from the terminal.
      Private browsing or clearing site data can erase them.
    </p>
    <p>
      Opening or switching wallets shares addresses with balance providers and asset IDs with
      price providers. See Refresh providers. Some providers block browser requests.
    </p>
    <label class="shortcut-switch"
      ><input type="checkbox" bind:checked={shortcuts} />Single-key shortcuts</label
    >
    <p>
      T theme · G group · W wallet · E rename group · N new wallet · I add account · R refresh
    </p>
    {#if loadVault}<p>
        Seeds are encrypted locally. Losing both backup and site data means losing access.
      </p>{/if}
    <h2 class="quote-title">Monero price</h2>
    <p>USD price only. Public addresses hide Monero balances.</p>
    {#if monero}{@render sources(monero)}{/if}
    <button class="secondary" disabled={!monero || busy || !online} onclick={priceOnly}>Fetch XMR price</button
    >
    <p aria-live="polite">{quote}</p>
  </dialog>
</div>
