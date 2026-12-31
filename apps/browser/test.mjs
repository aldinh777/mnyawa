import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import test from 'node:test';
import assert from 'node:assert/strict';
import { savedTheme, themes } from './src/themes.js';
import { loadWasm, vaultLoader } from './src/wasm.js';
import { bridge, lookup, mergeReadings, refreshRows } from './src/bridge.js';
import { scanBalances, newAccounts } from './src/scan.js';

const asset = (file) => readFileSync(new URL('./dist/' + file, import.meta.url));
const html = asset('index.html').toString();
const script = asset('app.js').toString();
const sprite = asset('symbols.svg').toString();
const normalizeCss = (css) => css.toString().replace(/\s*([{:,])\s*/g, '$1').replaceAll('"', '');
const boot = normalizeCss(html.match(/<style>([\s\S]+?)<\/style>/)[1]);
const appCss = normalizeCss(asset('app.css'));
const themeCss = normalizeCss(asset('themes.css'));
const wasm = readFileSync(new URL('./dist/core.wasm', import.meta.url));
const core = bridge(wasm);
const networks = core('networks');
const address = '0x' + 'ab'.repeat(20);
const item = { network: 'base', address };
const rpc = (result) => JSON.stringify({ jsonrpc: '2.0', id: 1, result });
const now = Math.floor(Date.now() / 1000);

test('bundled script matches the policy and the module loads offline', () => {
  const hash = createHash('sha256').update(script).digest('base64');
  assert.ok(html.includes(`script-src 'sha256-${hash}' 'wasm-unsafe-eval';`));
  assert.deepEqual(html.match(/<script\b[^>]*>[\s\S]*?<\/script>/g), [
    `<script defer src="./app.js" integrity="sha256-${hash}"></script>`,
  ]);
  assert.equal(networks.length, 31);
  assert.equal(networks.filter((n) => n.watch).length, 30);
  assert.equal(networks.find((n) => !n.watch).slug, 'xmr');
  assert.equal(core('portfolio', { accounts: [] }).total, null);
  assert.ok(!script.includes('MARK_URI'));
});

test('the page links to complete frontend and font notices outside the HTML', () => {
  assert.ok(html.includes('<link rel="license" href="./licenses.txt">'));
  assert.ok(!html.includes('dependency-notices'));
  const notices = asset('licenses.txt').toString();
  for (const file of [
    'svelte/LICENSE.md', 'clsx/license', 'esm-env/LICENSE', 'devalue/LICENSE',
    '@fontsource-variable/dosis/LICENSE',
  ]) {
    const text = readFileSync(new URL('./node_modules/' + file, import.meta.url), 'utf8');
    assert.ok(notices.includes(text), file);
    assert.ok(!html.includes(text), file);
  }
});

test('the page pins separate core and vault binaries without embedding them', () => {
  assert.ok(html.includes("connect-src 'self' "));
  for (const name of ['core', 'vault']) {
    const bytes = readFileSync(new URL(`./dist/${name}.wasm`, import.meta.url));
    assert.ok(script.includes('./' + name + '.wasm'));
    assert.ok(script.includes(createHash('sha256').update(bytes).digest('base64')));
    assert.ok(!script.includes(bytes.toString('base64')));
  }
});

test('vault loader retries failures and reuses only verified cache entries', async (t) => {
  const bytes = readFileSync(new URL('./dist/vault.wasm', import.meta.url));
  const digest = createHash('sha256').update(bytes).digest('base64');
  const previous = globalThis.caches;
  let cached = wasm;
  const cache = {
    match: async () => new Response(cached),
    put: async (_, response) => (cached = await response.arrayBuffer()),
  };
  globalThis.caches = { open: async () => cache };
  t.after(() => {
    if (previous === undefined) delete globalThis.caches;
    else globalThis.caches = previous;
  });
  let requests = 0;
  t.mock.method(globalThis, 'fetch', async (path, options) => {
    assert.equal(path, './vault.wasm?v=' + encodeURIComponent(digest));
    assert.equal(options.integrity, 'sha256-' + digest);
    assert.equal(options.mode, 'same-origin');
    assert.equal(options.redirect, 'error');
    if (++requests === 1) return new Response(null, { status: 404 });
    return new Response(bytes);
  });
  const load = vaultLoader('worker', digest);
  assert.equal(requests, 0);
  await assert.rejects(load(), /Module unavailable/);
  const first = load();
  assert.equal(load(), first);
  assert.ok((await first).module instanceof WebAssembly.Module);
  assert.equal(load(), first);
  await loadWasm('./vault.wasm', digest);
  assert.equal(requests, 2);
  globalThis.caches.open = async () => { throw Error('Storage denied'); };
  await loadWasm('./vault.wasm', digest);
  assert.equal(requests, 3);
});

test('the HTML loader uses the embedded app icon and yields to app content', () => {
  assert.match(html, /<div id="app"><\/div>\s*<div id="boot">/);
  const icon = readFileSync(new URL('../../brand/svg/app-icon.svg', import.meta.url), 'utf8');
  assert.ok(html.includes(`<div role="status" aria-label="Loading Mnyala Wallet">${icon}</div>`));
  assert.ok(!html.includes('href="#wallet-mark"'));
  assert.match(boot, /#app:not\(:empty\)\s*\+\s*#boot\{display:none/);
  assert.ok(boot.includes('@keyframes boot-slide'));
});

test('only boot styles stay inline alongside the artwork mask', () => {
  assert.match(boot, /body\{[^}]*background:#160e0b/);
  assert.doesNotMatch(boot, /var\(|data-theme|button\{|\.shell\{|@font-face/);
  assert.ok(appCss.includes('--mnyala-sans:Dosis'));
  assert.ok(appCss.includes('button{') && appCss.includes('.shell{'));
  assert.ok(themeCss.includes('[data-theme=mnyala]'));
  const mark = readFileSync(new URL('../../brand/svg/mark-cream.svg', import.meta.url), 'utf8');
  assert.ok(html.includes('id="wallet-mark"'));
  assert.ok(html.includes(mark.slice(mark.indexOf('<path'), mark.indexOf('</svg>'))));
  assert.ok(script.includes('wallet-body') && script.includes('#wallet-mark'));
  assert.doesNotMatch(html, /colors\.css|wallet\.svg|mark-cream\.svg/);
});

test('component styles, themes, Dosis and images remain external', () => {
  assert.doesNotMatch(html + script, /<symbol id="mnyala-|data:(image|font)\//);
  assert.ok(html.includes("img-src 'self'; font-src 'self'"));
  assert.doesNotMatch(html, /rel="preload" as="style"|<div id="app" hidden/);
  for (const name of ['themes.css', 'app.css']) {
    const hash = createHash('sha256').update(asset(name)).digest('base64');
    assert.ok(html.includes(`rel="stylesheet" href="./${name}" integrity="sha256-${hash}"`));
  }
  assert.ok(html.includes('as="font" href="./dosis.woff2" type="font/woff2" crossorigin'));
  assert.ok(appCss.includes('url(./dosis.woff2)'));
  assert.equal(asset('dosis.woff2').subarray(0, 4).toString(), 'wOF2');
  assert.ok(script.includes(createHash('sha256').update(asset('symbols.svg')).digest('base64')));
  assert.ok(html.includes('rel="icon" href="./mark.svg"'));
  assert.deepEqual(asset('mark.svg'), readFileSync(new URL('../../brand/svg/mark.svg', import.meta.url)));
});

test('seed setup does not request browser storage persistence', () => {
  assert.doesNotMatch(script, /navigator\.storage\??\.persist/);
  assert.ok(!script.includes('isSecureContext'));
});

test('network identity, locally validated imports and duplicates', () => {
  const account = core('review', { ...item, accounts: [] });
  assert.deepEqual(account, { ...item, group: 'Main', wallet: 'Watch Only' });
  assert.throws(() => core('review', { ...item, address: 'bad', accounts: [] }), /public address/);
  assert.throws(() => core('review', { ...item, accounts: [account] }), /Already watching/);
  assert.equal(core('review', { ...item, network: 'eth', accounts: [account] }).network, 'eth');
  assert.throws(() => core('review', { network: 'xmr', address, accounts: [] }));
});

test('wrong chain and blocked requests do not leak an address', async () => {
  const requests = [];
  await assert.rejects(
    lookup(core, 'balance', item, async (request) => {
      requests.push(request);
      if (requests.length === 1) throw Error('CORS');
      return rpc('0x1');
    }),
    /Wrong network/,
  );
  assert.equal(requests.length, 2);
  assert.ok(!JSON.stringify(requests).includes(address));
  await assert.rejects(
    lookup(core, 'balance', item, async () => 0),
    /browser access/,
  );
});

test('exact quantities, quote privacy and partial portfolio after reload', async () => {
  const balance = await lookup(core, 'balance', item, async ({ body }) => {
    if (body.method === 'eth_chainId') return rpc('0x2105');
    assert.equal(body.params[0], address);
    return rpc('0x14d1120d7b160001');
  });
  assert.equal(balance.units, '1500000000000000001');
  const price = await lookup(core, 'price', item, async ({ url, body }) => {
    assert.equal(url, 'https://coins.llama.fi/prices/current/coingecko:ethereum');
    assert.equal(body, null);
    return JSON.stringify({ coins: { 'coingecko:ethereum': { price: 12.5, timestamp: now } } });
  });
  const accounts = [
    { ...item, balance, price },
    { ...item, network: 'eth' },
  ];
  const p = bridge(wasm)('portfolio', { accounts });
  assert.equal(p.total, '$18.75');
  assert.equal(p.priced, 1);
  assert.equal(p.rows[0].balance, '1.500000000000000001');
  assert.equal(p.rows[1].balance, null);
  assert.equal(
    core('portfolio', { accounts: [{ ...item, price, balance: { units: '0', time: now } }] }).total,
    '$0.00',
  );
});

test('Bitcoin Blake2b uses xbt.live for USD quotes only', async () => {
  const xbt = networks.find((n) => n.slug === 'xbt');
  assert.ok(html.includes('https://xbt.live'));
  assert.ok(!xbt.balanceHosts.includes('xbt.live'));
  const price = await lookup(core, 'price', { network: 'xbt' }, async ({ url }) => {
    assert.equal(url, 'https://xbt.live/api/v1/prices');
    return JSON.stringify({ USD: 42.25, time: now });
  });
  assert.equal(price.display, '42.25');
});

test('FastNEAR native balance uses the public account endpoint', async () => {
  const near = { network: 'near', address: 'fixture.near' };
  const balance = await lookup(core, 'balance', near, async ({ url }) => {
    assert.equal(url, 'https://api.fastnear.com/v1/account/fixture.near/full');
    return JSON.stringify({ account_id: near.address, state: { balance: '123', locked: '4' } });
  });
  assert.equal(balance.units, '123');
});

test('bitcoin fallback and Monero price only', async () => {
  const btc = { network: 'btc', address: '1111111111111111111114oLvT2' };
  const balance = await lookup(core, 'balance', btc, async ({ url }) => {
    if (url.startsWith('https://mempool.cakewallet.com/')) return 429;
    assert.equal(url, 'https://mempool.emzy.de/api/address/' + btc.address);
    return JSON.stringify({
      address: btc.address,
      chain_stats: { funded_txo_sum: 11, spent_txo_sum: 10 },
    });
  });
  assert.equal(balance.units, '1');
  const xmr = await lookup(core, 'price', { network: 'xmr' }, async ({ url }) => {
    assert.ok(url.endsWith('coingecko:monero'));
    return JSON.stringify({ coins: { 'coingecko:monero': { price: 10, timestamp: now } } });
  });
  assert.equal(xmr.display, '10.00');
});

test('storage refuses denied access and stale writes from another tab', async () => {
  const { storage } = await import('./src/store.js');
  const saved = new Map();
  const previous = globalThis.indexedDB;
  try {
    globalThis.indexedDB = {
      open() {
        throw new Error('access denied');
      },
    };
    await assert.rejects(storage(), /access denied/);
    // Minimal asynchronous IDB double for the profile transaction contract.
    const db = {
      transaction() {
        let aborted = false;
        const tx = {
          abort() {
            aborted = true;
            queueMicrotask(() => tx.onabort());
          },
          objectStore() {
            return {
              getAllKeys() {
                const read = { result: [] };
                queueMicrotask(() => read.onsuccess());
                return read;
              },
              get(key) {
                const read = {};
                queueMicrotask(() => {
                  read.result = structuredClone(saved.get(key));
                  read.onsuccess();
                  if (!aborted) tx.oncomplete();
                });
                return read;
              },
              put(value, key) {
                saved.set(key, structuredClone(value));
              },
              delete(key) {
                saved.delete(key);
              },
            };
          },
        };
        return tx;
      },
    };
    globalThis.indexedDB = {
      open() {
        const open = { result: db };
        queueMicrotask(() => open.onsuccess());
        return open;
      },
    };
    const a = await storage(),
      b = await storage();
    assert.deepEqual(await a(), []);
    assert.deepEqual(await b(), []);
    await a([item]);
    await assert.rejects(b([]), /changed/);
    const reopened = await storage();
    assert.deepEqual(await reopened(), [item]);
    const migrated = core('profile', { accounts: [item] });
    await reopened(migrated.accounts, migrated.menu);
    assert.deepEqual(await a(), migrated);
    await reopened([]);
    assert.deepEqual(await a(), []);
    saved.set('watch', { accounts: null });
    await assert.rejects(a(), /unavailable/);
    assert.equal(saved.get('watch').accounts, null);
  } finally {
    if (previous === undefined) delete globalThis.indexedDB;
    else globalThis.indexedDB = previous;
  }
});

test('legacy browser entries migrate in memory and shared EVM accounts stay scoped to their wallet', () => {
  const saved = [
    { ...item, balance: { units: '123', time: now } },
    { ...item, network: 'eth' },
    { ...item, network: 'arb', wallet: 'Another', group: 'Main' },
    { ...item, network: 'op', wallet: 'Watch Only', group: 'Travel' },
  ];
  const accounts = core('load', { accounts: saved });
  assert.equal(saved[0].group, undefined);
  assert.deepEqual(accounts[0], { ...saved[0], group: 'Main', wallet: 'Watch Only' });
  assert.deepEqual(
    core('portfolio', { accounts }).rows.map((r) => r.account),
    [0, 0, 2, 3],
  );
  assert.throws(() => core('load', { accounts: [{ ...item, group: 'bad/name', wallet: 'Test' }] }));
  assert.throws(() => core('load', { accounts: [{ ...item, wallet: 'Test' }] }));
  assert.throws(
    () =>
      core('review', {
        accounts,
        network: 'near',
        address: 'test-fixture.near',
        creating: true,
        group: 'Main',
        wallet: 'Another',
      }),
    /already exists/,
  );
  assert.throws(
    () => core('rename', { accounts, group: 'Main', newGroup: 'Travel' }),
    /already exists/,
  );
  const renamed = core('rename', { accounts, group: 'Main', newGroup: 'Savings' });
  assert.deepEqual(
    renamed.map((r) => r.group),
    ['Savings', 'Savings', 'Savings', 'Travel'],
  );
  assert.deepEqual(renamed[0].balance, saved[0].balance);
  assert.throws(() => core('remove', { accounts, index: 10 }), /Unknown account/);
  assert.deepEqual(core('remove', { accounts: renamed, index: 1 }), renamed.slice(2));
});

test('full amounts contribute before rounding and exact zero differs from missing', () => {
  const small = {
    ...item,
    balance: { units: '40000000000', time: now },
    price: { units: '100000000000000000', time: now },
  };
  const accounts = [
    small,
    { ...small, network: 'eth' },
    { ...small, network: 'arb' },
    { ...item, network: 'op' },
  ];
  const p = core('portfolio', { accounts });
  assert.equal(p.rows[0].compact, '<0.0001');
  assert.equal(p.rows[0].value, '<$0.01');
  assert.equal(p.priced, 3);
  assert.equal(p.total, '$0.01');
  assert.equal(p.rows[3].value, null);
});

test('two shared wordmarks use the active theme with transparent flame cutouts', () => {
  assert.ok(!html.includes('--full-name:') && !html.includes('--signature:'));
  const mark = readFileSync(new URL('../../brand/svg/mark.svg', import.meta.url), 'utf8');
  const flamePaths = mark.split('</defs>')[1].split('</svg>')[0];
  for (const name of ['signature', 'full-name']) {
    const template = readFileSync(new URL(`../../brand/svg/${name}-dark.svg`, import.meta.url), 'utf8');
    const symbol = sprite.split(`<symbol id="mnyala-${name}"`)[1].split('</symbol>')[0];
    assert.ok(symbol.includes(template.match(/viewBox="[^"]+"/)[0]));
    assert.ok(symbol.includes(flamePaths.replaceAll('#fire', '#wordmark-fire')));
    assert.ok(!symbol.includes('fill="#'));
    const lettering = sprite.match(/<path id="brand-type" (d="[^"]+")/)[1];
    const expanded = symbol.replace(/<use href="#brand-type" (transform="[^"]+")\/>/, `<path $1 ${lettering}/>`);
    assert.deepEqual(expanded.match(/<path [^>]+>/g), template.match(/<path [^>]+>/g)
      .map((path) => path.replace('#fire', '#wordmark-fire')));
  }
  for (const { id } of themes) {
    const palette = themeCss.split(`[data-theme=${id}]{`)[1].split('}')[0];
    for (const mode of ['dark', 'light']) {
      assert.deepEqual(savedTheme(id + ':' + mode), { id, mode });
      const color = (role) => {
        const pair = palette.split(`--${role}:light-dark(`)[1].split(')')[0].split(',');
        const hex = pair[mode === 'light' ? 0 : 1];
        return hex.length === 4 ? hex.replace(/[a-f0-9]/g, '$&$&') : hex;
      };
      const logo = readFileSync(new URL(`../../brand/wordmarks/full-name-${id}-${mode}.svg`, import.meta.url), 'utf8');
      const icon = readFileSync(new URL(`../../brand/svg/variant-${id}-${mode}.svg`, import.meta.url), 'utf8');
      for (const asset of [logo, icon]) {
        assert.ok(asset.includes(flamePaths), `${id} ${mode}`);
        assert.ok(!asset.includes('class="monogram"'), `${id} ${mode}`);
        assert.deepEqual([...asset.matchAll(/stop-color="([^"]+)"/g)].map((m) => m[1]),
          ['flame-base', 'flame-mid', 'flame-tip'].map(color));
      }
      assert.ok(logo.includes(`<g fill="${color('ink')}"`));
    }
  }
});

test('legacy themes keep brightness and invalid preferences use Mnyala Dark', () => {
  for (const key of ['light', 'paper']) {
    assert.deepEqual(savedTheme(key), { id: 'mnyala', mode: 'light' });
  }
  assert.equal(themes.find(({ id }) => id === 'okx').name, 'OKX Wallet');
  assert.deepEqual(savedTheme('lagoon'), { id: 'hyperliquid', mode: 'dark' });
  assert.deepEqual(savedTheme('midnight'), { id: 'phantom', mode: 'dark' });
  for (const key of ['dark', 'ember', null, 'unknown', 'okx:invalid', 'unknown:light']) {
    assert.deepEqual(savedTheme(key), { id: 'mnyala', mode: 'dark' });
  }
});

test('the local sprite covers every registered network without external references', () => {
  const logos = [...sprite.matchAll(/<symbol id="network-([^"]+)"[^>]*>([\s\S]*?)<\/symbol>/g)];
  assert.deepEqual(logos.map((m) => m[1]).sort(), networks.map((n) => n.slug).sort());
  const ids = [...sprite.matchAll(/\bid="([^"]+)"/g)].map((m) => m[1]);
  assert.equal(new Set(ids).size, ids.length);
  for (const [, slug, body] of logos) {
    assert.match(body, /<path /, slug);
    assert.doesNotMatch(body, /<(?!(?:path|circle|g|defs|linearGradient|stop)\b|\/)|href=|\son\w+=|url\((?!#)/i, slug);
    for (const [, id] of body.matchAll(/url\(#([^)]+)\)/g)) assert.ok(ids.includes(id), slug);
  }
  assert.match(asset('licenses.txt').toString(), /@web3icons\/core/);
});

test('all interface icons are bundled locally without the catalog artwork', () => {
  const symbols = [...sprite.matchAll(/<symbol id="mnyala-([a-z-]+)"/g)].map((m) => m[1]);
  const names = new Set(symbols);
  assert.equal(symbols.length, names.size);
  assert.ok(names.size >= 24);
  assert.ok(!sprite.includes('Interface icons · 24 px'));
  const app = readFileSync(new URL('./src/App.svelte', import.meta.url), 'utf8');
  for (const [, name] of app.matchAll(/<Icon\s+name="([^"]+)"/g)) assert.ok(names.has(name), name);
  for (const name of ['eye', 'hidden', 'check', 'palette', 'import', 'eye-plus', 'lock', 'key']) assert.ok(names.has(name));
});

test('migrate, edit, reopen and delete only empty wallets and groups', () => {
  let data = core('profile', { accounts: [item] });
  const edit = (action, fields) => (data = core('profile', { ...data, action, ...fields }));
  assert.equal(data.menu.wallet, 'Watch Only');
  assert.throws(() => edit('delete', { target: 'wallet' }), /accounts/);
  edit('rename', { target: 'wallet', name: 'Home' });
  assert.equal(data.accounts[0].wallet, 'Home');
  edit('create', { group: 'Main', wallet: 'Other' });
  assert.throws(() => edit('rename', { target: 'wallet', name: 'Home' }), /duplicate/);
  edit('up', { target: 'wallet' });
  edit('group', { group: 'Empty' });
  edit('up', { target: 'group' });
  data = core('profile', JSON.parse(JSON.stringify(data)));
  assert.equal(data.menu.group, 'Empty');
  assert.deepEqual(data.menu.groups[1].wallets, ['Other', 'Home']);
  edit('delete', { target: 'group' });
  assert.equal(data.menu.wallet, 'Other');
  edit('delete', { target: 'wallet' });
  assert.equal(data.menu.wallet, 'Home');
  assert.throws(() => edit('delete', { target: 'group' }), /wallets/);
  assert.throws(() => edit('select', { group: 'Main', wallet: 'Missing' }));
});

test('management edits the named row without switching the active wallet', () => {
  const seedId = 'ab'.repeat(16);
  let data = core('profile', { accounts: [
    { ...item, group: 'Home', wallet: 'Main' },
    { ...item, group: 'Travel', wallet: 'Main' },
  ] });
  const apply = (action, fields) => (data = core('profile', { ...data, action, ...fields }));
  apply('create', { group: 'Travel', wallet: 'Extra' });
  apply('create', { group: 'Travel', wallet: 'Seed', seedId });
  apply('select', { group: 'Home', wallet: 'Main' });
  const subject = { group: 'Travel', wallet: 'Seed' };
  const edit = (action, target, fields) => apply(action, { target, subject, ...fields });
  edit('move', 'wallet', { to: 0 });
  edit('move', 'group', { to: 0 });
  assert.deepEqual(data.menu.groups[0].wallets, ['Seed', 'Main', 'Extra']);
  for (const to of [-1, 3, 1.5]) assert.throws(() => edit('move', 'wallet', { to }));
  assert.throws(() => edit('move', 'group', { to: 0, subject: { group: 'Missing' } }));
  assert.throws(() => edit('rename', 'wallet', { name: 'Main' }), /duplicate/);
  assert.throws(() => edit('delete', 'wallet'), /Unlock/);
  assert.throws(() => edit('delete', 'group'), /wallets/);
  edit('rename', 'group', { name: 'Trips' });
  subject.group = 'Trips';
  edit('rename', 'wallet', { name: 'Vault' });
  subject.wallet = 'Vault';
  assert.deepEqual(data.menu.seeds, [{ ...subject, id: seedId }]);
  edit('delete', 'wallet', { removeSeed: seedId });
  assert.deepEqual(data.menu.seeds, []);
  subject.wallet = 'Main';
  assert.throws(() => edit('delete', 'wallet'), /accounts/);
  edit('rename', 'wallet', { name: 'Away' });
  assert.deepEqual(data.accounts.map(({ group, wallet }) => [group, wallet]),
    [['Home', 'Main'], ['Trips', 'Away']]);
  assert.equal(data.menu.group, 'Home');
  assert.equal(data.menu.wallet, 'Main');
  assert.deepEqual(core('profile', data), data);
});

test('moving wallets preserves cached accounts, vault links and the active selection', () => {
  const id = 'cd'.repeat(16);
  const group = 'Main', wallet = 'Savings';
  const accounts = ['base', 'eth'].map((network) => ({
    ...item, network, group, wallet, balance: { units: '123', time: now },
  }));
  accounts.push({ ...item, group: 'Travel', wallet: 'Other' });
  let data = core('profile', {
    accounts, menu: {
      group, wallet, seeds: [{ group, wallet, id }],
      groups: [
        { name: group, wallets: [wallet] },
        { name: 'Travel', wallets: ['Other'] },
        { name: 'Work', wallets: [wallet] },
      ],
    },
  });
  const move = (source, destination, to) => core('profile', {
    ...data, action: 'move', target: 'wallet', subject: { group: source, wallet }, destination, to,
  });
  assert.throws(() => move(group, 'Work', 0), /already has/);
  assert.throws(() => move(group, 'Missing', 0), /Unknown group/);
  assert.throws(() => move(group, 'Travel', 2), /Invalid position/);
  data = move(group, 'Travel', 0);
  assert.deepEqual(data.menu.groups[0].wallets, []);
  assert.deepEqual(data.menu.groups[1].wallets, [wallet, 'Other']);
  assert.deepEqual(data.menu.seeds, [{ group: 'Travel', wallet, id }]);
  assert.deepEqual(data.accounts, accounts.map((a) => ({ ...a, group: 'Travel' })));
  assert.equal(data.menu.group, 'Travel');
  assert.equal(data.menu.wallet, wallet);
  data = move('Work', group, 0);
  assert.equal(data.menu.group, 'Travel');
  assert.equal(data.menu.wallet, wallet);
  data = core('profile', { ...data, action: 'select', group: 'Work', wallet: '' });
  data = move(group, 'Work', 0);
  assert.equal(data.menu.wallet, wallet);
  assert.deepEqual(core('profile', JSON.parse(JSON.stringify(data))), data);
});

test('wallet summary, grouped sorting, selection and separate NEAR removal', () => {
  const entry = (network, address, n, decimals = 18) => ({
    network,
    address,
    group: 'Main',
    wallet: 'A',
    balance: { units: n + '0'.repeat(decimals), time: now },
    price: {
      units: '2000000000000',
      time: now,
      previous: { units: '1000000000000', time: now - 86400 },
    },
  });
  const accounts = [
    { ...entry('base', address, 2), selected: true },
    entry('near', 'one.near', 4, 24),
    entry('eth', address, 3),
    entry('near', 'two.near', 2, 24),
    { ...entry('arb', address, 7), wallet: 'B' },
  ];
  const summary = () => core('portfolio', { accounts, group: 'Main', wallet: 'A' });
  assert.deepEqual(summary().sections, [
    [1, 3],
    [2, 0],
  ]);
  assert.deepEqual(summary().subtotals, ['$12.00', '$10.00']);
  assert.equal(summary().total, '$22.00');
  assert.deepEqual(summary().change, { percent: '+100.00%', usd: '+$11.00' });
  assert.equal(core('profile', { accounts }).accounts[0].selected, true);
  assert.equal(core('remove', { accounts, index: 1 }).length, 4);
  accounts[0].price.previous.time = now;
  assert.equal(summary().change, null);
});

test('24h row changes distinguish flat, sub-cent and unavailable positions', () => {
  const reading = (units, time = now) => ({ units, time });
  const previous = reading('1000000000000', now - 86400);
  const row = (units, balance, point = previous) => core('portfolio', {
    accounts: [{ ...item, balance, price: { ...reading(units), previous: point } }],
  }).rows[0];
  const two = reading('2000000000000000000');
  for (const [units, percent, usd] of [
    ['1006100000000', '+0.61%', '+$0.01'],
    ['750000000000', '-25.00%', '-$0.50'],
    ['1000000000000', '0.00%', '$0.00'],
    ['1000000000001', '+0.00%', '+<$0.01'],
    ['999999999999', '-0.00%', '-<$0.01'],
  ]) {
    const result = row(units, two);
    assert.equal(result.change, percent);
    assert.equal(result.changeUsd, usd);
  }
  assert.equal(row('2000000000000', reading('0')).changeUsd, '$0.00');
  const missing = row('2000000000000', null);
  assert.equal(missing.change, '+100.00%');
  assert.equal(missing.changeUsd, null);
  for (const point of [null, reading('1'), reading('0', now - 86400)]) {
    const result = row('2000000000000', two, point);
    assert.equal(result.change, null);
    assert.equal(result.changeUsd, null);
  }
});

test('bounded refresh preserves cached balances and never reuses stale comparisons', async () => {
  const saved = { units: '123', time: now };
  let active = 0,
    peak = 0;
  const accounts = ['base', 'eth', 'arb'].map((network) => ({ ...item, network, balance: saved }));
  const statuses = [];
  const next = await refreshRows(
    core,
    accounts,
    [0, 1, 2],
    (i, s) => statuses.push(s),
    async ({ url }) => {
      peak = Math.max(peak, ++active);
      await new Promise((resolve) => setTimeout(resolve, 1));
      active--;
      if (!url.includes('coins.llama.fi')) return 0;
      return JSON.stringify({
        coins: {
          'coingecko:ethereum': {
            price: 2,
            timestamp: url.includes('historical') ? now - 86400 : now,
          },
        },
      });
    },
  );
  assert.equal(peak, 4);
  assert.equal(statuses.length, 3);
  assert.equal(statuses[0].balance, 'Failed · Saved');
  assert.deepEqual(next[0].balance, saved);
  assert.equal(next[0].price.previous.time, now - 86400);
  const failed = await refreshRows(
    core,
    next,
    [0],
    () => {},
    async ({ url }) =>
      url.includes('current')
        ? JSON.stringify({ coins: { 'coingecko:ethereum': { price: 3, timestamp: now } } })
        : 0,
  );
  assert.equal(failed[0].price.previous, undefined);
  assert.equal(failed[0].price.units, '3000000000000');
});

test('leaving a wallet stops queued refreshes, retries and progress', async () => {
  const controller = new AbortController();
  const { signal } = controller;
  const pending = [];
  const accounts = ['base', 'eth', 'arb'].map((network) => ({ ...item, network }));
  let progress = 0;
  const request = refreshRows(
    core, accounts, [0, 1, 2], () => progress++,
    (_, received) => new Promise((resolve) => pending.push({ resolve, received })),
    undefined, signal,
  );
  assert.equal(pending.length, 4);
  controller.abort();
  for (const { resolve, received } of pending) {
    assert.equal(received, signal);
    resolve(0);
  }
  await assert.rejects(request, { name: 'AbortError' });
  assert.equal(progress, 0);
  assert.equal(pending.length, 4);
});

test('background readings preserve edits and reject stale account targets', () => {
  const controller = new AbortController();
  const { signal } = controller;
  const price = { units: '2000000000000', time: now };
  const balance = { units: '100', time: now };
  const refreshed = [{ ...item, group: 'Old', wallet: 'Old', selected: false, price, balance }];
  const edited = { ...item, group: 'New', wallet: 'Daily', selected: true };
  const extra = { ...item, network: 'eth' };
  assert.deepEqual(mergeReadings([edited, extra], refreshed, [0], signal),
    [{ ...edited, price, balance }, extra]);
  for (const rows of [[], [extra], [{ ...item, address: '0x' + 'cd'.repeat(20) }]]) {
    assert.throws(() => mergeReadings(rows, refreshed, [0], signal), /Accounts changed/);
  }
  controller.abort();
  assert.throws(() => mergeReadings([edited], refreshed, [0], signal), { name: 'AbortError' });
});

test('explicit NEAR lookup returns only funded names with verified full access', async () => {
  const near = { network: 'near', address: '07'.repeat(32) };
  const result = await lookup(core, 'names', near, async ({ url, body }) => {
    if (url.includes('/public_key/'))
      return JSON.stringify({
        public_key: url.split('/').at(-1),
        account_ids: ['ok.near', 'limited.near', 'zero.near'],
      });
    if (body)
      return rpc({
        nonce: 1,
        permission: body.params.account_id === 'limited.near' ? 'FunctionCall' : 'FullAccess',
      });
    const id = url.split('/').at(-2);
    return JSON.stringify({ account_id: id, state: { balance: id === 'zero.near' ? '0' : '321' } });
  });
  assert.equal(result.incomplete, true);
  assert.deepEqual(
    result.matches.map((m) => m.address),
    ['ok.near'],
  );
  await assert.rejects(lookup(core, 'names', { ...near, address: 'ok.near' }, async () => 0));
});

test('browser build includes custody worker and preserves linked seed wallets', () => {
  assert(html.includes('worker-src blob:'));
  const seedId = 'ab'.repeat(16);
  let state = core('profile', {
    accounts: [],
    action: 'create',
    group: 'Main',
    wallet: 'Test',
    seedId,
  });
  state = core('profile', { ...state, action: 'rename', target: 'group', name: 'New' });
  state = core('profile', { ...state, action: 'rename', target: 'wallet', name: 'Renamed' });
  assert.deepEqual(state.menu.seeds, [{ group: 'New', wallet: 'Renamed', id: seedId }]);
  assert.throws(() => core('profile', { ...state, action: 'delete', target: 'wallet' }), /Unlock/);
  assert.throws(() =>
    core('profile', { ...state, action: 'create', group: 'New', wallet: 'Other', seedId }),
  );
  state = core('profile', { ...state, action: 'delete', target: 'wallet', removeSeed: seedId });
  assert.equal(state.menu.seeds.length, 0);
});

test('IndexedDB upgrades v1 and v2 without recreating existing stores', async () => {
  const { storage } = await import('./src/store.js');
  const original = globalThis.indexedDB;
  const created = [];
  let oldVersion = 1;
  const legacy = { revision: 4, accounts: [item] };
  const db = {
    createObjectStore(name) {
      created.push(name);
    },
    transaction() {
      const tx = {
        objectStore(name) {
          if (name === 'vaults')
            return {
              getAllKeys() {
                const request = { result: [] };
                queueMicrotask(() => {
                  request.onsuccess();
                  tx.oncomplete();
                });
                return request;
              },
            };
          return {
            get(key) {
              assert.equal(key, 'watch');
              const request = { result: structuredClone(legacy) };
              queueMicrotask(() => request.onsuccess());
              return request;
            },
            put(_, key) {
              assert.equal(key, 'write-test');
            },
            delete(key) {
              assert.equal(key, 'write-test');
            },
          };
        },
      };
      return tx;
    },
  };
  globalThis.indexedDB = {
    open(name, version) {
      assert.equal(name, 'mnyawa-watch');
      assert.equal(version, 3);
      const request = { result: db };
      queueMicrotask(() => {
        request.onupgradeneeded({ oldVersion });
        request.onsuccess();
      });
      return request;
    },
  };
  try {
    const read = await storage();
    assert.deepEqual(created, ['vaults', 'avatars']);
    created.length = 0;
    oldVersion = 2;
    await storage();
    assert.deepEqual(created, ['avatars']);
    const profile = core('profile', { accounts: await read() });
    assert.equal(profile.accounts[0].address, item.address);
    assert.deepEqual(profile.menu.seeds, []);
  } finally {
    if (original === undefined) delete globalThis.indexedDB;
    else globalThis.indexedDB = original;
  }
});

test('import scan keeps exact funded balances and distinguishes zero, partial and failed checks', async () => {
  const targets = [
    { ...item, path: 'first' },
    { ...item, path: 'second', address: '0x' + 'cd'.repeat(20) },
    { ...item, network: 'eth' },
    { ...item, network: 'arb' },
  ];
  const results = {};
  await scanBalances(
    core,
    targets,
    new AbortController().signal,
    (network, state) => (results[network] = state),
    async ({ url, body }) => {
      if (url.includes('base')) {
        if (body.method === 'eth_chainId') return rpc('0x2105');
        return body.params[0] === address ? rpc('0x14d1120d7b160001') : 0;
      }
      return rpc(body.method === 'eth_chainId' ? '0x1' : '0x0');
    },
  );
  assert.equal(results.base.state, 'Funded, partial');
  assert.equal(results.eth.state, 'Zero');
  assert.equal(results.arb.state, 'Unknown');
  const saved = newAccounts(core, results.base.funded, [], 'Main', 'Imported');
  assert.equal(saved[0].balance.units, '1500000000000000001');
  assert.equal(saved[0].path, 'first');
  assert.equal(newAccounts(core, results.base.funded, saved, 'Main', 'Other').length, 0);
  const requests = [];
  const priced = await refreshRows(
    core,
    [saved[0], { ...saved[0], network: 'eth' }],
    [0, 1],
    () => {},
    async ({ url }) => {
      requests.push(url);
      return JSON.stringify({
        coins: {
          'coingecko:ethereum': {
            price: 12,
            timestamp: now - (url.includes('historical') ? 86400 : 0),
          },
        },
      });
    },
    (n) => networks.find((row) => row.slug === n).market,
  );
  assert.equal(requests.length, 2);
  assert(requests.every((url) => url.includes('coins.llama.fi') && !url.includes(address)));
  assert(priced[0].price && priced[0].price === priced[1].price);
  assert.equal(priced[0].balance.units, saved[0].balance.units);
});

test('cancelling an import scan stops queued paths and backup requests', async () => {
  const controller = new AbortController();
  let calls = 0;
  await assert.rejects(
    scanBalances(
      core,
      [item, item],
      controller.signal,
      () => {},
      async (_, signal) => {
        calls++;
        controller.abort();
        signal.throwIfAborted();
      },
    ),
    { name: 'AbortError' },
  );
  assert.equal(calls, 1);
});

test('avatar references follow inactive wallets independently of account and vault data', () => {
  const id = 'ab'.repeat(16), seedId = 'cd'.repeat(16);
  let state = core('profile', { accounts: [item] });
  const apply = (action, fields) => {
    state = core('profile', { ...state, action, ...fields });
  };
  const wallet = 'Travel';
  apply('create', { group: 'Work', wallet, seedId });
  apply('select', { group: 'Main', wallet: 'Watch Only' });
  assert.throws(() => apply('avatar', { group: 'Work', wallet, avatarId: 'invalid' }));
  assert.throws(() => apply('avatar', { group: 'Work', wallet: 'Missing', avatarId: id }));
  const accounts = state.accounts;
  apply('avatar', { group: 'Work', wallet, avatarId: id });
  assert.equal(state.menu.group, 'Main');
  assert.throws(() => apply('avatar', { group: 'Main', wallet: 'Watch Only', avatarId: id }));
  apply('rename', { target: 'group', subject: { group: 'Work' }, name: 'Away' });
  apply('rename', { target: 'wallet', subject: { group: 'Away', wallet }, name: 'Daily' });
  apply('move', { target: 'wallet', subject: { group: 'Away', wallet: 'Daily' }, destination: 'Main', to: 0 });
  const subject = { group: 'Main', wallet: 'Daily' };
  assert.deepEqual(state.menu.avatars, [{ ...subject, id }]);
  assert.deepEqual(state.menu.seeds, [{ ...subject, id: seedId }]);
  assert.deepEqual(state.accounts, accounts);
  assert.equal(state.menu.wallet, 'Watch Only');
  apply('avatar', { ...subject, avatarId: null });
  assert.equal(state.menu.avatars, undefined);
  assert.deepEqual(state.menu.seeds, [{ ...subject, id: seedId }]);
  apply('avatar', { ...subject, avatarId: id });
  assert.throws(() => apply('delete', { target: 'wallet', subject }));
  apply('delete', { target: 'wallet', subject, removeSeed: seedId });
  assert.equal(state.menu.avatars, undefined);
});
