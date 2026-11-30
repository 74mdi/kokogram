// Copies the generated design tokens and the font from ../design into the web project.
// The design folder is the source of truth; web/src/lib/design.css and static/fonts are build outputs.
import { copyFileSync, readFileSync, writeFileSync, mkdirSync } from 'node:fs';
const d = new URL('../../design/', import.meta.url);
const here = new URL('../', import.meta.url);
mkdirSync(new URL('static/fonts/', here), { recursive: true });
copyFileSync(new URL('fonts/PaperMono-var.subset.woff2', d), new URL('static/fonts/PaperMono-var.subset.woff2', here));
copyFileSync(new URL('fonts/OFL.txt', d), new URL('static/fonts/OFL.txt', here));
copyFileSync(new URL('generated/icons-sprite.svg', d), new URL('static/icons.svg', here));
let css = readFileSync(new URL('generated/tokens.css', d), 'utf8');
css = css.replace("url('fonts/PaperMono-var.subset.woff2')", "url('/fonts/PaperMono-var.subset.woff2')");
writeFileSync(new URL('static/tokens.css', here), css);
