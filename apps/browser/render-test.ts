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
assert.doesNotMatch(welcome, /Test build/);
assert.ok(welcome.includes('Test wallets only. Never use real recovery words or funds.'));
checkHeader(body, 'eye-plus', 'Add Watch Only Wallet');
assert.ok(!welcome.includes('core-loading'));
assert.ok(!welcome.includes('Browser storage is unavailable'));
const profile = core('profile', { accounts: [], action: 'create', group: 'Main', wallet: 'Saved' });
const { body: returning } = render(App, { props: { ...setup, profile } });
assert.ok(returning.includes('Total Portfolio'));
checkHeader(returning, 'eye', 'Watch Only Wallet');
const seeded = core('profile', {
  ...profile, action: 'create', group: 'Main', wallet: 'Watch Only', seedId: 'ab'.repeat(16),
});
const locked = render(App, { props: { ...setup, profile: seeded } }).body;
checkHeader(locked, 'lock', 'Seed Phrase Wallet');
assert.ok(locked.includes('aria-label="Locked"'));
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
