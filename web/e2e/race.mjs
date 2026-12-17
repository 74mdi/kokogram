// Widens the window for the first-message race on purpose: several pairs sign up at once and the
// sender fires the instant the receiver's session is up, so a race between publishing the bundle,
// saving the identity and accepting the first message has somewhere to happen.
import { chromium } from 'playwright-core';

const SERVER = process.env.KOKOGRAM_E2E_SERVER ?? 'http://127.0.0.1:18090';
const SITE = process.env.KOKOGRAM_E2E_SITE ?? 'http://127.0.0.1:4173';
const PAIRS = Number(process.env.PAIRS ?? 3);
const tag = Math.random().toString(36).slice(2, 7);
const browser = await chromium.launch({ executablePath: process.env.CHROME ?? '/usr/bin/google-chrome', args: ['--no-sandbox'] });

async function account(name) {
  const ctx = await browser.newContext({ viewport: { width: 900, height: 700 } });
  await ctx.addInitScript((s) => localStorage.setItem('kokogram.server', s), SERVER);
  const page = await ctx.newPage();
  page.on('console', (m) => m.type() === 'warning' && m.text().includes('could not open') && console.log(`[${name}] ${m.text()}`));
  await page.goto(SITE + '/app/');
  await page.click('text=Create an account');
  await page.fill('input[name=username]', name);
  await page.fill('input[name=password]', 'password123');
  await page.click('button.primary');
  await page.waitForSelector('text=Save your recovery phrase');
  await page.check('input[type=checkbox]');
  await page.click('button.primary');
  await page.waitForSelector('.shell');
  return page;
}

const runs = [];
for (let i = 0; i < PAIRS; i++) {
  const a = `a${tag}${i}`, b = `b${tag}${i}`;
  runs.push((async () => {
    // Sign-ups one at a time: the server rate-limits a burst, and the race we are after is the
    // first message, not eight registrations at once.
    const pa = await account(a);
    const pb = await account(b);
    await pb.click('text=New chat');
    await pb.fill('#dmq', a);
    await pb.click(`.pick button:has-text("${a}")`);
    await pb.waitForSelector(`.top h1:has-text("${a}")`);
    const t0 = Date.now();
    await pb.fill('#msg', 'first');
    await pb.press('#msg', 'Enter');
    await pa.waitForSelector(`.chan:has-text("${b}")`, { timeout: 20000 });
    await pa.click(`.chan:has-text("${b}")`);
    const outcome = await Promise.race([
      pa.waitForSelector('.msg:has-text("first")', { timeout: 20000 }).then(() => 'arrived'),
      pa.waitForSelector('text=could not be decrypted', { timeout: 20000 }).then(() => 'DECRYPT-FAILED'),
    ]).catch(() => 'timed out');
    return `${b} -> ${a}: ${outcome} after ${Date.now() - t0}ms`;
  })());
}
const results = await Promise.allSettled(runs);
for (const r of results) console.log(r.status === 'fulfilled' ? r.value : 'error: ' + r.reason?.message);
await browser.close();
