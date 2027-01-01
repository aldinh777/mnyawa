// This module runs once in a dedicated worker. The caller terminates it on cancellation.
self.onmessage = ({ data }) => {
  const { module, op, pass, phrase, record, options } = data;
  try {
    // Unused wasm-bindgen descriptors from the Starknet dependency must never run.
    const imports = {};
    for (const entry of WebAssembly.Module.imports(module)) {
      if (
        !['__wbindgen_placeholder__', '__wbindgen_externref_xform__'].includes(entry.module) ||
        !/^__w(bindgen_describe|bg___wbindgen_throw_|bindgen_externref_table_)/.test(entry.name)
      )
        throw Error();
      (imports[entry.module] ??= {})[entry.name] = () => {
        throw Error();
      };
    }
    const wasm = new WebAssembly.Instance(module, imports).exports;
    if (op === 9) return scanMonero(wasm, data).finally(() => self.close());
    const random = new Uint8Array(56);
    if (op === 1 || op === 2) crypto.getRandomValues(random);
    const fields = [
      pass,
      phrase,
      record,
      random,
      new TextEncoder().encode(JSON.stringify(options)),
    ];
    for (const [slot, bytes] of fields.entries()) {
      if (!(bytes instanceof Uint8Array) || bytes.length > [128, 512, 90, 56, 1048576][slot])
        throw Error();
      const ptr = wasm.field(slot, bytes.length);
      new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes);
      bytes.fill(0);
    }
    const length = wasm.execute(op);
    const view = new Uint8Array(wasm.memory.buffer, wasm.result(), Math.abs(length));
    const bytes = view.slice();
    view.fill(0);
    self.postMessage({ ok: length >= 0, bytes }, [bytes.buffer]);
  } catch {
    self.postMessage({
      ok: false,
      bytes: new TextEncoder().encode(
        'Vault unavailable. Check browser support and input lengths.',
      ),
    });
  }
  self.close();
};

// Each scan has its own worker and WASM instance. Only public block ranges leave it.
async function scanMonero(wasm, { pass, record, checkpoint, options }) {
  const decoder = new TextDecoder();
  let paused = false, controller, acknowledge;
  self.onmessage = ({ data }) => {
    if (data === 'pause') {
      paused = true;
      controller?.abort();
    } else if (data === 'saved') acknowledge?.();
  };

  function field(slot, bytes) {
    const ptr = wasm.field(slot, bytes.length);
    new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes);
    bytes.fill(0);
  }
  function call(op, bytes) {
    if (bytes) field(4, bytes);
    const length = wasm.execute(op);
    const view = new Uint8Array(wasm.memory.buffer, wasm.result(), Math.abs(length));
    try {
      if (length < 0) throw new Error(decoder.decode(view));
      return op === 11 || op === 14 ? view.slice() : JSON.parse(decoder.decode(view));
    } finally {
      view.fill(0);
    }
  }

  let account, progress, dirty = 0, scanned = 0, started, lastUpdate = 0;
  function report() {
    lastUpdate = performance.now();
    self.postMessage({ type: 'progress', next: progress.next, height: progress.height,
      rate: scanned * 1000 / Math.max(1, lastUpdate - started) });
  }
  async function save() {
    field(3, crypto.getRandomValues(new Uint8Array(24)));
    const bytes = call(14);
    const saved = new Promise((resolve) => { acknowledge = resolve; });
    self.postMessage({ type: 'checkpoint', bytes, address: account.address, path: account.path,
      next: progress.next, balance: progress.balance }, [bytes.buffer]);
    await saved;
    acknowledge = undefined;
    dirty = 0;
  }

  const tooLarge = new Error('Monero block response exceeds the size limit.');
  async function download(body) {
    controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), 60000);
    try {
      const response = await fetch(account.node + (body ? '/getblocks.bin' : '/get_info'), {
        method: 'POST', credentials: 'omit', redirect: 'error', cache: 'no-store',
        referrerPolicy: 'no-referrer', signal: controller.signal,
        headers: { 'Content-Type': body ? 'application/octet-stream' : 'application/json' },
        body: body ?? '{}',
      });
      if (!response.ok) throw new Error('Cake Wallet returned HTTP ' + response.status + '.');
      const limit = body ? 16 * 1024 * 1024 : 65536;
      const reader = response.body.getReader();
      const chunks = [];
      let size = 0;
      for (;;) {
        const { done, value } = await reader.read();
        if (done) break;
        size += value.byteLength;
        if (size > limit) {
          controller.abort();
          throw tooLarge;
        }
        chunks.push(value);
      }
      const result = new Uint8Array(size);
      let offset = 0;
      for (const chunk of chunks) {
        result.set(chunk, offset);
        offset += chunk.length;
      }
      return result;
    } finally {
      clearTimeout(timer);
      controller = undefined;
    }
  }

  try {
    if (pass.length > 128 || record.length !== 90) throw new Error('Check your password and wallet.');
    field(0, pass);
    if (checkpoint) field(1, checkpoint);
    field(2, record);
    account = call(9, new TextEncoder().encode(JSON.stringify(options)));
    progress = account;
    started = performance.now();
    // A restart keeps the old checkpoint until a replacement block is verified.
    if (!options.address) await save();
    let count = 32;
    while (!paused) {
      if (progress.next >= progress.height || !progress.height) {
        progress = call(10, await download());
        report();
        if (progress.balance !== null) {
          await save();
          self.postMessage({ type: 'complete' });
          return;
        }
      }
      if (paused) break;
      let batch;
      try {
        batch = await download(call(11, Uint8Array.of(count)));
      } catch (e) {
        if (e !== tooLarge || count === 1) throw e;
        count = Math.max(1, Math.floor(count / 2));
        continue;
      }
      progress = call(12, batch);
      if (batch.length > 8 * 1024 * 1024) count = Math.max(1, Math.floor(count / 2));
      else if (batch.length < 2 * 1024 * 1024) count = Math.min(120, count * 2);
      while (progress.pending && !paused) {
        progress = call(13);
        scanned++;
        if (++dirty === 256) await save();
        if (performance.now() - lastUpdate >= 150) {
          report();
          await new Promise((resolve) => setTimeout(resolve, 0));
        }
      }
    }
    if (progress.height) report();
    if (dirty) await save();
    self.postMessage({ type: 'paused' });
  } catch (error) {
    if (progress?.height) report();
    if (dirty && !acknowledge) {
      try { await save(); } catch { /* The last acknowledged checkpoint is still valid. */ }
    }
    const message = error.name === 'Error' ? error.message : 'Cake Wallet unavailable or scan interrupted.';
    self.postMessage(paused ? { type: 'paused' } : { type: 'error', message });
  } finally {
    pass.fill(0);
  }
}
