import { compile } from 'svelte/compiler';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import { bridge } from './src/bridge.js';
import { themes } from './src/themes.js';

const output = 'dist';
const vault = await readFile('../../target/wasm32-unknown-unknown/release/mnyawa_browser_vault.wasm');
const worker = (await readFile('./src/seed-worker.js', 'utf8')).replace(
  'VAULT_WASM',
  vault.toString('base64'),
);
const bytes = await readFile('../../target/wasm32-unknown-unknown/release/mnyawa_browser.wasm');
const networks = bridge(bytes)('networks');
const hosts = new Set(
  networks
    .flatMap((n) => [n.balanceHosts, n.priceHosts])
    .flatMap((s) => s.replace(' on failure', '').split(' then '))
    .filter(Boolean)
    .map((h) => new URL('https://' + h).origin),
);

const svg = async (name) =>
  'data:image/svg+xml;base64,' +
  (await readFile('../../brand/svg/' + name + '.svg')).toString('base64');
const iconSheet = await readFile('../../brand/svg/ui-icons.svg', 'utf8');
const icons = iconSheet.match(/<defs>[\s\S]+?<\/defs>/)?.[0];
if (!icons) throw new Error('Missing interface icons');
const build = await Bun.build({
  entrypoints: ['./src/main.js'],
  target: 'browser',
  format: 'iife',
  minify: true,
  conditions: ['browser', 'production'],
  define: { SEED_WORKER: JSON.stringify(worker), 'process.env.NODE_ENV': '"production"' },
  plugins: [
    {
      name: 'svelte',
      setup(builder) {
        builder.onLoad({ filter: /\.svelte$/ }, async ({ path }) => {
          const { js, warnings } = compile(
            (await readFile(path, 'utf8')).replace('MARK_URI', await svg('mark-cream')),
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
const script = (await build.outputs[0].text()).replaceAll(/<\/script/gi, '<\\/script');
const hash = createHash('sha256').update(script).digest('base64');
let css =
  (await readFile('../../brand/colors.css', 'utf8')) +
  (await readFile('../../brand/themes.css', 'utf8')) +
  (await readFile('./src/app.css', 'utf8'));
const signature = await readFile('../../brand/svg/signature-dark.svg', 'utf8');
const gradient = /<linearGradient\b[^>]*>[\s\S]*?<\/linearGradient>/;
const lettering = /<g fill="#[\da-f]+"/i;
const imageUrl = (svg) => `url("data:image/svg+xml;base64,${Buffer.from(svg).toString('base64')}")`;
for (const { id } of themes) {
  for (const mode of ['dark', 'light']) {
    const logo = await readFile(`../../brand/wordmarks/full-name-${id}-${mode}.svg`, 'utf8');
    const flame = logo.match(gradient)?.[0];
    const ink = logo.match(lettering)?.[0];
    if (!flame || !ink) throw new Error(`Missing logo colors for ${id} ${mode}`);
    const compact = signature.replace(gradient, flame).replace(lettering, ink);
    css += `[data-theme="${id}"][data-mode="${mode}"]{--full-name:${imageUrl(logo)};--signature:${imageUrl(compact)}}\n`;
  }
}
for (const name of ['mark-cream', 'mark'])
  css = css.replaceAll('@' + name + '@', await svg(name));
const notices = await Promise.all(
  ['svelte/LICENSE.md', 'clsx/license', 'esm-env/LICENSE', 'devalue/LICENSE'].map(async (file) => {
    return file.split('/')[0] + '\n' + (await readFile('node_modules/' + file, 'utf8'));
  }),
);
const fontDir = 'node_modules/@fontsource-variable/dosis';
const dosis = await readFile(fontDir + '/files/dosis-latin-wght-normal.woff2', 'base64');
css += `@font-face{font-family:"Dosis";font-weight:200 800;font-display:swap;src:url(data:font/woff2;base64,${dosis}) format("woff2")}\n`;
notices.push('Dosis\n' + (await readFile(fontDir + '/LICENSE', 'utf8')));
const html = `<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; worker-src blob:; script-src 'sha256-${hash}' 'wasm-unsafe-eval'; style-src 'unsafe-inline'; img-src data:; font-src data:; connect-src ${[...hosts].join(' ')}; base-uri 'none'; form-action 'none'">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="referrer" content="no-referrer"><title>Mnyala Wallet</title>
<link rel="icon" href="${await svg('mark')}"><style>${css}</style></head>
<body><svg width="0" height="0" aria-hidden="true" style="position:absolute">${icons}</svg><div id="app"></div><noscript>Mnyala needs JavaScript and WebAssembly.</noscript>
<script type="application/octet-stream" id="wasm">${bytes.toString('base64')}</script><script>${script}</script><template id="dependency-notices">${notices.join('\n').replaceAll('&', '&amp;').replaceAll('<', '&lt;')}</template></body></html>`;
await mkdir(output, { recursive: true });
await writeFile(output + '/index.html', html);
console.log('Built apps/browser/' + output + '/index.html · ' + networks.length + ' networks');
