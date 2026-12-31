// Two real browsers, the real Bun server, the built site. Everything goes through the UI: create two accounts,
// open a chat, send, receive, reply, edit, delete, compare safety numbers and reload with keys intact.
// Run: KOKOGRAM_CORS_ORIGIN=http://127.0.0.1:4173 KOKOGRAM_BIND=127.0.0.1:18090 bun ../server/src/main.ts, `npx vite preview --host 127.0.0.1 --port 4173`, then `node e2e/chat.mjs`.
import { chromium } from 'playwright-core';
import assert from 'node:assert/strict';

const SERVER = process.env.KOKOGRAM_E2E_SERVER ?? 'http://127.0.0.1:18090';
const SITE = process.env.KOKOGRAM_E2E_SITE ?? 'http://127.0.0.1:4173';
const tag = Math.random().toString(36).slice(2, 8);
const alice = 'alice' + tag, bob = 'bob' + tag, cy = 'cy' + tag;

const browser = await chromium.launch({ executablePath: process.env.CHROME ?? '/usr/bin/google-chrome', args: ['--no-sandbox'] });

// A slow runner once failed this suite on a 30 second wait, and the log said only what was missing.
// Waits are longer now, and a timeout prints what the page actually held, so the next failure says
// whether it was timing or a message that never arrived.
const WAIT_MS = 60_000;
/** Every page this run opened, so a timeout can say what each side of the conversation actually held. */
const opened = [];
async function wait(page, selector, opts = {}) {
  try {
    // The options matter: several waits below ask for a row to be gone, and a helper that ignored the options
    // would wait for that same row to appear, which passes only while it is still there and then hangs.
    await page.waitForSelector(selector, { timeout: WAIT_MS, ...opts });
  } catch (e) {
    const text = await page.evaluate(() => document.body.innerText).catch(() => '(could not read the page)');
    console.error(`timed out after ${WAIT_MS}ms waiting for: ${selector}`);
    console.error(`the page held:\n${text.slice(0, 4000)}`);
    // Which chat rows are in the DOM, how big they are, and whether the page thinks it is connected. A row that
    // is present but zero-sized is a different bug from a row that is missing, and this says which.
    const rows = await page
      .evaluate(() => ({
        rows: [...document.querySelectorAll('.chan')].map((el) => {
          const r = el.getBoundingClientRect();
          return { text: (el.innerText || '').replace(/\n/g, ' | ').slice(0, 80), w: Math.round(r.width), h: Math.round(r.height), display: getComputedStyle(el).display, visibility: getComputedStyle(el).visibility };
        }),
        link: document.querySelector('.conn, .pill, [class*=conn]')?.textContent ?? '',
      }))
      .catch(() => null);
    console.error('chat rows: ' + JSON.stringify(rows));
    for (const { name, page: p } of opened) {
      const held = await p.evaluate(() => document.body.innerText).catch(() => '(gone)');
      console.error(`--- ${name} held:\n${held.slice(0, 1500)}`);
    }
    throw e;
  }
}
const errors = [];
/**
 * Every request the server refused with 429, with its URL and the limiter's own words. A console error that says only
 * "429 (Too Many Requests)" cannot tell a rate limit that is too tight from a client that asks too often, and a suite
 * that trips the limiter with its own signups is a different problem from one that does not.
 */
const throttled = [];

async function open(name) {
  const ctx = await browser.newContext({ viewport: { width: 1200, height: 800 } });
  await ctx.addInitScript((s) => localStorage.setItem('kokogram.server', s), SERVER);
  const page = await ctx.newPage();
  page.on('pageerror', (e) => errors.push(name + ': ' + e));
  page.on('console', (m) => m.type() === 'error' && errors.push(name + ': ' + m.text()));
  page.on('response', (r) => {
    if (r.status() !== 429) return;
    r.text()
      .then((body) => throttled.push(`${name}: ${r.request().method()} ${r.url()} -> 429 ${body.slice(0, 200)}`))
      .catch(() => throttled.push(`${name}: ${r.request().method()} ${r.url()} -> 429 (body unreadable)`));
  });
  await page.goto(SITE + '/app/');
  await page.click('text=Create an account');
  await page.fill('input[name=username]', name);
  await page.fill('input[name=password]', 'password123');
  await page.click('button.primary');
  // A new account sees its recovery phrase first.
  await wait(page, 'text=Save your recovery phrase');
  assert.equal(await page.locator('.phrase li').count(), 12);
  await page.check('input[type=checkbox]');
  await page.click('button.primary');
  await wait(page, '.shell');
  opened.push({ name, page });
  return page;
}

