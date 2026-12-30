import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import test from 'node:test';
import assert from 'node:assert/strict';
import { savedTheme, themes } from './src/themes.js';
import { bridge, lookup, refreshRows } from './src/bridge.js';
import { scanBalances, newAccounts } from './src/scan.js';

const html = readFileSync(new URL('./dist/index.html', import.meta.url), 'utf8');
const wasm = Buffer.from(html.match(/id="wasm">([^<]+)/)[1], 'base64');
const core = bridge(wasm);
const networks = core('networks');
const address = '0x' + 'ab'.repeat(20);
const item = { network: 'base', address };
const rpc = (result) => JSON.stringify({ jsonrpc: '2.0', id: 1, result });
const now = Math.floor(Date.now() / 1000);

test('bundled script matches the policy and the module loads offline', () => {
  const script = html.match(/<script>([\s\S]*?)<\/script>/)[1];
  assert.ok(html.includes('sha256-' + createHash('sha256').update(script).digest('base64')));
  assert.equal(networks.length, 31);
  assert.equal(networks.filter((n) => n.watch).length, 30);
  assert.equal(networks.find((n) => !n.watch).slug, 'xmr');
  assert.equal(core('portfolio', { accounts: [] }).total, null);
  assert.ok(!html.includes('MARK_URI'));
});

test('Dosis is the only bundled interface font', () => {
  assert.ok(html.includes('font-src data:'));
  assert.ok(html.includes('--mnyala-sans: "Dosis"'));
  assert.ok(html.includes('@font-face{font-family:"Dosis"'));
  assert.equal(html.match(/data:font\/woff2;base64,d09GMg/g)?.length, 1);
  assert.ok(!html.includes('mnyawa-font'));
});

test('seed setup does not request browser storage persistence', () => {
  assert.doesNotMatch(html, /navigator\.storage\??\.persist/);
  assert.ok(!html.includes('isSecureContext'));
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

test('all theme pairs are bundled and keep their mode', () => {
  for (const { id } of themes) {
    for (const mode of ['dark', 'light']) {
      assert.deepEqual(savedTheme(id + ':' + mode), { id, mode });
      const file = new URL(`../../brand/wordmarks/full-name-${id}-${mode}.svg`, import.meta.url);
      const selector = `[data-theme="${id}"][data-mode="${mode}"]`;
      const logo = readFileSync(file, 'utf8');
      const prefix = `${selector}{--full-name:url("data:image/svg+xml;base64,${Buffer.from(logo).toString('base64')}");--signature:url("data:image/svg+xml;base64,`;
      assert.ok(html.includes(prefix));
      const compact = Buffer.from(html.split(prefix)[1].split('"')[0], 'base64').toString();
      assert.ok(compact.includes('viewBox="0 0 450 105"'));
      assert.deepEqual(compact.match(/stop-color="[^"]+"/g), logo.match(/stop-color="[^"]+"/g));
      assert.equal(compact.match(/<g fill="[^"]+"/)[0], logo.match(/<g fill="[^"]+"/)[0]);
    }
    assert.ok(html.includes('[data-theme="' + id + '"]'));
  }
});

test('legacy themes keep brightness and invalid preferences use Mnyala Dark', () => {
  for (const key of ['light', 'paper']) {
    assert.deepEqual(savedTheme(key), { id: 'mnyala', mode: 'light' });
  }
  assert.deepEqual(savedTheme('lagoon'), { id: 'hyperliquid', mode: 'dark' });
  assert.deepEqual(savedTheme('midnight'), { id: 'phantom', mode: 'dark' });
  for (const key of ['dark', 'ember', null, 'unknown', 'okx:invalid', 'unknown:light']) {
    assert.deepEqual(savedTheme(key), { id: 'mnyala', mode: 'dark' });
  }
});

test('all interface icons are bundled locally without the catalog artwork', () => {
  const symbols = [...html.matchAll(/<symbol id="mnyala-([a-z-]+)"/g)].map((m) => m[1]);
  const names = new Set(symbols);
  assert.equal(symbols.length, names.size);
  assert.ok(names.size >= 24);
  assert.ok(!html.includes('Interface icons · 24 px'));
  const app = readFileSync(new URL('./src/App.svelte', import.meta.url), 'utf8');
  for (const [, name] of app.matchAll(/<Icon\s+name="([^"]+)"/g)) assert.ok(names.has(name), name);
  for (const name of ['eye', 'hidden', 'check', 'palette']) assert.ok(names.has(name));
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

test('IndexedDB v1 upgrade adds only the vault store and keeps existing public data', async () => {
  const { storage } = await import('./src/store.js');
  const original = globalThis.indexedDB;
  const created = [];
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
      assert.equal(version, 2);
      const request = { result: db };
      queueMicrotask(() => {
        request.onupgradeneeded({ oldVersion: 1 });
        request.onsuccess();
      });
      return request;
    },
  };
  try {
    const read = await storage();
    assert.deepEqual(created, ['vaults']);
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
