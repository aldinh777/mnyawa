import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';
import test from 'node:test';
import { bridge } from './src/bridge.js';
import { backupPositions } from './src/seed.js';
import { recordId } from './src/store.js';

const code = readFileSync(new URL('./src/seed-worker.js', import.meta.url), 'utf8');
const bytes = readFileSync(new URL('./dist/vault.wasm', import.meta.url));
const module = new WebAssembly.Module(bytes);
const html = readFileSync(new URL('./dist/index.html', import.meta.url), 'utf8');
const core = bridge(readFileSync(new URL('./dist/core.wasm', import.meta.url)));
const worker = new vm.Script(code);
const password = new Uint8Array(16).fill(120);
const empty = new Uint8Array();
function invoke(
  op,
  { record = empty, phrase = empty, pass = password, options = {}, fixture = false } = {},
) {
  let reply;
  const self = {
    postMessage(data) {
      reply = data;
    },
    close() {},
  };
  const rng = fixture
    ? {
        getRandomValues(array) {
          array.fill(0);
        },
      }
    : crypto;
  worker.runInNewContext({ self, crypto: rng, WebAssembly, TextEncoder, Uint8Array });
  self.onmessage({
    data: { module, op, record: record.slice(), phrase: phrase.slice(), pass: pass.slice(), options },
  });
  if (!reply?.ok) throw new Error('Vault operation rejected');
  return reply.bytes;
}
test('the vault provides its public English dictionary without credentials', () => {
  const list = new TextDecoder().decode(invoke(8, { pass: empty })).split(' ');
  assert.equal(list.length, 2048);
  assert.equal(new Set(list).size, 2048);
  assert.ok(list.every((word) => /^[a-z]{1,8}$/.test(word)));
});

test('experimental worker requires valid recovery words, password and authenticated envelope', () => {
  assert(html.includes('worker-src blob:'));
  const out = invoke(1);
  const record = out.slice(0, 90),
    phrase = out.slice(90);
  assert(phrase.filter((v) => v === 32).length === 11);
  const options = backupPositions();
  assert.equal(options.length, 3);
  assert.equal(new Set(options).size, 3);
  assert.ok(options.every((n) => Number.isInteger(n) && n >= 1 && n <= 12));
  const words = new TextDecoder().decode(phrase).split(' ');
  const answers = options.map((n) => words[n - 1]);
  const encode = (values) => new TextEncoder().encode(values.join(' '));
  const check = { record, options, phrase: encode(answers) };
  invoke(3, check);
  const different = words.find((word) => word !== answers[1]);
  assert.throws(() => invoke(3, { ...check, phrase: encode([answers[0], different, answers[2]]) }));
  assert.throws(() => invoke(3, { ...check, phrase }));
  assert.throws(() => invoke(3, { ...check, phrase: encode(answers.slice(1)) }));
  assert.throws(() => invoke(3, { ...check, pass: empty }));
  for (const invalid of [[1, 1, 2], [0, 1, 2], [1, 2, 13], [1, 2]]) {
    assert.throws(() => invoke(3, { ...check, options: invalid }));
  }
  const reply = invoke(2, { phrase, record });
  const imported = reply.slice(0, 90);
  const targets = JSON.parse(new TextDecoder().decode(reply.subarray(90)));
  assert.equal(targets.length, 51);
  assert.equal(new Set(targets.map((t) => t.network)).size, 30);
  for (const target of targets) {
    assert(target.path && target.network !== 'xmr');
    assert(core('review', { ...target, accounts: [] }).address === target.address);
  }
  assert(recordId(record) !== recordId(imported));
  assert(invoke(4, { record: imported }).every((v, i) => v === phrase[i]));
  assert.throws(() => invoke(2, { phrase: password }));
  const wrong = new Uint8Array(16).fill(121);
  for (const op of [1, 2, 4, 5, 6]) {
    assert.throws(() =>
      invoke(op, { record, phrase, pass: wrong, options: { network: 'eth', saved: [] } }),
    );
  }
  const corrupted = record.slice();
  corrupted[30] ^= 1;
  assert.throws(() => invoke(4, { record: corrupted }));
  assert.throws(() => recordId(record.slice(1)));
  invoke(5, { record });
});
test('all receiving networks validate offline, including native contract fixtures', () => {
  const record = invoke(1, { fixture: true }).slice(0, 90);
  const decode = (b) => JSON.parse(new TextDecoder().decode(b));
  for (const { slug: network, watch } of core('networks')) {
    if (!watch) continue;
    const contracts = decode(invoke(7, { options: { network } }));
    if (contracts.length)
      assert.throws(() => invoke(6, { record, options: { network, saved: [] } }));
    for (const contract of contracts.length ? contracts : [null]) {
      const { address, path } = decode(
        invoke(6, { record, options: { network, contract, saved: [] } }),
      );
      assert(path.length > 0);
      core('review', { network, address, accounts: [] });
      assert.ok(core('receiveQr', { network, address, path }).path.length);
      const [row] = core('portfolio', { accounts: [{ network, address, path }] }).rows;
      assert.equal(row.contract ?? null, contract);
      assert.equal(row.derivationPath, contract ? path.slice(0, -contract.length - 1) : path);
      if (contract === 'V4R1') {
        assert(address === 'UQBv0OqRtJetBqB732sLfG92scgVZDOPk0C4OHVPTYcqUe1G');
        const next = decode(
          invoke(6, { record, options: { network, contract, saved: [address] } }),
        );
        assert(next.address === 'UQDgS9CKjnQbtEi8Xop7mGmUa4nuQN-amnAwWJzd62uAEmty');
      }
    }
  }
});

