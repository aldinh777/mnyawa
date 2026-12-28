import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import test from 'node:test';
import assert from 'node:assert/strict';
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
  assert.deepEqual(account, item);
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
  assert.equal(p.total, '18.75');
  assert.equal(p.priced, 1);
  assert.equal(p.rows[0].balance, '1.500000000000000001');
  assert.equal(p.rows[1].balance, null);
  assert.equal(
    core('portfolio', { accounts: [{ ...item, price, balance: { units: '0', time: now } }] }).total,
    '0.00',
  );
});

test('bitcoin fallback and Monero price only', async () => {
  const btc = { network: 'btc', address: '1111111111111111111114oLvT2' };
  const balance = await lookup(core, 'balance', btc, async ({ url }) => {
    if (url.startsWith('https://mempool.space/')) return 429;
    assert.equal(url, 'https://blockstream.info/api/address/' + btc.address);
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
