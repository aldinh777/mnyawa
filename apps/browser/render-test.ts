import assert from 'node:assert/strict';
import { compile } from 'svelte/compiler';
import { render } from 'svelte/server';
import { bridge } from './src/bridge.js';
import { themes } from './src/themes.js';

// Render the same component without a browser, network calls or a wallet profile.
Bun.plugin({
  name: 'svelte-test',
  setup(builder) {
    builder.onLoad({ filter: /\.svelte$/ }, async ({ path }) => {
      const { js } = compile(await Bun.file(path).text(), { filename: path, generate: 'server' });
      return { contents: js.code, loader: 'js' };
    });
  },
});
const { default: Startup } = await import('./src/Startup.svelte');
const { body: loading } = render(Startup, { props: { start: async () => {} } });
assert.ok(!loading.includes('Loading wallet tools…'));
assert.doesNotMatch(loading, /art-panel|Welcome to Mnyala|Total Portfolio|<button|<input/);
const { default: App } = await import('./src/App.svelte');
const { body: early } = render(App, { props: { loadVault: async () => {} } });
assert.ok(early.includes('Welcome to Mnyala') && early.includes('art-panel'));
assert.ok(!early.includes('Browser storage is unavailable'));
assert.doesNotMatch(early, /core-loading|Loading wallet tools/);
const { default: CoreLoading } = await import('./src/CoreLoading.svelte');
const { body: loader } = render(CoreLoading, { props: {} });
assert.ok(loader.includes('Loading wallet tools…'));
assert.equal(loader.match(/class="gear-wheel"/g)?.length, 1);
assert.equal(loader.match(/class="gear-flame"/g)?.length, 1);
const core = bridge(
  await Bun.file('./dist/core.wasm').arrayBuffer(),
);
const empty = { core, profile: core('profile', { accounts: [] }), store: async () => {} };
const { body } = render(App, { props: empty });
for (const text of [
  'Mnyala Wallet',
  'Choose theme',
  'Switch to light mode',
  ...themes.flatMap((theme) => [theme.name, theme.dark]),
  'Watch a public address',
  'Group · Main',
  'Create empty wallet',
  'Wallet name',
  'Review address',
  'Choose network',
  'Bitcoin',
  'Fetch XMR price',
  'X Layer',
  'Never enter a private key',
]) {
  assert.ok(body.includes(text), 'missing ' + text);
}
assert.doesNotMatch(body, /Group name|Wallet settings|Create empty group|list="groups"/);
assert.match(body, /Wallet name<input[^>]*value="Watch Only"/);
assert.ok(!body.includes('font-picker'));
assert.match(body, /aria-label="Dark mode" aria-pressed="true"[^>]*>[\s\S]*?#mnyala-sun/);
assert.ok(body.indexOf('aria-label="Dark mode"') > body.indexOf('id="theme-options"'));
assert.ok(!body.includes('#mnyala-help'));
assert.ok(body.includes('class="close-button" aria-label="Close help"'));
const helpPanel = (html) => html.match(/<dialog class="help-dialog"[^]*?<\/dialog>/)[0];
const watchHelp = helpPanel(body);
assert.match(watchHelp, /Watch only/);
assert.doesNotMatch(watchHelp, /Seeds encrypted/);
assert.match(watchHelp, /30 networks/);
assert.match(watchHelp, /No signing or sending/);
assert.match(watchHelp, /Addresses and balances are unencrypted/);
assert.match(watchHelp, /type="checkbox" role="switch" checked/);
assert.deepEqual([...watchHelp.matchAll(/<kbd>(.)<\/kbd>/g)].map((m) => m[1]), [...'GWENIRT']);
assert.match(watchHelp, /coins.llama.fi[^]*api.kraken.com/);
assert.match(body, /<footer>[\s\S]*?>Help<\/button>/);
assert.ok(!body.includes('theme-modes'));
assert.ok(!body.includes('Apply theme'));
assert.ok(body.includes('aria-controls="theme-options"'));
assert.ok(body.includes('role="radiogroup"'));
assert.ok(!body.includes('<dialog class="appearance"'));
const picker = body.split('aria-label="Choose a network"')[1].split('</dialog>')[0];
for (const n of core('networks')) {
  const icon = `href="#network-${n.slug}"`;
  assert.equal(picker.includes(icon), n.watch, n.slug);
  assert.ok(body.includes(icon), n.slug);
}
assert.ok(!picker.includes('Monero') && !picker.includes('XMR'));
assert.ok(!body.includes('https://'));
console.log('Svelte onboarding markup and network picker passed');
const setup = { ...empty, loadVault: async () => {} };
const { body: welcome } = render(App, { props: setup });
assert.ok(welcome.includes('Welcome to Mnyala'));
function checkHeader(screen, icon, label) {
  const header = screen.split('<header>')[1].split('</header>')[0];
  assert.ok(header.includes(`href="#mnyala-${icon}"`), icon);
  assert.ok(header.includes(label), label);
}
checkHeader(welcome, 'wallet', 'Wallet Setup');
assert.doesNotMatch(welcome, /Test build|Test wallets only|Never use real recovery words or funds/);
checkHeader(body, 'eye-plus', 'Add Watch Only Wallet');
assert.ok(!welcome.includes('core-loading'));
assert.ok(!welcome.includes('Browser storage is unavailable'));
assert.match(helpPanel(welcome), /Experimental[^]*Seeds encrypted locally[^]*offline backup/);
const profile = core('profile', { accounts: [], action: 'create', group: 'Main', wallet: 'Saved' });
const { body: returning } = render(App, { props: { ...setup, profile } });
assert.match(returning, /aria-label="Wallet Management"/);
assert.ok(returning.includes('No readings yet'));
assert.ok(returning.includes('No networks yet'));
assert.doesNotMatch(returning, /<select\b/);
for (const [label, key] of [['Group', 'g'], ['Wallet', 'w']]) {
  const trigger = returning.match(new RegExp('<button[^>]*role="combobox"[^>]*aria-label="' + label + '"[^>]*>'))?.[0];
  assert.ok(trigger?.includes('aria-keyshortcuts="' + key + '"'));
  assert.ok(trigger.includes('aria-expanded="false"'));
  const id = trigger.match(/aria-controls="([^"]+)"/)[1];
  assert.ok(returning.includes('id="' + id + '" class="switch-options" role="listbox" aria-label="' + label + '" hidden'));
}
assert.doesNotMatch(returning, /class="wallet-group"|Reveal recovery phrase/);
assert.doesNotMatch(returning, /class="summary-art"/);
const illustrated = core('profile', {
  ...profile, action: 'avatar', group: 'Main', wallet: 'Saved', avatarId: 'ac'.repeat(16),
});
const illustratedScreen = render(App, { props: { ...setup, profile: illustrated } }).body;
assert.match(illustratedScreen, /class="summary">[^]*?class="summary-art" aria-hidden="true"/);
const other = core('profile', { ...illustrated, action: 'create', group: 'Main', wallet: 'Other' });
assert.doesNotMatch(render(App, { props: { ...setup, profile: other } }).body, /class="summary-art"/);
const { default: WalletManagement } = await import('./src/WalletManagement.svelte');
const management = (data, vaultAvailable = true) =>
  render(WalletManagement, { props: { ...data, vaultAvailable, busy: false } }).body;