// The public genesis block in the same binary envelope used by the Rust adapter.
const genesis = '418015bb9ae982a1975da7d79277c2705727a56894ba0fb246adaabb1f4632e3';
function genesisBatch() {
  const block = Buffer.from('010000' + '00'.repeat(32) + '10270000' +
    '013c01ff0001ffffffffffff03029b2e4c0281c0b02e7c53291a94d1d0cbff8883f8024f5142ee494ffbbd08807121017767aafcde9be00dcfd098715ebcf7f410daebc582fda69d24a28e9d0bc890d100', 'hex');
  const size = Buffer.alloc(2);
  size.writeUInt16LE(4 * block.length + 1);
  return Buffer.concat([
    Buffer.from('01110101010102010110', 'hex'),
    Buffer.from('\x06status\x0a\x08OK\x0ecurrent_height\x05'), Buffer.from([1]), Buffer.alloc(7),
    Buffer.from('\x0cstart_height\x05'), Buffer.alloc(8),
    Buffer.from('\x06blocks\x8c\x04\x04\x05block\x0a', 'latin1'), size, block,
  ]);
}

test('Monero worker requires unlock, keeps local checkpoints and verifies the tip before publishing', async () => {
  const record = invoke(1, { fixture: true }).slice(0, 90);
  const id = recordId(record);
  const node = core('networks').find((n) => n.slug === 'xmr').scanNode;
  assert.equal(node, 'https://xmr-node.cakewallet.com:18081');
  assert.ok(html.includes(node));
  const info = { status: 'OK', height: 1, mainnet: true, synchronized: true, top_block_hash: genesis };
  async function scan({ checkpoint, pass = password, pause, fail, address, restore = 0 } = {}) {
    const events = [], calls = [];
    const self = {
      close() {},
      postMessage(data) {
        events.push(data);
        if (pause && data.type === 'progress') self.onmessage({ data: 'pause' });
        if (data.type === 'checkpoint') queueMicrotask(() => self.onmessage({ data: 'saved' }));
      },
    };
    const fetch = async (url, opts) => {
      calls.push(url);
      assert.equal(opts.credentials, 'omit');
      assert.equal(opts.redirect, 'error');
      assert.equal(opts.referrerPolicy, 'no-referrer');
      if (url === node + '/get_info') {
        assert.equal(opts.body, '{}');
        if (fail === 'tip' && calls.length > 1) return new Response('', { status: 503 });
        return Response.json(info);
      }
      assert.equal(url, node + '/getblocks.bin');
      const expected = Buffer.concat([
        Buffer.from('01110101010102010110', 'hex'), Buffer.from('\x09block_ids\x0a\x80', 'latin1'),
        Buffer.from(genesis, 'hex'), Buffer.from('\x0cstart_height\x05'), Buffer.alloc(8),
        Buffer.from('\x05prune\x0b\x00\x0fmax_block_count\x05\x01'), Buffer.alloc(7),
      ]);
      assert.ok(expected.equals(opts.body));
      return new Response(fail === 'binary' ? new Uint8Array(8) : genesisBatch());
    };
    worker.runInNewContext({ self, crypto, WebAssembly, TextEncoder, TextDecoder, Uint8Array,
      setTimeout, clearTimeout, performance, AbortController, fetch });
    await self.onmessage({ data: { module, op: 9, record: record.slice(), pass: pass.slice(),
      checkpoint: checkpoint?.slice(), options: { address, restore: checkpoint ? null : restore } } });
    return { calls, last: events.at(-1), saves: events.filter((e) => e.type === 'checkpoint') };
  }
  const wrong = await scan({ pass: password.map(() => 121) });
  assert.equal(wrong.last.type, 'error');
  assert.equal(wrong.calls.length, 0);
  const paused = await scan({ pause: true });
  assert.equal(paused.last.type, 'paused');
  assert.equal(paused.calls.length, 1);
  const { bytes: checkpoint, address, path, balance } = paused.saves[0];
  assert.equal(balance, null);
  assert.equal(path, "m/44'/128'/0'/0/0");
  assert.equal(address.length, 95);
  const tampered = checkpoint.slice();
  tampered[25] ^= 1;
  const rejected = await scan({ address, checkpoint: tampered });
  assert.equal(rejected.last.type, 'error');
  assert.equal(rejected.calls.length, 0);
  const bad = await scan({ address, checkpoint, fail: 'binary' });
  assert.equal(bad.last.type, 'error');
  assert.equal(bad.saves.length, 0);
  const partial = await scan({ address, checkpoint, fail: 'tip' });
  assert.equal(partial.last.type, 'error');
  assert.equal(partial.saves[0]?.next, 1);
  assert.equal(partial.saves[0].balance, null);
  const resumed = await scan({ address, checkpoint: partial.saves[0].bytes });
  assert.equal(resumed.last.type, 'complete');
  assert.equal(resumed.calls.length, 1);
  assert.equal(resumed.saves[0].balance, '0');
  assert.ok(!Buffer.from(resumed.saves[0].bytes).equals(partial.saves[0].bytes));
  const restarted = await scan({ address, restore: 0 });
  assert.equal(restarted.last.type, 'complete');
  assert.equal(restarted.calls.length, 3);
  const account = { network: 'xmr', group: 'Main', wallet: 'Fixture', scanId: id, address, path };
  const menu = core('profile', { accounts: [], action: 'create', group: 'Main', wallet: 'Fixture', seedId: id }).menu;
  const profile = core('profile', { menu, accounts: [account] });
  assert.equal(core('portfolio', profile).rows[0].balance, null);
  assert.ok(core('receiveQr', account).path.length);
  assert.throws(() => core('receiveQr', { ...account, path: '' }));
  assert.throws(() => core('review', { ...account, accounts: [] }));
  assert.throws(() => core('profile', { accounts: [account] }));
  assert.throws(() => core('profile', { menu, accounts: [account, account] }));
  assert.throws(() => core('profile', { menu, accounts: [{ ...account, address: 'x'.repeat(95) }] }));
});
