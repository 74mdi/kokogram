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
    env: { ...process.env, KOKOGRAM_CORS_ORIGIN: SITE, KOKOGRAM_BIND: SERVER.replace('http://', ''), KOKOGRAM_DB: DB },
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
const page = await browser.newPage({ viewport: { width: 900, height: 700 } });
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

await page.goto(SITE + '/app/');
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

assert.deepEqual(errors, [], 'the page reported errors: ' + errors.join(' | '));
await browser.close();
await stopServer();
console.log(`frames: waiting-row-${stamp}.png unprepared-row-shown-${stamp}.png unprepared-row-discarded-${stamp}.png`);
