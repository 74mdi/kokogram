// The two rows a queued message can be in when it is not simply on its way, photographed in a real browser.
//
// One is a message to someone who has not opened Kokogram on a device: it waits, and the row says who it is waiting for.
// Until this release the web called that a failure, deleted the row and told the person their message had failed - a claim
// the other two clients never made. The other is a row this store has no record of preparing, which says so and can be
// discarded. A row written before the store knew the difference is left as it always was, and that is asserted rather than
// photographed: online, such a row is flushed within the same tick, so there is no moment to photograph.
//
// The server is this script's to stop: with it running the queue would flush, and the unprepared row is a state that only
// exists while nothing is flushing. Stopping it is the honest way to hold the flush - the browser's own offline switch
// leaves an open socket, which is the mistake slowlink.mjs already wrote down.
import { chromium } from 'playwright-core';
import { mkdirSync } from 'node:fs';
import { spawn } from 'node:child_process';
import assert from 'node:assert/strict';

const SERVER = process.env.KOKOGRAM_E2E_SERVER ?? 'http://127.0.0.1:18095';
const SITE = process.env.KOKOGRAM_E2E_SITE ?? 'http://127.0.0.1:4178';
const DB = process.env.KOKOGRAM_DB ?? '/tmp/unprepared.db';
const OUT = process.env.KOKOGRAM_SHOTS ?? 'shots';
const stamp = String(Date.now()).slice(-7);
const me = 'up' + stamp;
const other = 'ud' + stamp;
mkdirSync(OUT, { recursive: true });

let srv = null;
async function startServer() {
  srv = spawn('bun', ['../server/src/main.ts'], {
    // The burst is raised because this scene makes two accounts from one address, and the default limiter answers the
    // second with "slow down" - a refusal that would read as a failure of the app rather than of the rig.
    env: { ...process.env, KOKOGRAM_CORS_ORIGIN: SITE, KOKOGRAM_BIND: SERVER.replace('http://', ''), KOKOGRAM_DB: DB, KOKOGRAM_REG_BURST: '20' },
    stdio: 'ignore',
  });
  for (let i = 0; i < 60; i++) {
    try {
      if ((await fetch(SERVER + '/healthz')).ok) return;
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

/** Puts an account on the server without a device: registering over HTTP makes no device, which is the whole point. */
async function registerOnly(name) {
  const r = await fetch(SERVER + '/api/register', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ username: name, password: 'password123' }),
  });
  assert.equal(r.status, 200, `registering ${name} returned ${r.status}, so this run would prove nothing`);
}

const browser = await chromium.launch({ executablePath: process.env.CHROME ?? '/usr/bin/google-chrome', args: ['--no-sandbox'] });
// The narrowest column the desktop layout produces, because that is where a row has to hold together: the wide frame is
// what hid "device discard". Below 760 the app switches to its sheet layout, which is a different arrangement of the whole
// screen and not the one this scene drives - so this is the narrowest width in the layout the scene is written for.
const page = await browser.newPage({ viewport: { width: 780, height: 720 } });
const errors = [];
page.on('pageerror', (e) => errors.push(String(e)));
page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));

async function wait(selector, opts = {}) {
  try {
    await page.waitForSelector(selector, { timeout: 60_000, ...opts });
  } catch {
    const text = await page.evaluate(() => document.body.innerText).catch(() => '(could not read the page)');
    throw new Error(`timed out waiting for ${selector}; the page held:\n${text.slice(0, 2000)}`);
  }
}

await startServer();
await registerOnly(other);

// The site and the server are two origins here, as in the other suites: the app starts pointing at the page it was served
// from, so the server is saved before the first load rather than clicked through a form that reloads under the click.
await page.addInitScript((server) => localStorage.setItem('kokogram.server', server), SERVER);
await page.goto(SITE + '/app/');
await wait('input[name=username]');
await page.click('text=Create an account');
await page.fill('input[name=username]', me);
await page.fill('input[name=password]', 'password123');
await page.click('button.primary');
await wait('text=Save your recovery phrase');
await page.check('input[type=checkbox]');
await page.click('button.primary');
await wait('.shell');

await page.click('text=New chat');
await page.fill('#dmq', other);
await page.click(`.pick button:has-text("${other}")`);
await wait(`.top h1:has-text("${other}")`);

// The message to someone with no device. It must wait, not fail: no error banner, the row keeps the words, and it says
// who it is waiting for.
const words = 'waiting on ' + stamp;
await page.fill('#msg', words);
await page.press('#msg', 'Enter');
await wait(`.msg:has-text("${words}")`);
const reason = `waiting · this will go when ${other} opens Kokogram on a device`;
await wait(`.msg .ed:has-text("${reason}")`);
assert.equal(
  (await page.locator('p.err').count()) === 0,
  true,
  'a message to someone with no device was drawn as a failure: ' + (await page.locator('p.err').allInnerTexts()).join(' | '),
);
await page.locator('.msgs').screenshot({ path: `${OUT}/waiting-row-${stamp}.png` });

