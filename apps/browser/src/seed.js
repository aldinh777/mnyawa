const operations = {
  create: 1,
  import: 2,
  confirm: 3,
  reveal: 4,
  delete: 5,
  derive: 6,
  contracts: 7,
  dictionary: 8,
};

export function backupPositions() {
  const positions = new Set();
  const byte = new Uint8Array(1);
  while (positions.size < 3) {
    crypto.getRandomValues(byte);
    // 252 is the largest multiple of 12 below 256. Keep the draw order.
    if (byte[0] < 252) positions.add(1 + (byte[0] % 12));
  }
  return [...positions];
}

export function vaultOperation(
  { script, module },
  action,
  signal,
  { password = '', words = '', record = new Uint8Array(), options = {} } = {},
) {
  return new Promise((resolve, reject) => {
    signal.throwIfAborted();
    if (!Object.hasOwn(operations, action)) throw new Error('Unsupported vault operation.');
    const url = URL.createObjectURL(new Blob([script], { type: 'text/javascript' }));
    let worker;
    try {
      worker = new Worker(url);
    } finally {
      URL.revokeObjectURL(url);
    }
    function cancel() {
      worker.terminate();
      signal.removeEventListener('abort', abort);
    }
    function abort() {
      cancel();
      reject(new Error('Cancelled.'));
    }
    signal.addEventListener('abort', abort);
    worker.onerror = (event) => {
      event.preventDefault();
      cancel();
      reject(new Error('Vault worker unavailable.'));
    };
    worker.onmessage = ({ data }) => {
      cancel();
      const { bytes, ok } = data ?? {};
      if (
        !(bytes instanceof Uint8Array) ||
        bytes.length > (action === 'import' || action === 'dictionary' ? 32768 : 1024) ||
        ok !== true
      ) {
        reject(
          new Error(
            bytes instanceof Uint8Array && bytes.length <= 192
              ? new TextDecoder().decode(bytes)
              : 'Invalid worker reply.',
          ),
        );
        return;
      }
      try {
        if (action === 'create' || action === 'import') {
          if (bytes.length <= 90) throw Error();
          const record = bytes.slice(0, 90);
          if (action === 'create') resolve({ record, words: bytes.slice(90) });
          else {
            const candidates = JSON.parse(new TextDecoder().decode(bytes.subarray(90)));
            if (
              !Array.isArray(candidates) ||
              !candidates.length ||
              !candidates.every((c) =>
                ['network', 'address', 'path'].every((k) => typeof c?.[k] === 'string' && c[k]),
              )
            )
              throw Error();
            resolve({ record, candidates });
          }
        } else if (action === 'dictionary') {
          const list = new TextDecoder().decode(bytes).split(' ');
          const dictionary = new Set(list);
          if (
            list.length !== 2048 ||
            dictionary.size !== 2048 ||
            !list.every((word) => /^[a-z]{1,8}$/.test(word))
          )
            throw Error();
          resolve(dictionary);
        } else if (action === 'reveal') resolve(bytes.slice());
        else if (action === 'derive' || action === 'contracts') {
          const result = JSON.parse(new TextDecoder().decode(bytes));
          if (action === 'contracts') {
            if (!Array.isArray(result) || !result.every((label) => typeof label === 'string'))
              throw Error();
          } else if (
            typeof result?.address !== 'string' ||
            typeof result?.path !== 'string' ||
            !result.path
          )
            throw Error();
          resolve(result);
        } else if (bytes.length === 0) resolve();
        else throw Error();
      } catch {
        reject(new Error('Invalid vault response.'));
      } finally {
        bytes.fill(0);
      }
    };
    const encoder = new TextEncoder();
    const pass = encoder.encode(password),
      phrase = encoder.encode(words);
    try {
      worker.postMessage({ module, op: operations[action], pass, phrase, record, options }, [
        pass.buffer,
        phrase.buffer,
      ]);
    } catch {
      cancel();
      pass.fill(0);
      phrase.fill(0);
      reject(new Error('Vault worker unavailable.'));
    }
  });
}
