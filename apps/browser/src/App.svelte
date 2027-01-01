<script>
  import { onMount, tick, untrack } from 'svelte';
  import { lookup, mergeReadings, refreshRows } from './bridge.js';
  import { themes, savedTheme } from './themes.js';
  import CloseButton from './CloseButton.svelte';
  import Icon from './Icon.svelte';
  import Avatar from './Avatar.svelte';
  import AvatarEditor from './AvatarEditor.svelte';
  import WalletHelp from './WalletHelp.svelte';
  import RefreshProviders from './RefreshProviders.svelte';
  import Switcher from './Switcher.svelte';
  import WalletManagement from './WalletManagement.svelte';
  import TokenDialog from './TokenDialog.svelte';
  import Coin from './Coin.svelte';
  import NetworkPicker from './NetworkPicker.svelte';
  import WordmarkGradient from './WordmarkGradient.svelte';
  import Artwork from './Artwork.svelte';
  import { fieldFlames, flare } from './flames.js';
  import CursorTrail from './CursorTrail.svelte';

  import Scan from './Scan.svelte';
  import MoneroScan from './MoneroScan.svelte';
  import Seed from './Seed.svelte';

  let { core, store, profile, loadVault, initialTheme = savedTheme(null) } = $props();
  let candidates = $state.raw([]);
  function imported(targets) {
    managementTarget = null;
    candidates = targets;
    navigate('scan');
  }
  async function saveScanned(additions) {
    await save({}, { editRows: (rows) => [...rows, ...additions] });
    home();
    if (online) updateRows(walletRows.map((r) => r.i), true);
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
  // Setup and vault screens can target another row without switching the portfolio.
  let managementTarget = $state(null);
  const group = $derived(managementTarget?.group ?? (menu?.group || 'Main'));
  const wallet = $derived(managementTarget?.wallet ?? menu?.wallet ?? 'Watch Only');
  const ready = $derived(Boolean(core && store && profile));
  let stage = $state(untrack(() => profile?.menu.groups.length ? 'list' : initial)),
    selected = $state.raw(null);
  let addressField = $state();
  let address = $state(''),
    index = $state(-1);
  let busy = $state(false),
    notice = $state(''),
    fetchingQuote = $state(false),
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
  let subject = $state(null),
    searching = $state(false),
    searchInput = $state(),
    searchButton = $state(),
    providers = $state();
  async function toggleSearch() {
    searching = !searching;
    filter = '';
    await tick();
    (searching ? searchInput : searchButton)?.focus();
  }
  function failedReading(i) {
    return Object.values(status[i] ?? {}).some((value) => value.startsWith('Failed'));
  }
  let help,
    details,
    heading = $state();
  let creating = $state(true),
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
    refreshNotice = $state(''),
    checkingNames = $state(false),
    namesDialog,
    found = $state.raw([]),
    incomplete = $state(false);
  const seed = $derived(menu?.seeds.find((s) => s.group === group && s.wallet === wallet));
  let xmrDialog = $state(), activeScan = $state(''), scanState = $state('');
  const xmrAccount = $derived(accounts.find((a) => a.network === 'xmr' && a.scanId === seed?.id));
  async function openMonero() {
    if (details?.open) details.close();
    if (stage === 'seed') home();
    await tick();
    xmrDialog.open();
  }
  async function saveScan(id, data, initial) {
    await save({}, {
      scan: { id, bytes: data.bytes },
      editRows: (rows) => {
        const link = menu.seeds.find((s) => s.id === id);
        const old = rows.find((a) => a.network === 'xmr' && a.scanId === id);
        if (!link || (initial ? old : !old || old.address !== data.address))
          throw new Error('Monero wallet changed. Reopen the account.');
        const item = old ? { ...old } : { network: 'xmr', address: data.address,
          path: data.path, scanId: id, group: link.group, wallet: link.wallet };
        if (data.balance !== null) item.balance = { units: data.balance, time: Math.floor(Date.now() / 1000) };
        return old ? rows.map((a) => a === old ? item : a) : [...rows, item];
      },
    });
    if (initial && id === seed?.id) updateRows([accounts.findIndex((a) => a.network === 'xmr' && a.scanId === id)]);
  }
  function startSeed(action, row = null) {
    if (!loadVault || busy || !ready) return;
    notice = '';
    if (!globalThis.Worker) {
      notice = 'This browser cannot run the vault worker. Use watch-only access.';
      return;
    }
    if (row) {
      managementTarget = { ...row, active: row.group === menu.group && row.wallet === menu.wallet };
    }
    seedAction = action;
    navigate('seed');
  }
  function cancelSeed() {
    if (seedAction === 'create' || seedAction === 'import') navigate('welcome');
    else cancelSetup();
  }
  function cancelSetup() {
    if (!managementTarget) return home();
    managementTarget = null;
    navigate('management');
  }
  function finishSeed(deleted = false) {
    if (managementTarget && (deleted || seedAction === 'reveal')) {
      const wasActive = managementTarget.active;
      cancelSetup();
      if (deleted && wasActive) refreshWallet();
      return;
    }
    home();
  }
  function previewSeed(slug, candidate) {
    selected = chain(slug);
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
  const partialPositions = $derived(walletRows.some(({ i, network }) =>
    status[i]?.stake?.startsWith('Failed') || (accounts[i].stake?.id && !accounts[i].stake.balance) ||
    (network === 'hypercore' && (status[i]?.spot || status[i]?.earn))));
  const accountLabels = $derived.by(() => {
    const byNetwork = new Map();
    for (const { network, i } of walletRows) {
      if (!byNetwork.has(network)) byNetwork.set(network, []);
      byNetwork.get(network).push(i);
    }
    const labels = new Map();
    for (const ids of byNetwork.values()) {
      if (ids.length > 1) ids.sort((a, b) => a - b).forEach((id, j) => labels.set(id, j + 1));
    }
    return labels;
  });
  let affected = $derived(
    index < 0 ? [] : walletRows.filter((r) => r.account === portfolio.rows[index]?.account),
  );
  let tokenDialog = $state();
  const query = $derived(filter.trim().toLowerCase());
  const shortAddress = (value) =>
    value.length > 20 ? value.slice(0, 8) + '…' + value.slice(-6) : value;
  const matchesNetwork = (n) => [n.name, n.symbol].some((label) => label.toLowerCase().includes(query));
  const matchesToken = (t) => [t.symbol, t.id, t.kind ?? ''].some((label) => label.toLowerCase().includes(query));
  let sections = $derived(
    portfolio.sections
      .map((ids, j) => {
        const nearGroup = ids.length > 1 && accounts[ids[0]].network === 'near';
        const visible = ids.filter((i) =>
          matchesNetwork(chain(accounts[i].network)) ||
          (nearGroup && !hidden && accounts[i].address.includes(query)) ||
          portfolio.rows[i].tokens.some(matchesToken),
        );
        return { nearGroup, ids, visible, total: portfolio.subtotals[j] };
      })
      .filter((s) => s.visible.length),
  );
  const money = (s) => {
    if (s == null) return 'Unavailable';
    if (s.startsWith('+') || s.startsWith('-')) return s[0] + money(s.slice(1));
    if (s.startsWith('<')) return s;
    const [whole, fraction] = s.replace(/^\$/, '').split('.');
    return '$' + whole.replace(/\B(?=(\d{3})+(?!\d))/g, ',') + '.' + fraction;
  };
  function changeColor(value) {
    return value.startsWith('+') ? 'gain' : value.startsWith('-') ? 'loss' : '';
  }
  function quantity(balance) {
    if (balance === null) return 'Unavailable';
    return balance.includes('.') ? balance.replace(/0+$/, '').replace(/\.$/, '') : balance;
  }
  async function toggleTokens(i) {
    if (busy) return;
    busy = true;
    try {
      await save({}, { editRows: (rows) => rows.map((a, j) =>
        j === i ? { ...a, tokensCollapsed: !a.tokensCollapsed } : a) });
    } catch (e) {
      notice = e.message;
    } finally {
      busy = false;
    }
  }

  async function commitToken(i, action, token, failure) {
    await save({}, {
      editRows: (rows) => rows.map((account, j) =>
        j === i ? core('editToken', { account, action, token, id: token.id }) : account),
    });
    status[i] ??= {};
    if (failure) status[i][token.id] = failure;
    else delete status[i][token.id];
  }

  let stakeId = $state(''), stakeError = $state('');
  async function setStakeLink(i, id) {
    if (busy || progress) return;
    busy = true;
    stakeError = '';
    try {
      await save({}, { editRows: (rows) => rows.map((account, j) =>
        j === i ? core('stakeLink', { account, id }) : account) });
      if (status[i]) delete status[i].stake;
      stakeId = id;
      if (id) updateRows([i]);
    } catch (e) {
      stakeError = e.message;
    } finally {
      busy = false;
    }
  }
  async function showDetails(i) {
    stakeId = accounts[i].stake?.id ?? '';
    stakeError = '';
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
      cancelRefresh();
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
    const moveFooter = animate && stage !== 'management' && next !== 'management';
    // Measure before cancelling so a quick return starts at the current position.
    const logo = animate && visibleLogo().getBoundingClientRect();
    const tools = animate && headerTools.getBoundingClientRect();
    const bottom = moveFooter && footer.getBoundingClientRect();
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
      if (moveFooter) moveNavigationPart(footer, bottom, 'center', transition && 'footer');
    }
  }
  let avatarTarget = $state(null);
  const avatarId = (g, w) => menu?.avatars?.find((a) => a.group === g && a.wallet === w)?.id;
  function editAvatar({ group, wallet }) {
    avatarTarget = { group, wallet, id: avatarId(group, wallet) };
  }
  async function saveAvatar({ group, wallet }, blob) {
    if (busy || !ready) throw new Error('Please try again when the wallet is ready.');
    busy = true;
    try {
      const id = blob
        ? Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) => b.toString(16).padStart(2, '0')).join('')
        : null;
      await save({ action: 'avatar', group, wallet, avatarId: id },
        blob ? { avatar: { id, blob } } : undefined);
    } finally {
      busy = false;
    }
  }
  // Only serialize local commits. Each edit sees the latest profile, even if a
  // refresh finished while the previous IndexedDB transaction was in flight.
  let writes = Promise.resolve();
  function save(changes = {}, { editRows = (rows) => rows, ...storageChange } = {}) {
    if (['select', 'create', 'group'].includes(changes.action) ||
        (changes.action === 'delete' && changes.subject?.group === menu.group &&
          (changes.target === 'group' || changes.subject.wallet === menu.wallet))) {
      cancelRefresh();
    }
    const write = writes.then(async () => {
      const profile = core('profile', { accounts: editRows(accounts), menu, ...changes });
      await store(profile.accounts, profile.menu, storageChange);
      updated = profile;
    });
    writes = write.catch(() => {});
    return write;
  }
  async function manage(changes, dialog) {
    if (busy || !ready) return;
    busy = true;
    notice = renameError = '';
    try {
      const active = changes.subject?.group === group &&
        (changes.target === 'group' || changes.subject.wallet === wallet);
      await save(changes);
      dialog?.close();
      if (stage !== 'management' || !groups.length) home();
      if (online && (changes.action === 'select' || (changes.action === 'delete' && active)))
        updateRows(walletRows.map((r) => r.i));
    } catch (e) {
      if (dialog?.open) renameError = e.message;
      else notice = e.message;
    } finally {
      busy = false;
    }
  }
  async function reorder(target, subject, to, destination) {
    if (busy || !ready) return;
    busy = true;
    try {
      await save({ target, subject, action: 'move', to, destination });
    } finally {
      busy = false;
    }
  }
  function selectWallet(group, wallet = '') {
    manage({ action: 'select', group, wallet });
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
    if (stage === 'management' && event.key === 'Escape') {
      event.preventDefault();
      navigate('list');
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
        groupMenu.open();
        break;
      case 'w':
        walletMenu.open();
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
  function newWalletIn(group) {
    managementTarget = { group, wallet: '' };
    startAdd(true);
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
    if (creating && walletsFor(group).includes(draftWallet.trim()))
      throw new Error('Wallet already exists. Add an account from that wallet instead.');
    return core('review', {
      network: selected.slug,
      address,
      accounts,
      creating,
      group,
      wallet: draftWallet.trim(),
    });
  }
  async function editName(kind, mode = 'rename', row = { group, wallet }) {
    subject = row;
    target = kind;
    action = mode;
    newGroup = mode === 'group' ? '' : row[kind];
    renameError = '';
    await tick();
    renameDialog.showModal();
    renameInput?.select();
  }
  function rename(event) {
    event.preventDefault();
    const name = newGroup.trim();
    manage(action === 'group' ? { action, group: name } : { action, target, name, subject }, renameDialog);
  }
  function home() {
    managementTarget = null;
    candidates = [];
    path = '';
    selected = null;
    index = -1;
    searching = false;
    address = filter = '';
    if (!groups.length) {
      draftWallet = 'Watch Only';
      creating = true;
    }
    navigate(groups.length ? 'list' : initial);
  }
  function choose(n) {
    selected = n;
    notice = '';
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
  function reviewRemoval(i) {
    if (busy) return;
    index = i;
    path = '';
    selected = chain(accounts[i].network);
    address = accounts[i].address;
    navigate('remove');
  }

  let refreshController;
  function cancelRefresh() {
    refreshController?.abort();
    refreshController = undefined;
    progress = refreshNotice = '';
  }
  async function updateRows(indices, pricesOnly = false) {
    if (refreshController || !indices.length || !online) return;
    const controller = new AbortController();
    refreshController = controller;
    const { signal } = controller;
    const snapshot = accounts;
    let done = 0;
    refreshNotice = '';
    progress = 'Updating 0 / ' + indices.length;
    const results = {};
    try {
      const next = await refreshRows(
        core,
        snapshot,
        indices,
        (i, state) => {
          results[i] = state;
          progress = 'Updating ' + ++done + ' / ' + indices.length;
        },
        undefined,
        pricesOnly ? (n) => chain(n).market : undefined,
        signal,
      );
      signal.throwIfAborted();
      if (indices.some((i) => next[i].balance !== snapshot[i].balance || next[i].price !== snapshot[i].price || next[i].tokens !== snapshot[i].tokens || next[i].stake !== snapshot[i].stake)) {
        await save({}, { editRows: (rows) => mergeReadings(rows, next, indices, signal) });
      }
      signal.throwIfAborted();
      status = { ...status, ...results };
      const failed = Object.values(results).filter((row) =>
        Object.values(row).some((s) => s.startsWith('Failed')),
      ).length;
      if (failed) refreshNotice =
        `Could not fully update ${failed} ${failed === 1 ? 'holding' : 'holdings'}. Any saved readings were kept.`;
    } catch (e) {
      if (!signal.aborted) refreshNotice = e.message;
    } finally {
      if (refreshController === controller) {
        refreshController = undefined;
        progress = '';
      }
    }
  }
  function refreshWallet() {
    if (busy || !ready) return;
    updateRows(walletRows.map((r) => r.i));
  }
  async function saveAndFetch() {
    if (busy || !ready || !online) return;
    busy = true;
    notice = '';
    try {
      const item = reviewedAccount();
      if (path) item.path = path;
      await save(
        { action: 'select', group: item.group, wallet: item.wallet },
        { editRows: (rows) => [...rows, item] },
      );
      home();
      updateRows([accounts.length - 1]);
    } catch (e) {
      notice = e.message;
    } finally {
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
      checkingNames = true;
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
      checkingNames = false;
      busy = false;
    }
  }
  async function saveNames() {
    if (busy) return;
    busy = true;
    namesDialog.close();
    try {
      const additions = [];
      for (const match of found) {
        const a = core('review', {
          accounts: [...accounts, ...additions],
          group,
          wallet,
          network: 'near',
          address: match.address,
        });
        additions.push({ ...a, balance: match.balance });
      }
      await save({}, { editRows: (rows) => [...rows, ...additions] });
    } catch (e) {
      notice = e.message;
    } finally {
      busy = false;
    }
  }
  async function remove() {
    busy = true;
    try {
      cancelRefresh();
      await save({}, { editRows: (rows) => core('remove', { accounts: rows, index }) });
      status = {};
      home();
    } catch (e) {
      notice = e.message;
    } finally {
      busy = false;
    }
  }
  async function priceOnly() {
    if (fetchingQuote || !online || !monero) return;
    fetchingQuote = true;
    quote = '';
    try {
      quote = money((await lookup(core, 'price', { network: monero.slug })).display);
    } catch {
      quote = 'Price unavailable. The provider may be offline or blocking browser requests.';
    } finally {
      fetchingQuote = false;
    }
  }
</script>

<svelte:window
  onkeydowncapture={handleThemeEscape}
  onkeydown={shortcut}
  onpointerdown={dismissThemePicker}
  onfocusin={dismissThemePicker}
/>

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
    {#if n.slug === 'hypercore'}
      <dt>Spot and Earn</dt>
      <dd>Account refresh sends your address to Hyperliquid for spot balances and supplied assets. Market data requests omit your address.</dd>
    {/if}
    {#if n.slug === 'sol'}
      <dt>Solana gateway</dt>
      <dd>MoltNode may forward requests to QuickNode, PublicNode or Solana.</dd>
    {/if}
    {#if n.staking.length && !n.stakeLink}
      <dt>Staking · Public address{n.slug === 'near' ? ' and pool IDs' : ''}</dt>
      <dd>{n.staking.join(n.slug === 'near' ? ' and ' : ' then ')}</dd>
    {/if}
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
  class:overview={stage === 'list' || stage === 'management'}
  class:workspace={!['list', 'management', 'welcome'].includes(stage)}
>
  {#snippet valuation(row, showUnitPrice = true)}
    <span class="usd">
      <span class="valuation">
        <b>{hidden ? '••••••' : money(row.value)}</b>
        {#if !hidden && row.changeUsd}
          <span class="movement {changeColor(row.changeUsd)}">({money(row.changeUsd)})</span>
        {/if}
      </span>
      {#if showUnitPrice}
        <small class="unit-price">
          <span>{row.price ?? 'Unavailable'}</span>
          {#if row.change}
            <span class="movement {changeColor(row.change)}">({row.change})</span>
          {/if}
        </small>
      {/if}
    </span>
  {/snippet}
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
          {#if stage === 'management'}
            <Icon name="group" size={16} /> Groups and wallets
          {:else if stage === 'welcome'}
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
          {#if groups.length}<CloseButton disabled={busy} onclick={cancelSetup} />{/if}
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
            networks={seedAction === 'derive' && seed && !xmrAccount && !activeScan ? networks : watchNetworks}
            {openMonero}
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
      {:else if stage === 'management'}
        <div class="management">
          <div class="management-title">
            <h1 tabindex="-1" bind:this={heading}>Wallet Management</h1>
            <CloseButton label="Close wallet management" disabled={busy} onclick={() => navigate('list')} />
          </div>
          <WalletManagement {menu} {accounts} {store} {editAvatar} vaultAvailable={!!loadVault} {busy}
            newWallet={newWalletIn} {editName} {startSeed} {reorder} />
        </div>
      {:else if stage === 'list'}
        <h1 class="sr-only" tabindex="-1" bind:this={heading}>Portfolio</h1>
        <div class="selectors">
          <Switcher
            bind:this={groupMenu}
            label="Group"
            value={group}
            options={menu.groups.map(({ name, wallets }) => ({
              name, icon: 'group', detail: wallets.length + (wallets.length === 1 ? ' wallet' : ' wallets'),
            }))}
            shortcut={shortcuts ? 'g' : undefined}
            {busy}
            onselect={(name) => selectWallet(name, walletsFor(name)[0])}
          />
          <span aria-hidden="true">/</span>
          <Switcher
            bind:this={walletMenu}
            label="Wallet"
            {store}
            value={wallet}
            options={walletsFor(group).map((name) => {
              const locked = menu.seeds.some((s) => s.group === group && s.wallet === name);
              return { name, avatar: avatarId(group, name), icon: locked ? 'lock' : 'eye', detail: locked ? 'Seed phrase' : 'Watch only' };
            })}
            shortcut={shortcuts ? 'w' : undefined}
            {busy}
            onselect={(name) => selectWallet(group, name)}
          />
          <button class="manage-link" title="Wallet Management" aria-label="Wallet Management"
            disabled={busy} onclick={() => navigate('management')}>
            <Icon name="group" size={18} /> Manage
          </button>
        </div>
        {@const artwork = avatarId(group, wallet)}
        <div class="summary">
          {#if artwork}
            <Avatar backdrop name={wallet} id={artwork} {store} />
          {/if}
          <div class="row heading summary-top">
            <div class="row amount">
              <strong>{hidden ? '••••••' : money(portfolio.total)}</strong>
              <button
                class="icon"
                aria-label={hidden ? 'Show balances' : 'Hide balances'}
                aria-pressed={hidden}
                onclick={() => {
                  if (!hidden && query && walletRows.some((r) =>
                    r.network === 'near' && accounts[r.i].address.includes(query))) filter = '';
                  hidden = !hidden;
                }}
              >
                <Icon name={hidden ? 'hidden' : 'eye'} />
              </button>
            </div>
            <div class="row refresh-tools">
              <button
                class="icon" class:updating={!!progress} aria-label="Refresh wallet" title="Refresh wallet (R)"
                disabled={busy || !!progress || !online || !walletRows.length}
                onclick={refreshWallet}
                aria-keyshortcuts={shortcuts ? 'r' : undefined}
                ><Icon name="refresh" /></button
              >
              <button class="icon" title="Refresh providers" aria-label="Refresh providers"
                onclick={() => providers.showModal()}><Icon name="network" /></button>
            </div>
          </div>
          <div class="row heading readings">
            {#if !hidden && portfolio.change && !partialPositions}
              <span>
                <span class="movement {changeColor(portfolio.change.usd)}"
                  >{money(portfolio.change.usd)} ({portfolio.change.percent})</span> 24h
              </span>
            {/if}
            <span role="status">
              {#if progress}
                {progress}
              {:else}
                {portfolio.priced === 0 ? 'No readings yet' : portfolio.priced < portfolio.count || partialPositions ? 'Partial total' : 'Saved readings'}
                · {portfolio.priced}/{portfolio.count} priced
              {/if}
            </span>
          </div>
        </div>
        <RefreshProviders bind:this={providers}
          networks={[...new Set(walletRows.map((r) => r.network))].map(chain)} />
        <div class="row heading holdings">
          <h2>Holdings <span>({portfolio.count})</span></h2>
          <div class="row actions">
            <button class="icon" aria-label="Search assets" title="Search assets"
              aria-expanded={searching} bind:this={searchButton} onclick={toggleSearch}>
              <Icon name={searching ? 'close' : 'search'} />
            </button>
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
        {#if searching}
          <div class="search">
            <Icon name="search" size={18} />
            <input aria-label="Filter holdings" type="search" bind:this={searchInput}
              bind:value={filter} placeholder="Search assets"
              onkeydown={(event) => {
                if (event.key === 'Escape') {
                  event.preventDefault();
                  toggleSearch();
                }
              }} />
          </div>
        {/if}
        {#if checkingNames}<p role="status">Checking linked NEAR names…</p>{/if}
        {#each sections as section (section.ids.join(','))}
          {#snippet holdings()}
            {#each section.visible as i (i)}
              {@const row = portfolio.rows[i]}
              {@const n = chain(row.network)}
              {@const name = section.nearGroup
                ? (hidden ? 'Account ' + accountLabels.get(i) : accounts[i].address)
                : n.name + (accountLabels.has(i) ? ' · ' + accountLabels.get(i) : '')}
              {@const tokens = matchesNetwork(n) || (section.nearGroup && !hidden && name.includes(query))
                ? row.tokens : row.tokens.filter(matchesToken)}
              {@const kind = n.slug === 'hypercore' ? 'position' : 'token'}
              {@const countLabel = tokens.length + ' ' + kind + (tokens.length === 1 ? '' : 's')}
              {@const expanded = !!query || !accounts[i].tokensCollapsed}
              <div class="holding native-row" class:long-address={section.nearGroup && name.length > 16}>
                <button class="native-details" disabled={busy} title="View details"
                  aria-label={'View ' + name + ' details'} onclick={() => showDetails(i)}></button>
                <Coin {n} />
                <span class="asset">
                  <b>{name}</b>
                  {#if n.slug === 'xmr' && scanState}<small>{scanState}</small>{/if}
                  {#if failedReading(i)}<small class="failure">Update failed</small>{/if}
                  {#if tokens.length}
                    <button class="token-toggle" aria-expanded={expanded} disabled={!!query}
                      aria-disabled={busy || !!query}
                      aria-label={name + ' · ' + countLabel}
                      onclick={() => toggleTokens(i)}>
                      <Icon name="down" size={15} /> {countLabel}
                    </button>
                  {/if}
                </span>
                <span class="balance">
                  {hidden ? '••••••' : row.balance === null ? 'Unavailable' : row.compact + ' ' + n.symbol}
                </span>
                {@render valuation(row)}
                {#if row.stake || (!accounts[i].stake?.balance && (accounts[i].stake?.id || status[i]?.stake))}
                  <div class="stake-line">
                    <span>Staked{row.stake?.included ? ' · Included' : ''}{status[i]?.stake?.startsWith('Failed') && row.stake ? ' · Saved' : ''}</span>
                    <span class="balance">{hidden ? '••••••' : row.stake ? row.stake.compact + ' ' + n.symbol : 'Unavailable'}</span>
                    {#if row.stake}
                      {@render valuation(row.stake, false)}
                    {:else}
                      <span class="usd">{hidden ? '••••••' : '—'}</span>
                    {/if}
                  </div>
                {/if}
              </div>
              {#if tokens.length && expanded}
                <div class="token-list">
                  {#each tokens as token (token.id)}
                    <button class="holding token-row" disabled={busy}
                      title={token.id} onclick={() => tokenDialog.open(i, token.id)}>
                      <span class="token-icon" aria-hidden="true">
                        {token.symbol.slice(0, 2).toUpperCase()}<Coin {n} size={13} />
                      </span>
                      <span class="asset">
                        <b>{token.symbol}</b>
                        {#if token.kind}
                          <small>{token.kind} · #{token.id.split(':')[1]}{token.included ? ' · Included' : ''}</small>
                        {:else}
                          <small>{token.id.length > 16 ? token.id.slice(0, 6) + '…' + token.id.slice(-4) : token.id}</small>
                        {/if}
                        {#if status[i]?.[token.id]}<small class="failure">{status[i][token.id]}</small>{/if}
                      </span>
                      <span class="balance">{hidden ? '••••••' : token.balance === null ? 'Unavailable' : token.compact + ' ' + token.symbol}</span>
                      {@render valuation(token)}
                    </button>
                  {/each}
                </div>
              {/if}
            {/each}
          {/snippet}
          {#if section.ids.length > 1}
            {@const headingId = 'account-heading-' + section.ids[0]}
            <div class="account-group" role="group" aria-labelledby={headingId}>
              <h3 class="group-heading" id={headingId}>
                {#if section.nearGroup}
                  <span>NEAR Accounts<small>{section.ids.length} accounts</small></span>
                {:else}
                  <span>EVM Account
                    <small>{section.ids.length} networks{#if !hidden} · <span class="evm-address">{shortAddress(accounts[section.ids[0]].address)}</span>{/if}</small>
                  </span>
                {/if}
                {#if !hidden}<b>{money(section.total)}</b>{/if}
              </h3>
              {@render holdings()}
            </div>
          {:else}
            {@render holdings()}
          {/if}
        {:else}
          {#if !wallet}<p>Create a wallet in this group. <button class="link" disabled={busy} onclick={() => startAdd(true)}>New wallet</button></p>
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
              onclick={() => (creating && loadVault ? navigate('welcome') : cancelSetup())}
            />
          {/if}
        </div>
        {#if !creating}<p>{group} / {wallet}</p>{/if}
        <form onsubmit={review}>
          {#if creating}
            <label>
              Wallet name<input
                required
                maxlength="18"
                autocomplete="off"
                bind:value={draftWallet}
                disabled={busy}
              />
            </label>
            <small>Group · {group}</small>
          {/if}
          <NetworkPicker networks={watchNetworks} {selected} disabled={busy} onchoose={choose} />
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
          {#if creating}
            <button
              type="button"
              class="secondary"
              disabled={!ready || busy || !draftWallet.trim() || !!address.trim()}
              onclick={() => manage({ action: 'create', group, wallet: draftWallet.trim() })}
            >Create empty wallet</button>
          {/if}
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
          {group} / {stage === 'remove' ? wallet : draftWallet}
        </p>
        <div class="identity review">
          <Coin n={selected} />
          <div><b>{selected.name} · {selected.symbol}</b><small>{selected.scope}</small></div>
        </div>
        <code>{address}</code>
        {#if path}<p>Receiving path · {path}</p>{/if}
        {#if stage === 'remove'}
          <p>
            Remove this account, its tracked tokens and local readings for {affected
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
          <button class="primary" disabled={busy || !online} onclick={saveAndFetch}>
            {busy ? 'Saving…' : 'Save and fetch'}
            <Icon name="arrow" />
          </button>
        {/if}
      {/if}
      {#if core && !ready}
        <div class="notice failure" role="alert">
          Browser storage is unavailable or unreadable. Allow site data and reload. No saved data was replaced.
        </div>
      {/if}

      {#if notice}<div class="notice failure" role="alert">{notice}</div>
      {:else if stage === 'list' && refreshNotice}<div class="notice failure" role="alert">{refreshNotice}</div>{/if}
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
  {#if avatarTarget}
    <AvatarEditor target={avatarTarget} {store} save={saveAvatar} close={() => avatarTarget = null} />
  {/if}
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
        <p>Remove {subject.group}{target === 'wallet' ? ' / ' + subject.wallet : ''} from this browser?</p>
      {:else}
        {#if action === 'rename' && subject}<p>{subject.group}{target === 'wallet' ? ' / ' + subject.wallet : ''}</p>{/if}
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
  {#if core}
    <TokenDialog bind:this={tokenDialog} {core} {accounts} {portfolio} {chain} {online}
      {progress} {status} bind:hidden {stamp} {money} {quantity} commit={commitToken} refresh={updateRows} />
  {/if}
  <dialog bind:this={details} aria-label="Holding details" onclose={() => (detailIndex = -1)}>
    {#if detailIndex >= 0 && accounts[detailIndex]}
      {@const a = accounts[detailIndex]}
      {@const n = chain(a.network)}
      {@const row = portfolio.rows[detailIndex]}
      <div class="row heading">
        <div class="identity">
          <Coin {n} />
          <h2>{n.name}{accountLabels.has(detailIndex) ? ' · ' + accountLabels.get(detailIndex) : ''}</h2>
        </div>
        <button class="icon" aria-label="Close details" onclick={() => details.close()}>
          <Icon name="close" />
        </button>
      </div>
      <p>{n.kind} · {n.scope}</p>
      {#if n.slug === 'xmr'}
        <p>Last completed balance includes locked outputs. Pending transactions are excluded. Refresh updates the price only.</p>
        <button class="primary" disabled={!loadVault || !seed || (!!activeScan && activeScan !== seed.id)}
          onclick={openMonero}>{activeScan ? 'View scan' : 'Resume or restart scan'}</button>
      {/if}
      {@render sources(n)}
      {#if n.slug === 'hypercore'}
        {#if status[detailIndex]?.spot}<p class="failure">Spot update failed.</p>{/if}
        {#if status[detailIndex]?.earn}<p class="failure">Earn update failed.</p>{/if}
      {/if}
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
        <dd>{hidden ? '••••••' : quantity(row.balance)} {n.symbol} · {stamp(a.balance?.time)} {@render readingStatus(status[detailIndex]?.balance)}</dd>
        {#if row.stake || (!a.stake?.balance && n.staking.length && (!n.stakeLink || a.stake))}
          <dt>Staked{row.stake?.included ? ' · Included in balance' : ''}</dt>
          <dd>{hidden ? '••••••' : row.stake ? quantity(row.stake.balance) + ' ' + n.symbol + ' · ' + money(row.stake.value) : 'Unavailable'}
            · {stamp(a.stake?.balance?.time)} {@render readingStatus(status[detailIndex]?.stake)}</dd>
        {/if}
        <dt>USD price</dt>
        <dd>{row.price ?? 'Unavailable'} · {stamp(a.price?.time)} {@render readingStatus(status[detailIndex]?.price)}</dd>
        <dt>{row.stake ? 'Native balance value' : 'Estimated value'}</dt>
        <dd>{hidden ? '••••••' : money(row.value)}</dd>
        {#if a.path}<dt>Receiving path</dt>
          <dd>{a.path}</dd>{/if}
        <dt>Public address</dt>
        <dd><code>{hidden ? '••••••' : a.address}</code></dd>
      </dl>
      {#if n.stakeLink && !hidden}
        <details class="stake-link" open={!!a.stake}>
          <summary>{a.stake ? 'Staking link' : 'Link staking'}</summary>
          <p>Linking shares the public ID{['pol','ton','strk'].includes(n.slug) ? ' and account address' : ''} with {n.staking[0]} now and on future refreshes. Verify ownership and avoid counting the same stake twice.</p>
          <label>{n.stakeLink}<input bind:value={stakeId} spellcheck="false" disabled={busy || !!progress} /></label>
          {#if stakeError}<p class="failure">{stakeError}</p>{/if}
          <div class="controls">
            <button disabled={busy || !!progress || !online || !stakeId.trim() || stakeId.trim() === a.stake?.id}
              onclick={() => setStakeLink(detailIndex, stakeId.trim())}>{a.stake ? 'Replace link' : 'Link and refresh'}</button>
            {#if a.stake}<button disabled={busy || !!progress} onclick={() => setStakeLink(detailIndex, '')}>Unlink</button>{/if}
          </div>
        </details>
      {/if}
      {#if hidden}<button class="secondary" onclick={() => (hidden = false)}>
          Show balances and address
        </button>
      {:else}<button class="secondary" onclick={copyAddress}>
          <Icon name="copy" /> Copy address
        </button>
        <div aria-live="polite" class:success={copied === true} class:failure={copied === false}>
          {#if copied}Address copied{:else if copied === false}Select and copy the address above.{/if}
        </div>{/if}
      <div class="controls">
        <button disabled={busy || !!progress || !online} onclick={() => {
          updateRows([detailIndex]);
          details.close();
        }}><Icon name="refresh" size={16} /> {n.slug === 'xmr' ? 'Refresh price' : 'Refresh account'}</button>
        {#if n.tokens && !hidden}
          <button disabled={busy || !!progress || !online} onclick={() => {
            tokenDialog.open(detailIndex);
            details.close();
          }}><Icon name="plus" size={16} /> Add token</button>
        {/if}
        <button disabled={busy || (n.slug === 'xmr' && !!activeScan)} onclick={() => {
          details.close();
          reviewRemoval(detailIndex);
        }}><Icon name="trash" size={16} /> Delete account</button>
      </div>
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
  {#if loadVault && monero}
    <MoneroScan bind:this={xmrDialog} network={monero} {seed} account={xmrAccount} {loadVault} {store}
      {online} commit={saveScan} bind:active={activeScan} bind:scanState />
  {/if}
  <WalletHelp bind:this={help} networks={watchNetworks} {monero} vault={!!loadVault}
    bind:shortcuts {online} {fetchingQuote} {priceOnly} {quote} />
</div>