// The row this store has no record of preparing. Nothing may flush while it is on screen, so the server goes first.
await stopServer();
await page.evaluate(async () => {
  const db = await new Promise((res, rej) => {
    const r = indexedDB.open('kokogram');
    r.onsuccess = () => res(r.result);
    r.onerror = () => rej(r.error);
  });
  const tx = db.transaction('outbox', 'readwrite');
  const store = tx.objectStore('outbox');
  const rows = await new Promise((res) => {
    const r = store.getAll();
    r.onsuccess = () => res(r.result);
  });
  for (const row of rows) {
    if (row.kind !== 'msg') continue;
    row.prep = 'unprepared';
    delete row.waiting;
    store.put(row);
  }
  await new Promise((res) => {
    tx.oncomplete = res;
  });
  db.close();
});
await page.reload();
await wait('.shell');
await page.click(`.chan:has-text("${other}")`);
await wait('.msg:has-text("could not confirm it was prepared")');
assert.equal(await page.locator('.msg button:has-text("discard")').count() > 0, true, 'the row offered no discard');
await page.locator('.msgs').screenshot({ path: `${OUT}/unprepared-row-shown-${stamp}.png` });

await page.locator('.msg button:has-text("discard")').first().click();
await page.waitForSelector(`.msg:has-text("${words}")`, { state: 'detached', timeout: 30_000 }).catch(() => {});
const left = await page.locator('.msg:has-text("could not confirm it was prepared")').count();
assert.equal(left, 0, 'the row was still there after discard');
await page.locator('.msgs').screenshot({ path: `${OUT}/unprepared-row-discarded-${stamp}.png` });

// A second message, written while the server is still down: it stays queued, and the next half marks it refused.
const refusedWords = 'refused once ' + stamp;
await page.fill('#msg', refusedWords);
await page.press('#msg', 'Enter');
await wait(`.msg:has-text("${refusedWords}")`);

// The refused row. A message written while the server was down is still queued; marking it refused is the state the queue
// writes when the server refuses one, and the row has to keep the words, say so and offer the retry.
await page.evaluate(async () => {
  const db = await new Promise((res, rej) => {
    const r = indexedDB.open('kokogram');
    r.onsuccess = () => res(r.result);
    r.onerror = () => rej(r.error);
  });
  const tx = db.transaction('outbox', 'readwrite');
  const store = tx.objectStore('outbox');
  const rows = await new Promise((res) => {
    const r = store.getAll();
    r.onsuccess = () => res(r.result);
  });
  for (const row of rows) {
    if (row.kind !== 'msg') continue;
    row.failed = true;
    delete row.waiting;
    store.put(row);
  }
  await new Promise((res) => {
    tx.oncomplete = res;
  });
  db.close();
});
await startServer();
await page.reload();
await wait('.shell');
await page.click(`.chan:has-text("${other}")`);
await wait('.msg button:has-text("not sent, tap to try again")');
assert.equal(await page.locator(`.msg:has-text("${refusedWords}")`).count() > 0, true, 'a refused message lost the words the person wrote');
await page.locator('.msgs').screenshot({ path: `${OUT}/refused-row-shown-${stamp}.png` });

// The retry: the row goes back in the queue and is tried again. This peer has no device, so the honest outcome is the
// waiting sentence rather than a sent message - what the frame shows is that the refusal is gone, the words are still the
// person's, and the row is being handled again instead of having been thrown away.
await page.locator('.msg button:has-text("not sent, tap to try again")').first().click();
await page.waitForSelector(`.msg button:has-text("not sent, tap to try again")`, { state: 'detached', timeout: 60_000 });
await wait(`.msg:has-text("${refusedWords}")`);
await page.locator('.msgs').screenshot({ path: `${OUT}/refused-row-retried-${stamp}.png` });

// The socket error is this scene's own doing: the server is stopped on purpose for the middle half, so the browser reports
// a refused connection and reconnects when it comes back. Anything else on the console is a failure.
const unexpected = errors.filter((e) => !/WebSocket|ERR_CONNECTION_REFUSED|Failed to load resource/i.test(e));
assert.deepEqual(unexpected, [], 'the page reported errors: ' + unexpected.join(' | '));
await browser.close();
await stopServer();
console.log(`frames: waiting-row-${stamp}.png unprepared-row-shown-${stamp}.png unprepared-row-discarded-${stamp}.png refused-row-shown-${stamp}.png refused-row-retried-${stamp}.png`);
