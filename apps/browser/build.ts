import { compile } from 'svelte/compiler';
import { copyFile, mkdir, readFile, writeFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import { bridge } from './src/bridge.js';

const minify = Bun.argv.includes('--minify');
const output = 'dist';
const vault = await readFile('../../target/wasm32-unknown-unknown/browser/mnyawa_browser_vault.wasm');
async function bundle(name: string, source: string) {
  const result = await Bun.build({
    entrypoints: [name],
    files: { [name]: source },
    target: 'browser',
    format: 'iife',
    external: ['*.woff2'],
    minify,
  });
  if (!result.success || result.outputs.length !== 1) throw new AggregateError(result.logs);
  return (await result.outputs[0].text()).trim();
}

const worker = await bundle('./seed-worker.js', await readFile('./src/seed-worker.js', 'utf8'));
const digest = (bytes: Uint8Array | string) => createHash('sha256').update(bytes).digest('base64');
const bytes = await readFile('../../target/wasm32-unknown-unknown/browser/mnyawa_browser.wasm');
const networks = bridge(bytes)('networks');
const hosts = new Set(
  networks
    .flatMap((n) => [n.balanceHosts, n.priceHosts, ...n.tokenProviders, ...n.staking])
    .flatMap((s) => s.replace(' on failure', '').split(' then '))
    .filter(Boolean)
    .map((h) => new URL('https://' + h).origin),
);

for (const n of networks) if (n.scanNode) hosts.add(new URL(n.scanNode).origin);
const iconSheet = await readFile('../../brand/svg/ui-icons.svg', 'utf8');
const icons = iconSheet.match(/<defs>[\s\S]+?<\/defs>/)?.[0];
if (!icons) throw new Error('Missing interface icons');
const networkSheet = await readFile('../../brand/svg/network-icons.svg', 'utf8');
const networkIcons = networkSheet.match(/<symbol id="network-[a-z0-9-]+"[^>]*>[\s\S]*?<\/symbol>/g) ?? [];
const networkIds = new Set(networkIcons.map((icon) => icon.split('"')[1]));
for (const { slug } of networks) {
  if (!networkIds.has('network-' + slug)) throw new Error('Missing network icon: ' + slug);
}
async function wordmark(name: string) {
  const template = await readFile(`../../brand/svg/${name}-dark.svg`, 'utf8');
  const viewBox = template.match(/viewBox="([^"]+)"/)?.[1];
  const paths = template.match(/<\/defs>([\s\S]+)<\/svg>/)?.[1];
  if (!viewBox || !paths) throw new Error(`Invalid ${name} template`);
  const body = paths.replaceAll('url(#fire)', 'url(#wordmark-fire)').replaceAll(/<g fill="#[\da-f]+"/gi, '<g');
  return `<symbol id="mnyala-${name}" viewBox="${viewBox}" preserveAspectRatio="xMinYMid meet">${body}</symbol>`;
}
const full = await wordmark('full-name');
const compact = await wordmark('signature');
// Both layouts scale the same outlined lettering. Keep one copy of the path.
const letters = compact.match(/<path transform="[^"]+" d="([^"]+)"/)?.[1];
if (!letters || !full.includes(`d="${letters}"`)) throw new Error('Wordmark outlines differ');
const logos = (full + compact).replaceAll(
  /<path transform="([^"]+)" d="([^"]+)"\/>/g,
  (path, transform, d) => d === letters ? `<use href="#brand-type" transform="${transform}"/>` : path,
);
const sprite = `<svg xmlns="http://www.w3.org/2000/svg">${icons}${networkIcons.join('')}<defs><path id="brand-type" d="${letters}"/></defs>${logos}</svg>`;
const symbols = minify ? sprite.replace(/>\s+</g, '><') : sprite;
const mark = await readFile('../../brand/svg/mark-cream.svg', 'utf8');
const bootIcon = await readFile('../../brand/svg/app-icon.svg', 'utf8');
const walletMark = mark.replace('<svg ', '<symbol id="wallet-mark" ').replace('</svg>', '</symbol>');
const build = await Bun.build({
  entrypoints: ['./src/main.js'],
  target: 'browser',
  format: 'iife',
  minify,
  conditions: ['browser', 'production'],
  define: {
    SYMBOLS_DIGEST: JSON.stringify(digest(symbols)),
    SEED_WORKER: JSON.stringify(worker),
    CORE_DIGEST: JSON.stringify(digest(bytes)),
    VAULT_DIGEST: JSON.stringify(digest(vault)),
    'process.env.NODE_ENV': '"production"',
  },
  plugins: [
    {
      name: 'svelte',
      setup(builder) {
        builder.onLoad({ filter: /\.svelte$/ }, async ({ path }) => {
          const { js, warnings } = compile(
            await readFile(path, 'utf8'),
            { filename: path, generate: 'client', dev: false },
          );
          if (warnings.length) throw new Error(warnings.map((w) => w.message).join('\n'));
          return { contents: js.code, loader: 'js' };
        });
      },
    },
  ],
});
if (!build.success) throw new AggregateError(build.logs);
const script = await build.outputs[0].text();
const hash = digest(script);
const notices = await Promise.all(
  ['svelte/LICENSE.md', 'clsx/license', 'esm-env/LICENSE', 'devalue/LICENSE'].map(async (file) => {
    return file.split('/')[0] + '\n' + (await readFile('node_modules/' + file, 'utf8'));
  }),
);
const fontDir = 'node_modules/@fontsource-variable/dosis';
const dosis = await readFile(fontDir + '/files/dosis-latin-wght-normal.woff2');
const colors = await readFile('../../brand/colors.css', 'utf8');
const themes = await readFile('../../brand/themes.css', 'utf8');
const boot = await bundle('./boot.css', await readFile('./src/boot.css', 'utf8'));
const base = await readFile('./src/base.css', 'utf8');
await mkdir(output, { recursive: true });
async function stylesheet(name: string, source: string) {
  const css = await bundle('./' + name, source);
  await writeFile(output + '/' + name, css);
  return `<link rel="stylesheet" href="./${name}" integrity="sha256-${digest(css)}">`;
}
const links = await Promise.all([
  stylesheet('themes.css', themes),
  stylesheet('app.css', colors + base + (await readFile('./src/app.css', 'utf8'))),
]);
notices.push(await readFile('../../brand/network-icons-LICENSE.txt', 'utf8'));
notices.push(await readFile('./monero-LICENSE.txt', 'utf8'));
notices.push('Dosis\n' + (await readFile(fontDir + '/LICENSE', 'utf8')));
const html = [
  `<!doctype html>`,
  `<html lang="en">`,
  `<head>`,
  `<meta charset="utf-8">`,
  `<meta http-equiv="Content-Security-Policy" content="default-src 'none'; worker-src blob:; script-src 'sha256-${hash}' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self'; font-src 'self'; connect-src 'self' ${[...hosts].join(' ')}; base-uri 'none'; form-action 'none'">`,
  `<meta name="viewport" content="width=device-width,initial-scale=1">`,
  `<meta name="referrer" content="no-referrer">`,
  `<title>Mnyala Wallet</title>`,
  `<script defer src="./app.js" integrity="sha256-${hash}"></script>`,
  `<style>${boot}</style>`,
  ...links,
  `<link rel="preload" as="font" href="./dosis.woff2" type="font/woff2" crossorigin>`,
  `<link rel="icon" href="./mark.svg">`,
  `<link rel="license" href="./licenses.txt">`,
  `<noscript><style>#boot{display:none}</style></noscript>`,
  `</head>`,
  `<body>`,
  `<svg width="0" height="0" aria-hidden="true" style="position:absolute">${walletMark}<g id="symbols"></g></svg>`,
  `<div id="app"></div>`,
  `<div id="boot">`,
  `<div role="status" aria-label="Loading Mnyala Wallet">${bootIcon}</div>`,
  `<div class="boot-track"></div>`,
  `<a href="">Reload</a>`,
  `</div>`,
  `<noscript>Mnyala needs JavaScript and WebAssembly.</noscript>`,
  `</body>`,
  `</html>`,
].join(minify ? '' : '\n');
await writeFile(output + '/dosis.woff2', dosis);
await writeFile(output + '/symbols.svg', symbols);
await copyFile('../../brand/svg/mark.svg', output + '/mark.svg');
await writeFile(output + '/core.wasm', bytes);
await writeFile(output + '/vault.wasm', vault);
await writeFile(output + '/licenses.txt', notices.join('\n'));
await writeFile(output + '/app.js', script);
await writeFile(output + '/index.html', html);
console.log('Built apps/browser/' + output + '/index.html · ' + networks.length + ' networks');
