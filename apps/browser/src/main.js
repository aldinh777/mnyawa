import { mount } from 'svelte';
import { loadSvg } from './assets.js';
import { storage } from './store.js';
import { loadWasm, vaultLoader } from './wasm.js';
import Startup from './Startup.svelte';
import { bridge } from './bridge.js';

async function readProfile(onRead) {
  const store = await storage();
  const saved = await store();
  const data = Array.isArray(saved) ? { accounts: saved } : saved;
  // A wallet can have no accounts yet. Its group still requires validation.
  const empty = data.accounts.length === 0 &&
    (data.menu === undefined || (Array.isArray(data.menu?.groups) && !data.menu.groups.length));
  onRead(empty);
  return { store, data };
}

const loadVault = vaultLoader(SEED_WORKER, VAULT_DIGEST);

async function loadCore() {
  const core = bridge(await loadWasm('./core.wasm', CORE_DIGEST));
  // A failed preload can be retried when a seed form opens.
  loadVault().catch(() => {});
  return core;
}

async function start(onRead) {
  const [core, local] = await Promise.all([
    loadCore(),
    readProfile(onRead).catch(() => null),
  ]);
  if (!local) return { core };
  try {
    const profile = core('profile', local.data);
    return { core, store: local.store, profile };
  } catch {
    // Keep wallet actions disabled when the local profile cannot be validated.
    return { core };
  }
}

function stylesReady() {
  try {
    const links = document.querySelectorAll('link[rel="stylesheet"]');
    return Array.from(links).every((link) => link.sheet?.cssRules.length);
  } catch {
    // Browsers can deny access to the rules of a blocked stylesheet.
    return false;
  }
}

const target = document.getElementById('app');
if (!stylesReady()) {
  target.setAttribute('role', 'alert');
  target.style.cssText = 'color: CanvasText; background: Canvas; padding: 1rem';
  target.textContent = 'Could not load wallet styles. Check your connection and reload.';
} else {
  loadSvg(document.getElementById('symbols'), './symbols.svg', SYMBOLS_DIGEST)
    .catch(() => document.body.classList.add('missing-symbols'));
  mount(Startup, {
    target,
    props: { start, loadVault },
  });
}
