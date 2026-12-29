// Drives the dot beside a person's name through its three states, and saves a picture of each.
//
// The rule it checks is the one the phone wrote down (android Chat.kt, presenceDot): a green dot means the server says that
// person is here, a warning dot means this browser has no connection and therefore knows nothing about anyone else, and
// with no dot at all nothing is known. What is not proved: how it looks to a person who is not looking at a screenshot.
import { chromium } from 'playwright-core';
import { mkdirSync } from 'node:fs';
import { spawn } from 'node:child_process';

const SERVER = process.env.KOKOGRAM_E2E_SERVER ?? 'http://127.0.0.1:18090';
const SITE = process.env.KOKOGRAM_E2E_SITE ?? 'http://127.0.0.1:4173';
const DB = process.env.KOKOGRAM_DB ?? '/tmp/presence.db';
const OUT = process.env.KOKOGRAM_SHOTS ?? 'shots';
const tag = Math.random().toString(36).slice(2, 7);
mkdirSync(OUT, { recursive: true });

// The server is this script's to stop and start: taking the connection away is the state under test, and a browser told to
// go offline keeps its open socket, so nothing would change.
let srv = null;
async function startServer() {
  srv = spawn('bun', ['../server/src/main.ts'], {
    env: { ...process.env, KOKOGRAM_CORS_ORIGIN: SITE, KOKOGRAM_BIND: SERVER.replace('http://', ''), KOKOGRAM_DB: DB },
    stdio: 'ignore',
  });
  for (let i = 0; i < 60; i++) {
    try {
      const r = await fetch(SERVER + '/healthz');
      if (r.ok) return;
    } catch {
      /* not up yet */
    }
    await new Promise((r) => setTimeout(r, 500));
  }
  throw new Error('the server never came up at ' + SERVER);
}
async function stopServer() {
  if (!srv) return;
  const gone = new Promise((r) => srv.once('exit', r));
  srv.kill('SIGKILL');
  await gone;
  srv = null;
}

await startServer();

let failures = 0;
function check(ok, what, detail = '') {
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}${detail ? ` - ${detail}` : ''}`);
  if (!ok) failures++;
}

const browser = await chromium.launch({ executablePath: process.env.CHROME ?? '/usr/bin/google-chrome', args: ['--no-sandbox'] });

async function account(name) {
  const ctx = await browser.newContext({ viewport: { width: 900, height: 700 } });
  await ctx.addInitScript((s) => localStorage.setItem('kokogram.server', s), SERVER);
  const page = await ctx.newPage();
  await page.goto(SITE + '/app/');
  await page.click('text=Create an account');
  await page.fill('input[name=username]', name);
  await page.fill('input[name=password]', 'password123');
  await page.click('button.primary');
  try {
    await page.waitForSelector('text=Save your recovery phrase', { timeout: 15000 });
  } catch {
    const body = ((await page.textContent('body')) ?? '').replace(/\s+/g, ' ').slice(0, 200);
    throw new Error(`${name}: sign-up never reached the recovery phrase: ${body}`);
  }
  await page.check('input[type=checkbox]');
  await page.click('button.primary');
  await page.waitForSelector('.shell');
  return { ctx, page };
}

const a = `p${tag}a`;
const b = `p${tag}b`;
const A = await account(a);
const B = await account(b);

await B.page.click('text=New chat');
await B.page.fill('#dmq', a);
await B.page.click(`.pick button:has-text("${a}")`);
await B.page.waitForSelector(`.top h1:has-text("${a}")`);
await B.page.fill('#msg', 'here');
await B.page.press('#msg', 'Enter');
await A.page.waitForSelector(`.chan:has-text("${b}")`, { timeout: 20000 });

const dots = (page) => page.evaluate(() => [...document.querySelectorAll('.chan .dot')].map((d) => d.className + '|' + d.getAttribute('aria-label')));
const shot = (page, name) => page.locator('nav.chans').screenshot({ path: `${OUT}/${name}.png` });

await A.page.waitForSelector('.chan .dot.on', { timeout: 30000 });
const here = await dots(A.page);
check(here.length === 1 && here[0].includes('on') && here[0].includes('|online'), 'a green dot when the server says they are here', JSON.stringify(here));
await shot(A.page, 'presence-1-here');

await stopServer();
await A.page.waitForSelector('.chan .dot.warn', { timeout: 60000 });
const off = await dots(A.page);
check(off.length === 1 && off[0].includes('warn') && off[0].includes('you are offline'), 'a warning dot meaning this browser is offline', JSON.stringify(off));
await shot(A.page, 'presence-2-you-offline');

// Back up: the app reconnects on its own, and the dot only comes back when the server says the person is here again.
await startServer();
await A.page.waitForSelector('.chan .dot.on', { timeout: 60000 });
await B.ctx.close();
await A.page.waitForFunction(() => document.querySelectorAll('.chan .dot').length === 0, null, { timeout: 60000 }).catch(() => {});
const none = await dots(A.page);
check(none.length === 0, 'no dot at all once the person is gone', JSON.stringify(none));
await shot(A.page, 'presence-3-unknown');

await browser.close();
await stopServer();
console.log(failures === 0 ? 'all presence checks passed' : `${failures} presence check(s) failed`);
process.exit(failures === 0 ? 0 : 1);