const pa = await open(alice);
const pb = await open(bob);

await pa.click('text=New chat');
await pa.fill('#dmq', bob);
await pa.click(`.pick button:has-text("${bob}")`);
await wait(pa, '.top h1:has-text("' + bob + '")');

await pa.fill('#msg', 'hello bob, this is **encrypted**');
await pa.press('#msg', 'Enter');
await wait(pa, '.msg:has-text("hello bob, this is")');

// Bob's chat list learns about the chat from the server, then the message arrives.
await wait(pb, `.chan:has-text("${alice}")`);
await pb.click(`.chan:has-text("${alice}")`);
await wait(pb, '.msg:has-text("hello bob, this is")');
assert.equal(await pb.locator('.msg .text strong').first().textContent(), 'encrypted');

await pb.fill('#msg', 'hi alice');
await pb.press('#msg', 'Enter');
await wait(pa, '.msg:has-text("hi alice")');

// Bob has the chat open, so Alice's message is read on his side and the receipt comes back to her.
await wait(pa, '.msg .ed:has-text("read")');

// Edit and delete from Alice's side show up on Bob's.
const mine = pa.locator('.msg', { hasText: 'hello bob' });
await mine.hover();
await mine.locator('button[aria-label="Edit message"]').click();
await pa.fill('#msg', 'hello bob, edited');
await pa.press('#msg', 'Enter');
await wait(pb, '.msg:has-text("hello bob, edited")');
const edited = pa.locator('.msg', { hasText: 'hello bob, edited' });
await edited.hover();
await edited.locator('button[aria-label="Delete message"]').click();
// The delete holds for a moment, so a mistap can be taken back. Undo it first and check Bob still has the message.
await wait(pa, 'p.held');
await pa.click('p.held button:has-text("undo")');
await wait(pa, '.msgs:not(:has(p.held))');
if ((await pb.locator('.msgs').innerText()).includes('message deleted')) throw new Error('undo sent the delete anyway');
await edited.hover();
await edited.locator('button[aria-label="Delete message"]').click();
await wait(pb, '.msg:has-text("message deleted")');

// Safety numbers match on both sides.
const number = async (p) => {
  await p.click('button[aria-label="Safety number"]');
  const t = (await p.locator('.safety').first().textContent()).trim();
  await p.keyboard.press('Escape');
  return t;
};
const na = await number(pa), nb = await number(pb);
assert.match(na, /^(\d{5} ?){12}$/);
assert.equal(na, nb);

// A reload keeps the keys and the history: Bob can still decrypt a new message.
await pb.reload();
await wait(pb, '.shell');
// The queue-seal line says nothing when the queue is sealed, and that silence is the half a browser can be in: the store
// seals as it writes, so the state the line is for cannot be reached here without staging a failure. This asserts the
// half that is real - a normal session says nothing - so a line that was always on would fail here.
const queueLines = await pb.evaluate(() => [...document.querySelectorAll('nav.chans .announce p')].filter((e) => e.textContent.includes('could not seal the messages')).length);
assert.equal(queueLines, 0, 'a sealed queue must say nothing about sealing');
await pa.fill('#msg', 'after your reload');
await pa.press('#msg', 'Enter');
await pb.click(`.chan:has-text("${alice}")`);
await wait(pb, '.msg:has-text("after your reload")');
await wait(pb, '.msg:has-text("hi alice")');