const emptyGroup = core('profile', { ...profile, action: 'group', group: 'Empty' });
const emptyScreen = render(App, { props: { ...setup, profile: emptyGroup } }).body;
assert.match(emptyScreen, /role="combobox"[^>]*aria-label="Wallet"[^>]* disabled/);
assert.ok(emptyScreen.includes('No wallets'));
const tree = management(emptyGroup);
assert.match(tree, /class="new-group"[^>]*>[\s\S]*?New group[\s\S]*?class="wallet-group"/);
assert.equal(tree.match(/class="wallet-group"/g)?.length, 2);
assert.equal(tree.match(/class="wallet-entry"/g)?.length, 1);
assert.doesNotMatch(tree, /aria-label="Reorder wallet Saved"[^>]*disabled/);
assert.match(management(profile), /aria-label="Reorder wallet Saved"[^>]*disabled/);
assert.match(tree, /disabled[^>]*aria-label="Delete group Main/);
assert.match(tree, /aria-label="Delete group Empty"/);
assert.match(tree, /aria-label="Edit avatar for Saved"/);
assert.match(returning, /class="wallet-avatar"/);
assert.doesNotMatch(returning, /type="file"/);
assert.doesNotMatch(tree, /disabled[^>]*aria-label="Delete group Empty/);
assert.doesNotMatch(tree, /Reveal recovery phrase/);
const renderAccounts = (accounts) => render(App, {
  props: { ...setup, profile: core('profile', { accounts }) },
}).body;
for (const [units, color, usd, percent] of [
  ['2000000000000', 'gain', '+$1,500.00', '+100.00%'],
  ['500000000000', 'loss', '-$750.00', '-50.00%'],
]) {
  const priced = core('profile', {
    accounts: [{
      network: 'base', address: '0x' + 'ab'.repeat(20),
      balance: { units: '1500000000000000000000', time: 86401 },
      price: { units, time: 86401, previous: { units: '1000000000000', time: 1 } },
    }],
  });
  const screen = render(App, { props: { ...setup, profile: priced } }).body;
  assert.equal(screen.split('class="movement ' + color + '"').length - 1, 3);
  assert.ok(screen.includes(usd + ' (' + percent + ')</span> 24h'));
  assert.ok(screen.includes('(' + usd + ')'));
  assert.ok(screen.includes('(' + percent + ')'));
  const staked = renderAccounts([{
    network: 'sol', address: '11111111111111111111111111111111',
    stake: { id: '', balance: { units: '1500000000000', time: 86401 } },
    price: priced.accounts[0].price,
  }]);
  const line = staked.match(/class="stake-line"[^]*?<\/div>/)[0];
  assert.ok(line.includes(color === 'gain' ? '$3,000.00' : '$750.00'));
  assert.ok(line.includes('class="movement ' + color + '">(' + usd + ')'));
  assert.doesNotMatch(line, /unit-price|%/);
}
checkHeader(returning, 'eye', 'Watch Only Wallet');
const portfolio = core('profile', {
  accounts: ['base', 'eth', 'base'].map((network, i) => ({
    address: '0x' + (i === 2 ? 'cd' : 'ab').repeat(20),
    network,
    ...(i ? {} : {
      balance: { units: '1000000000000000000', time: 1 },
      price: { units: '1000000000000', time: 1 },
    }),
  })),
});
const holdings = render(App, { props: { ...setup, profile: portfolio } }).body;
const tokenAccount = {
  ...portfolio.accounts[0],
  tokens: [{ id: '0x' + 'cf'.repeat(20), symbol: 'USDC', decimals: 6,
    balance: { units: '2500000', time: 1 }, price: { units: '1000000000000', time: 1 } }],
};
function tokenScreen(tokensCollapsed, selected) {
  const accounts = [{ ...tokenAccount, tokensCollapsed }, { ...portfolio.accounts[1], selected }];
  return render(App, { props: { ...setup, profile: core('profile', { accounts }) } }).body;
}
const expandedTokens = tokenScreen(false, false);
assert.match(expandedTokens, /class="token-toggle" aria-expanded="true"/);
assert.match(expandedTokens, /class="holding token-row"[^]*?USDC[^]*?2.5 USDC[^]*?\$2.50/);
assert.match(expandedTokens, /EVM Account[^]*?2 networks[^]*?0xababab…ababab[^]*?\$3.50/);
assert.match(expandedTokens, /class="holding native-row">[^]*?class="native-details"[^]*?<\/button>[^]*?class="token-toggle"[^]*?<\/button>[^]*?<\/div>[^]*?class="token-list"/);
assert.match(expandedTokens, /2\/3 priced/);
assert.doesNotMatch(tokenScreen(true, false), /class="holding token-row"/);
assert.equal(tokenScreen(false, true), expandedTokens);
const grouped = renderAccounts(['ab', 'cd'].flatMap((byte) => ['eth', 'base'].map((network) => ({
  network, address: '0x' + byte.repeat(20), balance: { units: '0', time: 1 },
}))));
const cards = grouped.split('<div class="account-group" role="group"').slice(1);
assert.equal(cards.length, 2);
for (const card of cards) {
  assert.match(card, /aria-labelledby="(account-heading-\d+)">[^]*?<h3 class="group-heading" id="\1">/);
  assert.equal(card.match(/class="holding native-row"/g)?.length, 2);
}
assert.equal(grouped.match(/0 ETH/g)?.length, 4);
assert.doesNotMatch(grouped, /class="token-toggle"|class="controls members"/);
const nearAddresses = ['first.near', 'second.near', 'ab'.repeat(32)];
const near = renderAccounts(nearAddresses.map((address, i) => ({
  network: 'near', address, selected: i === 1,
})));
assert.match(near, /class="account-group" role="group"[^]*?NEAR Accounts[^]*?3 accounts/);
assert.doesNotMatch(near, /near-selector|Switch account|class="controls members"/);
assert.equal(near.match(/class="native-details"/g)?.length, 3);
for (const address of nearAddresses) {
  assert.ok(near.includes('<b>' + address + '</b>'));
  assert.ok(near.includes('aria-label="View ' + address + ' details"'));
}
const sol = renderAccounts([{
  stake: { id: '', balance: { units: '1250000000', time: 100 } },
  network: 'sol', address: '11111111111111111111111111111111',
  tokens: [{ ...tokenAccount.tokens[0], id: 'So11111111111111111111111111111111111111112' }],
}]);
assert.match(sol, /class="stake-line"[^]*?Staked[^]*?1\.25 SOL/);
assert.match(sol, /class="stake-line"[^]*?<\/div>\s*(?:<!--.*?-->\s*)*<button class="token-toggle" aria-expanded="true"[^>]*aria-label="Solana · 1 token"/);
const zeroStake = renderAccounts([
  { network: 'sol', address: '11111111111111111111111111111111', stake: { id: '', balance: { units: '0', time: 100 } } },
  { network: 'eth', address: tokenAccount.address, stake: { id: '42', balance: { units: '0', time: 100 } } },
]);
assert.doesNotMatch(zeroStake, /class="stake-line"/);
assert.equal(zeroStake.match(/class="native-details"/g)?.length, 2);
const hyper = renderAccounts([{
  network: 'hypercore', address: tokenAccount.address,
  tokens: ['spot:0', 'earn:0'].map((id, i) => ({ ...tokenAccount.tokens[0], id, included: i === 1 })),
}]);
assert.match(hyper, /Hyperliquid · 2 positions/);
assert.match(hyper, /Spot · #0[^]*?Earn · #0 · Included/);
assert.match(hyper, /Public address for Spot and Earn/);
const nep = renderAccounts([
  { network: 'near', address: 'first.near', tokens: [{ ...tokenAccount.tokens[0], id: 'wrap.near', symbol: 'wNEAR' }] },
  { network: 'near', address: 'second.near' },
]);
assert.match(nep, /first.near · 1 token/);
assert.match(nep, /wNEAR[^]*?wrap.near/);
assert.doesNotMatch(nep, /second.near · 1 token/);
const { default: RefreshProviders } = await import('./src/RefreshProviders.svelte');
for (const n of core('networks')) {
  const { body: card } = render(RefreshProviders, { props: { networks: [n] } });
  assert.equal(card.includes('Public address'), n.watch);
  assert.equal(card.includes('Token price'), n.tokens);
  if (n.tokens) assert.match(card, /Network and token ID[^]*?coins.llama.fi/);
  assert.ok(card.includes(n.symbol + ' only'));
  const hosts = [...(n.watch ? [n.balanceProviders] : []), n.priceProviders, ...(n.tokens ? [n.tokenProviders] : [])];
  assert.equal(card.match(/<dt>Backup<\/dt>/g)?.length ?? 0, hosts.flatMap((route) => route.slice(1)).filter(Boolean).length);
  for (const host of hosts.flat().filter(Boolean)) assert.ok(card.includes(host));
}
const providers = holdings.match(/<dialog class="provider-dialog"[^]*?<\/dialog>/)[0];
assert.equal(providers.match(/class="provider-card"/g)?.length, 2);
assert.match(providers, /class="provider-card" open/);
for (const slug of ['base', 'eth']) {
  assert.ok(providers.includes('#network-' + slug));
  const n = core('networks').find((network) => network.slug === slug);
  for (const host of [...n.balanceProviders, ...n.priceProviders]) assert.ok(providers.includes(host));
}
assert.doesNotMatch(providers, /0x[0-9a-f]{40}/);
assert.match(holdings, /Partial total[\s\S]*?1\/3 priced/);
assert.equal(holdings.match(/class="account-group"/g)?.length, 1);
assert.doesNotMatch(holdings, /class="near-selector"/);
assert.doesNotMatch(sol, /class="account-group"/);
assert.equal(holdings.match(/class="holding native-row"/g)?.length, 3);
assert.match(holdings, /aria-label="Search assets"[^>]*aria-expanded="false"/);
assert.match(management(portfolio), /disabled[^>]*aria-label="Delete wallet/);
assert.doesNotMatch(holdings, /Filter holdings|Refresh account|Delete account/);
assert.doesNotMatch(holdings, /class="movement|24h ·/);
const seeded = core('profile', {
  ...profile, action: 'create', group: 'Main', wallet: 'Watch Only', seedId: 'ab'.repeat(16),
});
const locked = render(App, { props: { ...setup, profile: seeded } }).body;
checkHeader(locked, 'lock', 'Seed Phrase Wallet');
assert.ok(locked.includes('aria-label="Locked"'));
assert.match(management(seeded), /aria-label="Reveal recovery phrase for Watch Only"/);
assert.match(management(seeded, false), /disabled[^>]*aria-label="Delete wallet Watch Only/);
assert.match(management(seeded), /<strong>Active<\/strong>/);
const switched = core('profile', { ...seeded, action: 'select', group: 'Main', wallet: 'Saved' });
checkHeader(render(App, { props: { ...setup, profile: switched } }).body, 'eye', 'Watch Only Wallet');
assert.ok(!returning.includes('Welcome to Mnyala') && !returning.includes('art-panel'));
const { body: blocked } = render(App, { props: { core, loadVault: async () => {} } });
assert.ok(blocked.includes('Browser storage is unavailable'));
assert.match(blocked, /aria-label="Create a new wallet"[^>]*disabled/);
assert.ok(welcome.includes('class="cursor-trail" aria-hidden="true"'));
assert.ok(welcome.includes('class="wallet-body"') && welcome.includes('href="#wallet-mark"'));
assert.ok(!returning.includes('class="wallet-body"'));
for (const screen of [welcome, body, returning]) {
  assert.match(screen, /class="atmosphere" aria-hidden="true"/);
  assert.match(screen, /<footer>[\s\S]*?aria-label="Pause animations"/);
}
for (const stop of ['base', 'mid', 'tip']) {
  assert.ok(welcome.includes('stop-color="var(--flame-' + stop + ')"'), 'missing themed ' + stop);
}
for (const action of ['Create a new wallet', 'Import recovery phrase', 'Watch a public address']) {
  const button = new RegExp(`<button[^>]*aria-label="${action}"[^>]*>`);
  assert.match(early.match(button)?.[0] ?? '', /disabled/);
  assert.match(welcome, button);
  assert.doesNotMatch(welcome.match(button)[0], /disabled/);
}
assert.ok(!welcome.includes('Group name'));
for (const screen of [early, welcome, returning]) {
  assert.ok(!screen.includes('aria-label="Choose a network"'));
}
assert.ok(!body.includes('Import recovery phrase'));

assert.ok(!body.includes('>Cancel<'));
const { default: Seed } = await import('./src/Seed.svelte');
for (const action of ['create', 'import', 'derive', 'reveal', 'delete']) {
  const networks = core('networks').filter((n) => n.watch);
  const { body: screen } = render(Seed, { props: { action, networks } });
  if (action === 'derive') {
    assert.equal(screen.split('aria-label="Choose a network"')[1].split('</dialog>')[0], picker);
    assert.match(screen, /aria-label="Search networks"/);
    assert.doesNotMatch(screen, /<select/);
  } else {
    assert.doesNotMatch(screen, /aria-label="Choose a network"/);
  }
  assert.match(screen, /class="row heading">\s*<h1[\s\S]*<\/h1>[\s\S]*aria-label="Close"[\s\S]*#mnyala-close/);
  assert.ok(!screen.includes('Cancel'));
}

const { default: SeedGrid } = await import('./src/SeedGrid.svelte');
for (const mode of ['import', 'confirm', 'display']) {
  const positions = mode === 'confirm' ? [12, 1, 7] : [];
  const size = mode === 'confirm' ? 3 : 12;
  const { body: grid } = render(SeedGrid, { props: { mode, positions } });
  if (mode === 'confirm') {
    assert.deepEqual([...grid.matchAll(/aria-label="Word (\d+)"/g)].map((m) => +m[1]), positions);
    assert.ok(!grid.includes('Paste a phrase'));
  }
  assert.equal(grid.match(/class="word-cell"/g)?.length, size);
  assert.ok(grid.includes('Show words'));
  if (mode === 'display') assert.equal(grid.match(/••••/g)?.length, 12);
  else {
    assert.equal(grid.match(/type="password"/g)?.length, size);
    assert.ok(grid.includes('aria-label="Word 12"') && grid.includes('pattern="[a-z]{1,8}"'));
  }
}
