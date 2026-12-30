import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';
import test from 'node:test';
import { bridge } from './src/bridge.js';
import { backupPositions } from './src/seed.js';
import { recordId } from './src/store.js';

const code = readFileSync(new URL('./src/seed-worker.js', import.meta.url), 'utf8');
const bytes = readFileSync(
  new URL('../../target/wasm32-unknown-unknown/release/mnyawa_browser_vault.wasm', import.meta.url),
);
const html = readFileSync(new URL('./dist/index.html', import.meta.url), 'utf8');
const core = bridge(Buffer.from(html.match(/id="wasm">([^<]+)/)[1], 'base64'));
const worker = new vm.Script(code.replace('VAULT_WASM', bytes.toString('base64')));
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
  worker.runInNewContext({ self, crypto: rng, WebAssembly, TextEncoder, atob, Uint8Array });
  self.onmessage({
    data: { op, record: record.slice(), phrase: phrase.slice(), pass: pass.slice(), options },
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
  assert(html.includes(bytes.toString('base64')));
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
