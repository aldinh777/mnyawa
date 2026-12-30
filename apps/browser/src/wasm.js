// Keep only the current verified binary per module. Cache storage is optional on LAN HTTP.
export async function loadWasm(path, digest) {
  let cache;
  try {
    cache = await globalThis.caches?.open('mnyawa-wasm');
    const cached = await cache?.match(path);
    if (cached) {
      const bytes = await cached.arrayBuffer();
      const hash = await crypto.subtle.digest('SHA-256', bytes);
      if (btoa(String.fromCharCode(...new Uint8Array(hash))) === digest)
        return WebAssembly.compile(bytes);
    }
  } catch {
    // Storage can be blocked independently of the network.
  }
  const response = await fetch(path + '?v=' + encodeURIComponent(digest), {
    mode: 'same-origin',
    credentials: 'omit',
    redirect: 'error',
    integrity: 'sha256-' + digest,
    cache: cache ? 'no-store' : 'default',
  });
  if (!response.ok) throw new Error('Module unavailable.');
  const bytes = await response.arrayBuffer();
  const module = await WebAssembly.compile(bytes);
  if (cache) await cache.put(path, new Response(bytes)).catch(() => {});
  return module;
}

export function vaultLoader(script, digest) {
  let pending;
  return () => {
    pending ??= loadWasm('./vault.wasm', digest)
      .then((module) => ({ script, module }))
      .catch((error) => {
        pending = undefined;
        throw error;
      });
    return pending;
  };
}
