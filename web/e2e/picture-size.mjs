// The picture size rule, measured in a real browser rather than read off the stylesheet.
//
// The markup is the row's own: `.msg` is a four column grid and the picture lives in the text column, which is what gives
// `.pic` its 100% to cap against. The first version of this put the picture straight into the grid and measured 40 pixels
// wide, which was the five character time column - a measurement of the fixture, not of the rule.
//
// The rule is the same on all three clients: a picture is drawn at the smaller of its own size and the box, aspect
// preserved, never cropped, never enlarged past the source. Android had to be fixed to match; the web and iOS already
// capped. This measures the web's half of it - the app's own `.pic` rule from `src/lib/app.css`, in a column 780 wide,
// which is the narrowest the desktop layout produces - at both ends: a 24 pixel picture must come out 24, and a 1600 pixel
// one must come out at the box and no larger, with its aspect intact.
//
// What it does not prove: that a person can get a picture into a message. That is `chat.mjs`'s job and the features row
// says so. This is the size rule, measured.
import { chromium } from 'playwright-core';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));
const css = readFileSync(join(here, '..', 'src', 'lib', 'app.css'), 'utf8');

const { browser, page } = await (async () => {
  const b = await chromium.launch({ executablePath: process.env.CHROME || '/usr/bin/google-chrome' });
  const p = await b.newPage({ viewport: { width: 780, height: 900 } });
  return { browser: b, page: p };
})();

await page.setContent(`<!doctype html><meta charset="utf-8"><style>${css}</style>
<div style="width:780px">
  <div class="msg"><span class="time">06:15</span><span class="who">someone</span>
    <div class="text"><button class="pic-open"><img id="small" class="pic" alt="small"></button></div><span class="acts"></span></div>
  <div class="msg"><span class="time">06:15</span><span class="who">someone</span>
    <div class="text"><button class="pic-open"><img id="large" class="pic" alt="large"></button></div><span class="acts"></span></div>
</div>`);
// Real PNGs of exactly the sizes the rule is asked about, drawn in the page: a canvas's own size is the intrinsic size the
// browser will honour, which an SVG without a viewBox does not give it - the first version of this measured 40 by 30 for a
// 1600 by 1200 SVG and would have reported the rule broken when the fixture was.
await page.evaluate(async () => {
  const make = (w, h, fill) => {
    const c = document.createElement('canvas');
    c.width = w; c.height = h;
    const g = c.getContext('2d');
    g.fillStyle = fill; g.fillRect(0, 0, w, h);
    return c.toDataURL('image/png');
  };
  const small = document.getElementById('small');
  const large = document.getElementById('large');
  small.src = make(24, 24, '#b43c28');
  large.src = make(1600, 1200, '#288c5a');
  await Promise.all([small.decode(), large.decode()]);
});

const measure = (id) => page.evaluate((sel) => {
  const r = document.getElementById(sel).getBoundingClientRect();
  return { w: Math.round(r.width * 10) / 10, h: Math.round(r.height * 10) / 10 };
}, id);

const s = await measure('small');
const l = await measure('large');
console.log(`small 24x24   -> ${s.w} x ${s.h}`);
console.log(`large 1600x1200 -> ${l.w} x ${l.h}`);

let bad = 0;
if (s.w !== 24 || s.h !== 24) { console.error(`a 24 pixel picture must be drawn 24, not ${s.w} x ${s.h}`); bad = 1; }
if (l.w > 520 || l.h > 520) { console.error(`a large picture must cap at the box, not ${l.w} x ${l.h}`); bad = 1; }
const aspect = l.w / l.h, want = 1600 / 1200;
if (Math.abs(aspect - want) > 0.01) { console.error(`the aspect is ${aspect.toFixed(3)}, the source is ${want.toFixed(3)}`); bad = 1; }

await page.screenshot({ path: join(here, '..', 'shots', 'picture-size-780.png'), fullPage: true });
await browser.close();
process.exit(bad);
