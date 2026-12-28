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

async function request({ url, body }) {
  const options = {
    credentials: 'omit',
    redirect: 'error',
    referrerPolicy: 'no-referrer',
    cache: 'no-store',
    signal: AbortSignal.timeout(8000),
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

export async function lookup(core, op, { network, address }, send = request) {
  const replies = [];
  for (;;) {
    const step = core(op, { network, address: op === 'balance' ? address : undefined, replies });
    if (!step.request) return step;
    if (replies.length >= 4) throw new Error('Request limit reached');
    try {
      replies.push(await send(step.request));
    } catch {
      replies.push(0);
    }
  }
}
