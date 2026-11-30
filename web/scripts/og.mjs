// Draws one 1200x630 share image per page into static/og/, from scripts/og-pages.json.
// Needs Chrome or Chromium (CHROME=/path to override). Run `npm run og` after changing a title or description,
// then commit the PNGs. The build does not need Chrome: it only links to these files.
import { execFileSync } from 'node:child_process';
import { mkdirSync, writeFileSync, mkdtempSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = fileURLToPath(new URL('../', import.meta.url));
const { site, pages } = JSON.parse(readFileSync(join(here, 'scripts/og-pages.json'), 'utf8'));
const font = join(here, 'static/fonts/PaperMono-var.subset.woff2');
const out = join(here, 'static/og');
mkdirSync(out, { recursive: true });
const chrome = process.env.CHROME ?? 'google-chrome';
const tmp = mkdtempSync(join(tmpdir(), 'kokogram-og-'));
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;');
const host = site.replace(/^https?:\/\//, '');

for (const p of pages) {
  const big = p.title.length > 24 ? 64 : 84;
  const html = `<!doctype html><meta charset="utf-8"><style>
@font-face{font-family:pm;src:url('file://${font}')}
*{box-sizing:border-box;margin:0}
body{width:1200px;height:630px;background:#111110;color:#f2f2f0;font-family:pm,monospace;padding:72px 80px;display:flex;flex-direction:column}
.top{display:flex;justify-content:space-between;font-size:34px}
.top b{font-weight:400}.top span{color:#8fb4e8}
.mid{margin-top:auto;margin-bottom:auto}
h1{font-weight:400;font-size:${big}px;line-height:1.1;max-width:1000px}
p{color:#9a9a97;font-size:32px;line-height:1.4;margin-top:32px;max-width:960px}
.foot{color:#6b6b69;font-size:26px}
</style><div class="top"><b>kokogram</b><span>${esc(p.label)}</span></div>
<div class="mid"><h1>${esc(p.title)}</h1><p>${esc(p.description)}</p></div><div class="foot">${esc(host)}${esc(p.path === '/' ? '' : p.path)}</div>`;
  const f = join(tmp, `${p.key}.html`);
  writeFileSync(f, html);
  execFileSync(chrome, ['--headless', '--no-sandbox', '--disable-gpu', '--hide-scrollbars', '--force-device-scale-factor=1', '--window-size=1200,630', `--screenshot=${join(out, p.key + '.png')}`, `file://${f}`], { stdio: 'ignore' });
  console.log('og', p.key);
}
