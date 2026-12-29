// Two devices on one account: the second one is told, once, that the account has another, and the picture proves it.
//
// What is checked: the words on the new device, that dismissing it keeps it dismissed across a reload, and that a third
// device later is still told (the mark is kept per device, not once for the whole account). What is not proved: that the
// line reads well to a person, only that it is there, says the right thing and goes away when asked.
import { chromium } from 'playwright-core';
import { mkdirSync } from 'node:fs';
import { spawn } from 'node:child_process';

const SERVER = process.env.KOKOGRAM_E2E_SERVER ?? 'http://127.0.0.1:18098';
const SITE = process.env.KOKOGRAM_E2E_SITE ?? 'http://127.0.0.1:4181';
const DB = process.env.KOKOGRAM_DB ?? '/tmp/devices.db';
const OUT = process.env.KOKOGRAM_SHOTS ?? 'shots';
const NOTICE =
  'Another device is signed in to this account. Messages sent to that device are not copied here, so if you no longer have it, some of them may never reach you.';
const tag = Math.random().toString(36).slice(2, 7);
mkdirSync(OUT, { recursive: true });

// The script owns the server: each device is a fresh browser context against one server, and the account has to survive
// every context or there is nothing to be a second device of.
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

function context() {
  return browser.newContext({ viewport: { width: 900, height: 700 } }).then(async (ctx) => {
    await ctx.addInitScript((s) => localStorage.setItem('kokogram.server', s), SERVER);
    return ctx;
  });
}

const user = `d${tag}`;

async function create() {
  const ctx = await context();
  const page = await ctx.newPage();
  await page.goto(SITE + '/app/');
  await page.click('text=Create an account');
  await page.fill('input[name=username]', user);
  await page.fill('input[name=password]', 'password123');
  await page.click('button.primary');
  await page.waitForSelector('text=Save your recovery phrase', { timeout: 20000 });
  await page.check('input[type=checkbox]');
  await page.click('button.primary');
  await page.waitForSelector('.shell', { timeout: 20000 });
  return { ctx, page };
}

async function signIn() {
  const ctx = await context();
  const page = await ctx.newPage();
  await page.goto(SITE + '/app/');
  await page.fill('input[name=username]', user);
  await page.fill('input[name=password]', 'password123');
  await page.click('button.primary');
  await page.waitForSelector('.shell', { timeout: 20000 });
  return { ctx, page };
}

// Only the device line counts: the same sidebar carries the app's other notices, and a test that grabbed whichever one
// came first would pass on the wrong sentence.
const notice = (page) => page.evaluate(() => {
  const hit = [...document.querySelectorAll('nav.chans .announce p')]
    .find((e) => e.textContent.includes('device is signed in to this account'));
  return hit ? hit.textContent.trim() : null;
});
const dismiss = (page) => page.locator('nav.chans .announce', { hasText: 'device is signed in' }).locator('button.mini');

// The account's first device is the old one: nothing to be told about, because it is the only device.
const one = await create();
await one.page.waitForTimeout(1000);
check((await notice(one.page)) === null, 'the first device on a new account is told nothing', String(await notice(one.page)));

// A second device signs in: this is the device that has to hear it.
const two = await signIn();
await two.page.waitForSelector('nav.chans .announce p:has-text("device is signed in")', { timeout: 20000 });
const said = await notice(two.page);
check(said === NOTICE, 'the second device is told, in the same words as the rule', String(said));
await two.page.locator('nav.chans').screenshot({ path: `${OUT}/devices-1-new-device.png` });

// Dismissed means dismissed: a reload is the cheapest way to prove the mark was kept.
await dismiss(two.page).click();
await two.page.waitForFunction(() => ![...document.querySelectorAll('nav.chans .announce p')].some((e) => e.textContent.includes('device is signed in')), null, { timeout: 10000 });
await two.page.reload();
await two.page.waitForSelector('.shell', { timeout: 20000 });
await two.page.waitForTimeout(1500);
check((await notice(two.page)) === null, 'and it does not come back on the next launch', String(await notice(two.page)));

// A third device is a new device too: the mark belongs to the device, not to the account.
const three = await signIn();
await three.page.waitForSelector('nav.chans .announce p:has-text("device is signed in")', { timeout: 20000 });
check((await notice(three.page)) === NOTICE, 'a third device is told as well, because it has never been told', String(await notice(three.page)));

await browser.close();
await stopServer();
console.log(failures === 0 ? 'all device notice checks passed' : `${failures} device notice check(s) failed`);
process.exit(failures === 0 ? 0 : 1);
