// Drives the alert a background tab draws for a message in a chat that is not open.
//
// Two things about this browser have to stand in, and both are named in the cell this feeds: headless
// Chromium has no notifier to draw a bubble, and no way to send a page behind another window. So the
// harness replaces `Notification` with one that records what the client asked for and reports permission
// as granted, and it makes `document.visibilityState` say "hidden" while `__hidden` is true.
//
// What is proved: the client's own decision (on, not in front of the person), that a muted chat raises nothing even
// from behind, the title and the body it hands the browser, that the settings change both, and that the click it
// installs opens the chat. What is not proved: how the bubble looks, or that a real window manager puts it anywhere.
import { chromium } from 'playwright-core';

const SERVER = process.env.KOKOGRAM_E2E_SERVER ?? 'http://127.0.0.1:18090';
const SITE = process.env.KOKOGRAM_E2E_SITE ?? 'http://127.0.0.1:4173';
const tag = Math.random().toString(36).slice(2, 7);
const browser = await chromium.launch({ executablePath: process.env.CHROME ?? '/usr/bin/google-chrome', args: ['--no-sandbox'] });

let failures = 0;
function check(ok, what, detail = '') {
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}${detail ? ` - ${detail}` : ''}`);
  if (!ok) failures++;
}

async function account(name, stub = false) {
  const ctx = await browser.newContext({ viewport: { width: 900, height: 700 } });
  await ctx.addInitScript((s) => localStorage.setItem('kokogram.server', s), SERVER);
  if (stub) await ctx.addInitScript(notifierStub);
  const page = await ctx.newPage();
  page.on('console', (m) => m.type() === 'warning' && console.log(`[${name}] ${m.text()}`));
  await page.goto(SITE + '/app/');
  await page.click('text=Create an account');
  await page.fill('input[name=username]', name);
  await page.fill('input[name=password]', 'password123');
  await page.click('button.primary');
  try {
    await page.waitForSelector('text=Save your recovery phrase', { timeout: 15000 });
  } catch {
    // The commonest reason by far: this server has already made its five accounts for this address.
    const body = ((await page.textContent('body')) ?? '').replace(/\s+/g, ' ').slice(0, 200);
    throw new Error(`${name}: sign-up never reached the recovery phrase, so this needs its own server: ${body}`);
  }
  await page.check('input[type=checkbox]');
  await page.click('button.primary');
  await page.waitForSelector('.shell');
  return page;
}

// Runs in the page before any of the app's own code: the notifier, the permission and the tab state.
function notifierStub() {
  window.__notes = [];
  window.__hidden = true;
  Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => (window.__hidden ? 'hidden' : 'visible') });
  Object.defineProperty(document, 'hidden', { configurable: true, get: () => !!window.__hidden });
  class RecordingNotification {
    static permission = 'granted';
    static requestPermission = () => Promise.resolve('granted');
    constructor(title, options) {
      this.title = title;
      this.options = options ?? {};
      this.onclick = null;
      window.__notes.push({ title, body: this.options.body ?? '', tag: this.options.tag ?? '' });
      window.__last = this;
    }
    close() {}
  }
  Object.defineProperty(window, 'Notification', { configurable: true, writable: true, value: RecordingNotification });
}

const notes = (page) => page.evaluate(() => (window.__notes ?? []).length);
const lastNote = (page) => page.evaluate(() => window.__notes[window.__notes.length - 1] ?? null);
const send = async (page, text) => {
  await page.fill('#msg', text);
  await page.press('#msg', 'Enter');
};

const a = `n${tag}a`;
const b = `n${tag}b`;
const c = `n${tag}c`;

const pa = await account(a, true);
const pb = await account(b);
const pc = await account(c);

// A conversation with c, so that after a reload there is a second chat to sit in while b writes.
await pc.click('text=New chat');
await pc.fill('#dmq', a);
await pc.click(`.pick button:has-text("${a}")`);
await pc.waitForSelector(`.top h1:has-text("${a}")`);
await send(pc, 'hello from c');
await pa.waitForSelector(`.chan:has-text("${c}")`, { timeout: 20000 });
await pa.waitForFunction(() => (window.__notes ?? []).length > 0, null, { timeout: 20000 }).catch(() => {});
const newcomer = await lastNote(pa);
check((await notes(pa)) === 1, 'a message from someone new raises one alert while no chat is open');
check(newcomer?.title === c && newcomer?.body === 'hello from c', 'that alert names the sender and the message', JSON.stringify(newcomer));

// bob starts his own conversation and writes into it.
await pb.click('text=New chat');
await pb.fill('#dmq', a);
await pb.click(`.pick button:has-text("${a}")`);
await pb.waitForSelector(`.top h1:has-text("${a}")`);
await send(pb, 'are you there?');
await pa.waitForSelector(`.chan:has-text("${b}")`, { timeout: 20000 });
await pa.waitForFunction(() => (window.__notes ?? []).length > 1, null, { timeout: 20000 }).catch(() => {});
const first = await lastNote(pa);
check((await notes(pa)) === 2, 'the second conversation alerts once too');
check(first?.title === b, 'the alert is titled with the sender', JSON.stringify(first?.title));
check(first?.body === 'are you there?', 'the alert carries the message', JSON.stringify(first?.body));
check(/^kokogram-chat-\d+$/.test(first?.tag ?? ''), 'the alert is tagged with the chat', first?.tag);

// The click the client installed: the tab comes forward and the conversation opens.
await pa.evaluate(() => window.__last?.onclick?.());
await pa.waitForSelector(`.top h1:has-text("${b}")`, { timeout: 10000 });
await pa.waitForSelector('.msg:has-text("are you there?")', { timeout: 10000 });
check(true, 'tapping the alert opens that conversation');

// Hiding the text, from the settings control the person would use.
await pa.click('button.chan:has-text("Settings")');
await pa.waitForSelector('dialog.settings');
await pa.click('dialog.settings button:has-text("New message only")');
await pa.waitForSelector('dialog.settings button[aria-pressed="true"]:has-text("New message only")');
check(true, 'the settings let the person choose a New message only alert');
await pa.keyboard.press('Escape');

// A reload leaves the app on one conversation of its own choosing, so pick the other one by hand.
await pa.reload();
await pa.waitForSelector('.shell');
await pa.click(`.chan:has-text("${c}")`);
await pa.waitForSelector(`.top h1:has-text("${c}")`);

const before = await notes(pa);
await send(pb, 'second one');
await pa.waitForFunction((n) => (window.__notes ?? []).length > n, before, { timeout: 20000 }).catch(() => {});
const hidden = await lastNote(pa);
check((await notes(pa)) === before + 1, 'hiding the text still alerts once');
check(hidden?.title === 'New message' && hidden?.body === '', 'the alert says New message and nothing else', JSON.stringify(hidden));

// In front of the person: the row, the preview and the count in the title already say it.
await pa.evaluate(() => (window.__hidden = false));
const seen = await notes(pa);
await send(pb, 'third one');
await pa.waitForSelector(`.chan:has-text("${b}") small:has-text("third one")`, { timeout: 20000 }).catch(() => {});
await pa.waitForTimeout(1500);
check((await notes(pa)) === seen, 'nothing is raised while the tab is in front of the person');

// Muted: the switch is about sound, so the notification is never raised for that chat - decided where the alert is
// raised, the way the core decides it for the phone and the desktop, rather than by the screen that draws it.
const muteChat = async (row, label) => {
  await pa.click(`.chan:has-text("${row}")`);
  await pa.waitForSelector(`.top h1:has-text("${row}")`);
  await pa.click('button[aria-label="More chat actions"]');
  await pa.click(`.top-menu button:has-text("${label}")`);
  await pa.click(`.chan:has-text("${c}")`);
  await pa.waitForSelector(`.top h1:has-text("${c}")`);
};
await pa.evaluate(() => (window.__hidden = true));
await muteChat(b, 'Mute chat');
await pa.waitForSelector(`.chan:has-text("${b}") em.flag[title="Muted"]`, { timeout: 10000 });
const quiet = await notes(pa);
await send(pb, 'while muted');
await pa.waitForTimeout(2500);
check((await notes(pa)) === quiet, 'a muted chat raises nothing, even from behind');
// Unmuted again, so the silence above is the mute and the next check still has a working alert to turn off.
await muteChat(b, 'Unmute chat');
await pa.waitForSelector(`.chan:has-text("${b}") em.flag[title="Muted"]`, { state: 'detached', timeout: 10000 });
const back = await notes(pa);
await send(pb, 'after unmute');
await pa.waitForFunction((n) => (window.__notes ?? []).length > n, back, { timeout: 20000 }).catch(() => {});
check((await notes(pa)) === back + 1, 'unmuting brings the alert back, so the silence was the mute');

// Turned off: nothing at all, even from behind.
await pa.evaluate(() => (window.__hidden = true));
await pa.click('button.chan:has-text("Settings")');
await pa.waitForSelector('dialog.settings');
await pa.click('dialog.settings button:has-text("On, tap to turn off")');
await pa.waitForSelector('dialog.settings button:has-text("Turn on")');
await pa.keyboard.press('Escape');
const off = await notes(pa);
await send(pb, 'fourth one');
await pa.waitForTimeout(2500);
check((await notes(pa)) === off, 'turned off, nothing is raised');

await browser.close();
console.log(failures === 0 ? 'all notification checks passed' : `${failures} notification check(s) failed`);
process.exit(failures === 0 ? 0 : 1);
