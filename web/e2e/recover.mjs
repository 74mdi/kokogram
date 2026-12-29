// Password recovery, through the UI, with a phrase this harness makes and never prints: register an account, read
// its 12 words off the screen, sign out, watch a wrong phrase get refused, then come back in with the real one and a
// new password. Run like e2e/chat.mjs: a server on KOKOGRAM_E2E_SERVER and the built site on KOKOGRAM_E2E_SITE.
import { chromium } from 'playwright-core';
import assert from 'node:assert/strict';

const SERVER = process.env.KOKOGRAM_E2E_SERVER ?? 'http://127.0.0.1:18090';
const SITE = process.env.KOKOGRAM_E2E_SITE ?? 'http://127.0.0.1:4173';
const tag = Math.random().toString(36).slice(2, 8);
const who = 'rec' + tag;
const WAIT_MS = 60_000;

const browser = await chromium.launch({ executablePath: process.env.CHROME ?? '/usr/bin/google-chrome', args: ['--no-sandbox'] });
const ctx = await browser.newContext({ viewport: { width: 1000, height: 720 } });
await ctx.addInitScript((s) => localStorage.setItem('kokogram.server', s), SERVER);
const p = await ctx.newPage();

async function wait(selector, opts = {}) {
  try {
    await p.waitForSelector(selector, { timeout: WAIT_MS, ...opts });
  } catch {
    const text = await p.evaluate(() => document.body.innerText).catch(() => '(could not read the page)');
    console.error(`timed out waiting for: ${selector}`);
    console.error(`the page held:\n${text.slice(0, 3000)}`);
    throw new Error('timed out waiting for ' + selector);
  }
}

// Signing out asks first now, and the click that means it is the second one: the first opens a panel that names the loss.
async function signOut() {
  await p.click('text=Sign out ' + who);
  await p.click('text=Sign out and forget');
}

try {
  await p.goto(SITE + '/app/');
  await p.click('text=Create an account');
  await p.fill('input[name=username]', who);
  await p.fill('input[name=password]', 'password123');
  await p.click('button.primary');
  await wait('text=Save your recovery phrase');

  // The words live one per list item. Reading the panel's text instead picks up its labels, which is a wrong
  // phrase and gets refused - the failure that taught this harness where the words are.
  const words = (await p.locator('.phrase ol li span').allInnerTexts()).map((w) => w.trim()).filter(Boolean);
  assert.equal(words.length, 12, `expected 12 recovery words, got ${words.length}`);
  const phrase = words.join(' ');

  await p.check('input[type=checkbox]');
  await p.click('button.primary');
  await wait('.shell');
  await signOut();
  await wait('button:has-text("Forgot your password?")');

  // A wrong phrase is refused, with a sentence that says what is wrong and nothing about the account.
  await p.click('button:has-text("Forgot your password?")');
  await p.fill('input[name=username]', who);
  await p.fill('textarea[name=phrase]', words.slice(0, 11).join(' '));
  await p.fill('input[name=password]', 'newpassword456');
  await p.click('button:has-text("Recover account")');
  await wait('text=not a valid recovery phrase');
  assert.ok(!(await p.locator('.shell').count()), 'a wrong phrase must not sign anyone in');

  // The real phrase and a new password bring the account back.
  await p.fill('textarea[name=phrase]', phrase);
  await p.fill('input[name=password]', 'newpassword456');
  await p.click('button:has-text("Recover account")');
  await wait('.shell');
  assert.match(await p.locator('text=Sign out').first().innerText(), new RegExp('Sign out ' + who), 'signed in as the recovered account');

  // And the new password is the one that works from now on.
  await signOut();
  await wait('button:has-text("Forgot your password?")');
  await p.fill('input[name=username]', who);
  await p.fill('input[name=password]', 'newpassword456');
  await p.click('button:has-text("Sign in")');
  await wait('.shell');
  console.log('recovery: phrase refused when wrong, account restored with the right one, new password works');
} finally {
  await browser.close();
}
