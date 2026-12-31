// The browser transports text unchanged so IDs and atomic amounts never cross
// JavaScript's floating-point JSON parser as numbers.
export function bridge(bytes) {
  const wasm = new WebAssembly.Instance(
    bytes instanceof WebAssembly.Module ? bytes : new WebAssembly.Module(bytes),
  ).exports;
  const encoder = new TextEncoder(),
    decoder = new TextDecoder();
  return (op, data = {}) => {
    const input = encoder.encode(
      JSON.stringify({ ...data, op, now: Math.floor(Date.now() / 1000) }),
    );
    const ptr = wasm.mnyawa_input(input.length);
    new Uint8Array(wasm.memory.buffer, ptr, input.length).set(input);
    const size = wasm.mnyawa_dispatch();
    const result = JSON.parse(
      decoder.decode(new Uint8Array(wasm.memory.buffer, wasm.mnyawa_output(), size)),
    );
    if (result.error) throw new Error(result.error);
    return result;
  };
}

async function request({ url, body }, signal) {
  const options = {
    credentials: 'omit',
    redirect: 'error',
    referrerPolicy: 'no-referrer',
    cache: 'no-store',
    signal: signal
      ? AbortSignal.any([signal, AbortSignal.timeout(8000)])
      : AbortSignal.timeout(8000),
  };
  if (body !== null)
    Object.assign(options, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    });
  const response = await fetch(url, options);
  if (!response.ok) return response.status;
  const reader = response.body.getReader(),
    decoder = new TextDecoder();
  let text = '',
    size = 0;
  while (true) {
    const { done, value } = await reader.read();
    if (done) return text + decoder.decode();
    size += value.length;
    if (size > 1048576) {
      await reader.cancel();
      return 0;
    }
    text += decoder.decode(value, { stream: true });
  }
}

export async function lookup(core, op, { network, address, time, backup }, send = request, signal) {
  const replies = [];
  for (;;) {
    signal?.throwIfAborted();
    const step = core(op, {
      network,
      time,
      backup,
      address: ['balance', 'names'].includes(op) ? address : undefined,
      replies,
    });
    if (!step.request) return step;
    if (replies.length >= (op === 'names' ? 25 : 4)) throw new Error('Request limit reached');
    try {
      replies.push(await send(step.request, signal));
    } catch {
      replies.push(0);
    }
  }
}

// Two workers can each run a balance and a price request concurrently.
export async function refreshRows(core, accounts, indices, progress, send, priceMarket, signal) {
  const next = accounts.slice();
  const pending = indices.values();
  const quotes = new Map();
  async function read(key, item) {
    try {
      const reading = await lookup(core, key, item, send, signal);
      let status = reading.backup ? 'Primary failed · Backup OK' : 'Primary OK';
      if (key === 'price') {
        try {
          reading.previous = await lookup(
            core,
            'previous',
            { network: item.network, ...reading },
            send,
            signal,
          );
        } catch {
          signal?.throwIfAborted();
          status += ' · 24h unavailable';
        }
      }
      return { reading, status };
    } catch {
      signal?.throwIfAborted();
      return { status: 'Failed' };
    }
  }
  async function worker() {
    for (const i of pending) {
      signal?.throwIfAborted();
      const item = { ...accounts[i] };
      const status = {};
      // A scan already checked balances. Share one quote per market after saving.
      if (priceMarket) status.balance = item.balance.backup ? 'Backup OK' : 'Primary OK';
      const keys = priceMarket ? ['price'] : ['balance', 'price'];
      await Promise.all(
        keys.map(async (key) => {
          const market = priceMarket?.(item.network);
          if (market && !quotes.has(market)) quotes.set(market, read(key, item));
          const result = await (market ? quotes.get(market) : read(key, item));
          if (result.reading) item[key] = result.reading;
          status[key] = result.status + (!result.reading && item[key] ? ' · Saved' : '');
        }),
      );
      signal?.throwIfAborted();
      next[i] = item;
      progress(i, status);
    }
  }
  await Promise.all([worker(), worker()]);
  return next;
}

// A pending request must never roll back wallet edits or revive removed accounts.
export function mergeReadings(current, refreshed, indices, signal) {
  signal.throwIfAborted();
  const merged = current.slice();
  for (const i of indices) {
    const { network, address, balance, price } = refreshed[i];
    if (current[i]?.network !== network || current[i].address !== address)
      throw new Error('Accounts changed. Refresh again.');
    merged[i] = { ...current[i], balance, price };
  }
  return merged;
}
