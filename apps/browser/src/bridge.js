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
      return 413;
    }
    text += decoder.decode(value, { stream: true });
  }
}

export async function lookup(core, op, { network, address, time, backup, id, token, tokens, stake }, send = request, signal) {
  const replies = [];
  const tokenRequest = op === 'token';
  for (;;) {
    signal?.throwIfAborted();
    const step = core(op, {
      network,
      time,
      backup,
      id,
      token,
      stakeId: op === 'holdings' ? stake?.id : undefined,
      tokens: op === 'hyper' || (op === 'holdings' && network === 'hypercore') ? tokens : undefined,
      address: tokenRequest || ['balance', 'names', 'hyper', 'holdings'].includes(op) ? address : undefined,
      replies,
    });
    if (step.splFailure && !step.token)
      throw new Error(step.splFailure);
    if (!step.request) return step;
    if (replies.length >= (op === 'names' ? 25 : op === 'holdings' ? 22 : tokenRequest ? 10 : 4)) throw new Error('Request limit reached');
    try {
      replies.push(await send(step.request, signal));
    } catch (error) {
      signal?.throwIfAborted();
      replies.push(error?.name === 'TimeoutError' ? 408 : 0);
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
      if (priceMarket && item.network !== 'xmr') status.balance = item.balance.backup ? 'Backup OK' : 'Primary OK';
      const keys = priceMarket || item.network === 'xmr' ? ['price'] : ['balance', 'price'];
      await Promise.all(
        keys.map(async (key) => {
          if (key === 'balance') {
            const result = await lookup(core, 'holdings', item, send, signal);
            status.balance = result.balance
              ? (result.balance.backup ? 'Primary failed · Backup OK' : 'Primary OK')
              : item.balance ? 'Failed · Saved' : 'Failed';
            if (result.balance) item.balance = result.balance;
            if (result.stake) {
              item.stake = result.stake;
              status.stake = 'Updated';
            } else if (result.stake === null) {
              status.stake = item.stake?.balance ? 'Failed · Saved' : 'Failed';
            }
            if (item.network !== 'hypercore') return;
            item.tokens = result.tokens;
            for (const id of result.stalePrices) status[id] = 'Failed to update price · Saved';
            for (const kind of result.failures) {
              status[kind] = 'Failed';
              for (const t of item.tokens.filter((t) => t.id.startsWith(kind + ':')))
                status[t.id] = 'Failed · Saved';
            }
            return;
          }
          const market = priceMarket?.(item.network);
          if (market && !quotes.has(market)) quotes.set(market, read(key, item));
          const result = await (market ? quotes.get(market) : read(key, item));
          if (result.reading) item[key] = result.reading;
          status[key] = result.status + (!result.reading && item[key] ? ' · Saved' : '');
        }),
      );
      signal?.throwIfAborted();
      if (!priceMarket && item.network !== 'hypercore' && item.tokens?.length) {
        item.tokens = item.tokens.slice();
        for (const [j, token] of item.tokens.entries()) {
          try {
            const result = await lookup(core, 'token', {
              network: item.network, address: item.address, id: token.id, token,
            }, send, signal);
            signal?.throwIfAborted();
            item.tokens[j] = result.token;
            if (result.balanceFailed || result.priceFailed)
              status[token.id] = tokenFailure(result);
          } catch (e) {
            signal?.throwIfAborted();
            status[token.id] = 'Failed · ' + e.message;
          }
        }
      }
      next[i] = item;
      progress(i, status);
    }
  }
  await Promise.all([worker(), worker()]);
  return next;
}

export function tokenFailure({ balanceFailed, priceFailed }) {
  if (balanceFailed && priceFailed) return 'Failed to update balance and price';
  if (balanceFailed) return 'Failed to update balance';
  return priceFailed ? 'Failed to update price' : '';
}

// A pending request must never roll back wallet edits or revive removed accounts.
export function mergeReadings(current, refreshed, indices, signal) {
  signal.throwIfAborted();
  const merged = current.slice();
  for (const i of indices) {
    const { network, address, balance, price } = refreshed[i];
    if (current[i]?.network !== network || current[i].address !== address)
      throw new Error('Accounts changed. Refresh again.');
    // A quote started before a scan finished must never overwrite its balance.
    merged[i] = network === 'xmr' ? { ...current[i], price } : { ...current[i], balance, price };
    if (refreshed[i].stake && (current[i].stake?.id ?? '') === refreshed[i].stake.id)
      merged[i].stake = refreshed[i].stake;
    if (network === 'hypercore') {
      merged[i].tokens = refreshed[i].tokens;
    } else if (current[i].tokens) {
      const readings = new Map(refreshed[i].tokens?.map((t) => [t.id, t]));
      merged[i].tokens = current[i].tokens.map((t) => readings.get(t.id) ?? t);
    }
  }
  return merged;
}
