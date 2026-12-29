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
const { default: App } = await import('./src/App.svelte');
const core = bridge(
  await Bun.file('../../target/wasm32-unknown-unknown/release/mnyawa_browser.wasm').arrayBuffer(),
);
const { body } = render(App, { props: { core } });
for (const text of [
  'Mnyala Wallet',
  'Choose theme',
  'Color mode',
  'Dark',
  'Light',
  ...themes.flatMap((theme) => [theme.name, theme.dark]),
  'Watch a public address',
  'Group name',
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
assert.ok(!body.includes('Apply theme'));
assert.ok(body.includes('aria-controls="theme-options"'));
assert.ok(body.includes('role="radiogroup"'));
assert.ok(!body.includes('<dialog class="appearance"'));
const picker = body.split('aria-label="Choose a network"')[1].split('</dialog>')[0];
assert.ok(!picker.includes('Monero') && !picker.includes('XMR'));
assert.ok(!body.includes('https://'));
console.log('Svelte onboarding markup and network picker passed');
const { body: welcome } = render(App, { props: { core, workerSource: 'offline-test' } });
assert.ok(welcome.includes('class="cursor-trail" aria-hidden="true"'));
assert.ok(welcome.includes('aria-label="Pause wallet animation"'));
assert.ok(!body.includes('Pause wallet animation'));
for (const stop of ['base', 'mid', 'tip']) {
  assert.ok(welcome.includes('stop-color="var(--flame-' + stop + ')"'), 'missing themed ' + stop);
}
for (const action of ['Create a new wallet', 'Import recovery phrase', 'Watch a public address']) {
  assert.ok(welcome.includes(action));
}
assert.ok(!welcome.includes('Group name'));
assert.ok(!body.includes('Import recovery phrase'));

const { default: SeedGrid } = await import('./src/SeedGrid.svelte');
for (const mode of ['import', 'confirm', 'display']) {
  const { body: grid } = render(SeedGrid, { props: { mode } });
  assert.equal(grid.match(/class="word-cell"/g)?.length, 12);
  assert.ok(grid.includes('Show words'));
  if (mode === 'display') assert.equal(grid.match(/••••/g)?.length, 12);
  else {
    assert.equal(grid.match(/type="password"/g)?.length, 12);
    assert.ok(grid.includes('aria-label="Word 12"') && grid.includes('pattern="[a-z]{1,8}"'));
  }
}
