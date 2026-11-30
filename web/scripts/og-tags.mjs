// After the build: adds Open Graph and Twitter card tags to every prerendered page listed in og-pages.json.
// Titles and descriptions come from that file, so a share card always matches its image.
import { readFileSync, writeFileSync, existsSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = fileURLToPath(new URL('../', import.meta.url));
const { site, pages } = JSON.parse(readFileSync(join(here, 'scripts/og-pages.json'), 'utf8'));
const esc = (s) => s.replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;');

for (const p of pages) {
  if (!existsSync(join(here, 'static/og', `${p.key}.png`))) throw new Error(`missing static/og/${p.key}.png, run npm run og`);
  const file = join(here, 'build', p.path, 'index.html');
  let html = readFileSync(file, 'utf8');
  if (html.includes('property="og:title"')) continue;
  const url = site + p.path;
  const tags = [
    ['property', 'og:type', 'website'],
    ['property', 'og:site_name', 'kokogram'],
    ['property', 'og:title', p.title],
    ['property', 'og:description', p.description],
    ['property', 'og:url', url],
    ['property', 'og:image', `${site}/og/${p.key}.png`],
    ['property', 'og:image:width', '1200'],
    ['property', 'og:image:height', '630'],
    ['property', 'og:image:alt', `${p.title}, kokogram`],
    ['name', 'twitter:card', 'summary_large_image'],
    ['name', 'twitter:title', p.title],
    ['name', 'twitter:description', p.description],
    ['name', 'twitter:image', `${site}/og/${p.key}.png`]
  ].map(([k, n, v]) => `<meta ${k}="${n}" content="${esc(v)}">`);
  tags.push(`<link rel="canonical" href="${url}">`);
  if (!/<meta name="description"/.test(html)) tags.unshift(`<meta name="description" content="${esc(p.description)}">`);
  if (!/<title>/.test(html)) tags.unshift(`<title>${esc(p.title)}, Kokogram</title>`);
  if (!html.includes('</head>')) throw new Error(`no </head> in ${file}`);
  writeFileSync(file, html.replace('</head>', tags.join('') + '</head>'));
}
console.log(`og tags on ${pages.length} pages`);