// A picture goes through the page's own resize and re-encode, is sealed, and draws on the other side.
await pa.setInputFiles('input[type=file]', new URL('./picture.png', import.meta.url).pathname);
await wait(pa, 'img[alt="Selected for sending"]');
await pa.fill('#msg', 'a picture');
await pa.press('#msg', 'Enter');
await pb.click(`.chan:has-text("${alice}")`);
await wait(pb, '.msg img.pic');
const shape = await pb.locator('.msg img.pic').first().evaluate((i) => ({ ok: i.complete && i.naturalWidth > 0, w: i.naturalWidth, h: i.naturalHeight, src: i.src.slice(0, 15) }));
assert.ok(shape.ok && shape.w === 1280 && shape.h === 720, JSON.stringify(shape));
await wait(pb, '.msg:has-text("a picture")');

// The list shows the newest message, and pin, mute and archive stick.
await wait(pb, `.chan:has-text("${alice}"):has-text("a picture")`);
await pb.click(`.chan:has-text("${alice}")`);
await pb.getByRole('button', { name: 'More chat actions' }).click();
await pb.getByRole('menuitem', { name: 'Pin chat', exact: true }).click();
await wait(pb, `.chan:has-text("${alice}") .flag:has-text("pin")`);
await pb.getByRole('button', { name: 'More chat actions' }).click();
await pb.getByRole('menuitem', { name: 'Mute chat', exact: true }).click();
await wait(pb, `.chan:has-text("${alice}") .flag:has-text("muted")`);
await pb.getByRole('button', { name: 'More chat actions' }).click();
await pb.getByRole('menuitem', { name: 'Archive chat', exact: true }).click();
await wait(pb, '.chan:has-text("Archived (1)")');
await pb.click('.chan:has-text("Archived (1)")');
await pb.click('button.mini:has-text("Restore")');
await wait(pb, `.chan[aria-current]:has-text("${alice}")`);

// A profile picture is cropped to 128 px, sealed, and shows up beside Alice's name on Bob's side.
await pa.click('.chan:has-text("Settings")');
await pa.setInputFiles('dialog input[type=file]', new URL('./picture.png', import.meta.url).pathname);
await wait(pb, `.chan:has-text("${alice}") img.avatar`);
const av = await pb.locator(`.chan:has-text("${alice}") img.avatar`).evaluate((i) => ({ ok: i.complete && i.naturalWidth > 0, w: i.naturalWidth, h: i.naturalHeight }));
assert.deepEqual(av, { ok: true, w: 128, h: 128 });
await pa.click('dialog button:has-text("Remove")');
await wait(pb, `.chan:has-text("${alice}") img.avatar`, { state: 'detached' });
await pa.keyboard.press('Escape');

// A group: Alice makes it with Bob and Cy, all three read each other, Alice removes Cy, and Cy loses the chat.
const pc = await open(cy);
await pa.click('.chan:has-text("New chat")');
await pa.click('dialog button:has-text("Make a group instead")');
await pa.fill('#gname', 'crew');
for (const n of [bob, cy]) {
  await pa.fill('#dmq', n);
  await pa.click(`dialog .pick button:has-text("${n}")`);
}
await pa.click('dialog button:has-text("Create group")');
await wait(pa, '.top h1:has-text("crew")');
await pa.fill('#msg', 'hello crew');
await pa.press('#msg', 'Enter');
for (const p of [pb, pc]) {
  await p.waitForSelector('.chan:has-text("crew")');
  await p.click('.chan:has-text("crew")');
  await p.waitForSelector('.msg:has-text("hello crew")');
}
// A mention, asserted on the field at each step rather than on the row appearing: typing @ keeps what was typed,
// Tab completes the name and leaves a space, the rest types normally, and the other account draws the name as a
// mention. This is the case that broke on the desktop when the picker took the keyboard away.
await pa.click('#msg');
await pa.type('#msg', '@bo');
assert.equal(await pa.inputValue('#msg'), '@bo', 'the field holds what was typed while the row is up');
await pa.waitForSelector(`.mentions button:has-text("@${bob}")`);
assert.equal(await pa.inputValue('#msg'), '@bo', 'the row appearing does not take the text with it');
await pa.press('#msg', 'Tab');
assert.equal(await pa.inputValue('#msg'), `@${bob} `, 'Tab completes the name and leaves a space');
await pa.type('#msg', 'look at this');
assert.equal(await pa.inputValue('#msg'), `@${bob} look at this`, 'typing carries on after the pick');
await pa.press('#msg', 'Enter');
await wait(pb, `.msg:has-text("look at this") mark.mention:has-text("${bob}")`);
await wait(pa, `.msg:has-text("look at this")`);
console.log('mention ok: the field kept the text, Tab completed the name, and the other account drew the mention');

