import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import test from 'node:test';
import assert from 'node:assert/strict';
import { savedTheme, themes } from './src/themes.js';
import { bridge, lookup } from './src/bridge.js';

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

test('theme preferences preserve light and dark choices and reject unknown names', () => {
  for (const { id } of themes) {
    assert.equal(savedTheme(id), id);
    assert.ok(html.includes('[data-theme="' + id + '"]'));
  }
  assert.equal(savedTheme('light'), 'paper');
  assert.equal(savedTheme('dark'), 'ember');
  assert.equal(savedTheme(null), 'paper');
  assert.equal(savedTheme('unknown'), 'paper');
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
