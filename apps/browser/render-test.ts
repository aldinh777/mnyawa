import assert from 'node:assert/strict';
import { compile } from 'svelte/compiler';
import { render } from 'svelte/server';
import { bridge } from './src/bridge.js';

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
  'Ember',
  'Lagoon',
  'Midnight',
  'Paper',
  'Apply theme',
  'Create wallet',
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
const picker = body.split('aria-label="Choose a network"')[1].split('</dialog>')[0];
assert.ok(!picker.includes('Monero') && !picker.includes('XMR'));
assert.ok(!body.includes('https://'));
console.log('Svelte onboarding markup and network picker passed');