await pc.fill('#msg', 'hi from cy');
await pc.press('#msg', 'Enter');
await wait(pa, '.msg:has-text("hi from cy")');
await wait(pb, '.msg:has-text("hi from cy")');
await pa.getByRole('button', { name: 'More chat actions' }).click();
await pa.getByRole('menuitem', { name: 'View members', exact: true }).click();
await pa.click(`dialog .member:has-text("${cy}") button:has-text("Remove")`);
// The removal has to land on the remover's own screen first. If it does not, the failure is here and not on the
// other person's client, and saying so beats waiting a minute on the far side of a request that never happened.
await pa.waitForSelector(`dialog .member:has-text("${cy}")`, { state: 'detached', timeout: WAIT_MS });
await pa.keyboard.press('Escape');
await wait(pc, '.chan:has-text("crew")', { state: 'detached' });
await pa.fill('#msg', 'cy is gone');
await pa.press('#msg', 'Enter');
await wait(pb, '.msg:has-text("cy is gone")');

// Blocking: Alice blocks Bob from his profile, the composer refuses, and unblocking puts it back.
await pa.click('.chan:has-text("' + bob + '")');
await pa.getByRole('button', { name: 'Open profile' }).click();
await pa.click('button:has-text("Block @")');
await wait(pa, 'button:has-text("Unblock @")');
await pa.getByRole('button', { name: 'Close' }).click();
await wait(pa, 'text=Their messages are refused');
assert.equal(await pa.locator('#msg').isDisabled(), true, 'the composer still sends to a blocked person');
await pa.click('button:has-text("unblock")');
await pa.waitForSelector('text=Their messages are refused', { state: 'detached' });
assert.equal(await pa.locator('#msg').isDisabled(), false, 'the composer stayed disabled after unblocking');

// A browser whose storage refuses the write. The message must not look sent and the words must come back: the send path
// answers false instead of swallowing the failure, and the composer keeps the text. Before the fix the line said
// "QuotaExceededError" and the composer was empty, which is a message that is nowhere looking like one on its way.
await pa.click('.chan:has-text("' + bob + '")');
await pa.evaluate(() => {
  const real = IDBObjectStore.prototype.put;
  window.__kokogramPut = real;
  IDBObjectStore.prototype.put = function (...a) {
    if (this.name === 'outbox') throw new DOMException('QuotaExceededError', 'QuotaExceededError');
    return real.apply(this, a);
  };
});
await pa.fill('#msg', 'this must not vanish');
await pa.press('#msg', 'Enter');
await wait(pa, 'text=This browser could not save the message, so it was not sent.');
assert.equal(await pa.locator('#msg').inputValue(), 'this must not vanish', 'the composer kept the words it could not queue');
assert.equal(await pa.evaluate(() => document.body.innerText.includes('QuotaExceededError')), false, "the browser's own name must never reach the line");
await pa.evaluate(() => { IDBObjectStore.prototype.put = window.__kokogramPut; });
await pa.fill('#msg', '');

await pa.screenshot({ path: '/tmp/kokogram-web-alice.png' });
await browser.close();
// A refusal the run caused on purpose is not a failure; anything else is, and it says which request and why.
const unexpected = errors.filter((e) => !/favicon|manifest/.test(e));
if (unexpected.length > 0) {
  console.error('requests the server refused with 429:\n' + (throttled.join('\n') || '(none recorded)'));
}
assert.deepEqual(unexpected, []);
// Printed on a green run as well, not only when the assertion fails: a limiter that fired and was retried leaves no
// trace otherwise, and "not reproduced in two runs" is only worth something if the runs would have said so.
console.log(`429s recorded: ${throttled.length}`);
for (const t of throttled) console.log('  ' + t);
console.log('web e2e ok');
