// Only import SVGs whose bytes match this build. Their paths inherit the active theme.
export async function loadSvg(target, path, digest) {
  const response = await fetch(path, {
    mode: 'same-origin',
    redirect: 'error',
    credentials: 'omit',
    integrity: 'sha256-' + digest,
  });
  if (!response.ok) throw new Error('Image unavailable.');
  const svg = new DOMParser().parseFromString(await response.text(), 'image/svg+xml').documentElement;
  if (svg.localName !== 'svg') throw new Error('Invalid image.');
  target.replaceChildren(...svg.children);
}
