// The link that goes silent and comes back, in a real browser against the real server.
//
// The unit test pins the two stages with fake timers; this pins the order they reach a person in. The socket stays open
// and its frames stop moving, which is what a phone losing signal looks like - the browser's own offline switch does not
// tear an open WebSocket down, and a run that used it measured nothing. Measured with this harness at the old timings, the
// app said online for 37.1 s; the states are now reconnecting at 15 s and offline at 20 s, and this asserts both, in that
// order, and that the app comes back on its own when the frames do.
//
// Run: KOKOGRAM_CORS_ORIGIN=http://127.0.0.1:4175 KOKOGRAM_BIND=127.0.0.1:18092 KOKOGRAM_DB=/tmp/slowlink.db bun ../server/src/main.ts
//      npx vite preview --host 127.0.0.1 --port 4175
//      KOKOGRAM_E2E_SERVER=http://127.0.0.1:18092 KOKOGRAM_E2E_SITE=http://127.0.0.1:4175 node e2e/slowlink.mjs
import assert from 'node:assert/strict';
import { chromium } from 'playwright-core';

const SERVER = process.env.KOKOGRAM_E2E_SERVER ?? 'http://127.0.0.1:18092';
const SITE = process.env.KOKOGRAM_E2E_SITE ?? 'http://127.0.0.1:4175';
const tag = Math.random().toString(36).slice(2, 8);
const me = 'slow' + tag, peer = 'peer' + tag;

const reg = await fetch(SERVER + '/api/register', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: peer, password: 'password123' }) });
assert.equal(reg.status, 200, 'the peer account could not be made: ' + reg.status);

const browser = await chromium.launch({ executablePath: process.env.CHROME ?? '/usr/bin/google-chrome', args: ['--no-sandbox'] });
const ctx = await browser.newContext({ viewport: { width: 1100, height: 760 } });
await ctx.addInitScript((s) => localStorage.setItem('kokogram.server', s), SERVER);
const page = await ctx.newPage();
const errors = [];
page.on('pageerror', (e) => errors.push(String(e)));

// Frames pass both ways until `cut`, then neither does. The socket itself is never closed: that is the case a ping is for.
let cut = false;
await page.routeWebSocket(/\/ws$/, (ws) => {
  const server = ws.connectToServer();
  ws.onMessage((m) => { if (!cut) server.send(m); });
  server.onMessage((m) => { if (!cut) ws.send(m); });
});

await page.goto(SITE + '/app/');
await page.click('text=Create an account');
await page.fill('input[name=username]', me);
await page.fill('input[name=password]', 'password123');
await page.click('button.primary');
await page.waitForSelector('text=Save your recovery phrase', { timeout: 60_000 });
await page.check('input[type=checkbox]');
await page.click('button.primary');
await page.waitForSelector('.shell', { timeout: 60_000 });
await page.click('text=New chat');
await page.fill('#dmq', peer);
await page.waitForTimeout(1200);
await page.click(`text=${peer}`);
await page.waitForSelector('#msg', { timeout: 30_000 });

// Every state the line takes, in order, recorded in the page so a state that flashes past is not missed by polling.
await page.evaluate(() => {
  const el = document.querySelector('span.link');
  window.__states = [el?.getAttribute('data-state')];
  new MutationObserver(() => {
    const s = el?.getAttribute('data-state');
    if (s && window.__states[window.__states.length - 1] !== s) window.__states.push(s);
  }).observe(el, { attributes: true, attributeFilter: ['data-state'] });
});
assert.equal((await page.evaluate(() => window.__states.at(-1))), 'online', 'the link did not start online');

const started = Date.now();
cut = true;
const untilState = async (want, ms) => {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    if ((await page.evaluate(() => window.__states)).includes(want)) return Math.round((Date.now() - started) / 1000);
    await page.waitForTimeout(200);
  }
  return null;
};
const atReconnecting = await untilState('reconnecting', 30_000);
assert.notEqual(atReconnecting, null, 'the app never said reconnecting after the frames stopped');
const atOffline = await untilState('offline', 30_000);
assert.notEqual(atOffline, null, 'the app never said offline after the second silent probe');
const states = await page.evaluate(() => window.__states);
assert.ok(states.indexOf('reconnecting') < states.indexOf('offline'), 'offline came before reconnecting: ' + states.join(' -> '));

// The frames come back. The app reconnects by itself, with no reload and nothing pressed.
cut = false;
const end = Date.now() + 40_000;
let back = null;
while (Date.now() < end) {
  if ((await page.evaluate(() => window.__states.at(-1))) === 'online') { back = Math.round((Date.now() - started) / 1000); break; }
  await page.waitForTimeout(250);
}
assert.notEqual(back, null, 'the app never came back online after the frames resumed: ' + (await page.evaluate(() => window.__states.join(' -> '))));
const final = await page.evaluate(() => window.__states);
assert.equal(errors.length, 0, 'the page threw: ' + errors.join(' | '));
console.log(`states: ${final.join(' -> ')}`);
console.log(`reconnecting at ${atReconnecting}s, offline at ${atOffline}s, online again at ${back}s`);
console.log('slow link ok');
await browser.close();
