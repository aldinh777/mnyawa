import { mount } from 'svelte';
import App from './App.svelte';
import { bridge } from './bridge.js';

async function start() {
  const bytes = Uint8Array.from(atob(document.getElementById('wasm').textContent), (c) =>
    c.charCodeAt(0),
  );
  mount(App, {
    target: document.getElementById('app'),
    props: { workerSource: SEED_WORKER, core: bridge(await WebAssembly.compile(bytes)) },
  });
}
start().catch(() => {
  document.getElementById('app').textContent =
    'Unable to start Mnyala. Enable WebAssembly and reload.';
});
