// This module runs once in a dedicated worker. The caller terminates it on cancellation.
self.onmessage = ({ data }) => {
  const { op, pass, phrase, record, options } = data;
  try {
    const code = Uint8Array.from(atob('VAULT_WASM'), (c) => c.charCodeAt(0));
    const module = new WebAssembly.Module(code);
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
  } finally {
    self.close();
  }
};
