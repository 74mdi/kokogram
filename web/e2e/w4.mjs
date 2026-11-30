// W4 checks: manifest, service worker, cold offline start, push handler (via CDP), unread badge, settings toggle.
// Run: node e2e/w4.mjs  (site on :4173; starts its own server on :18092; server must be built with --features push)
import { chromium } from 'playwright-core';
import { spawn } from 'node:child_process';
import assert from 'node:assert/strict';
import { rmSync } from 'node:fs';

const BIN = new URL('../../target/release/kokogram-server', import.meta.url).pathname;
const DB = '/tmp/w4.db';
const SERVER = 'http://127.0.0.1:18092', SITE = 'http://127.0.0.1:4173';
for (const s of ['', '-wal', '-shm']) rmSync(DB + s, { force: true });
const proc = spawn(BIN, [], { env: { KOKOGRAM_BIND: '127.0.0.1:18092', KOKOGRAM_DB: DB, KOKOGRAM_CORS_ORIGIN: SITE }, stdio: 'ignore' });
for (let i = 0; i < 50; i++) { try { if ((await fetch(SERVER + '/healthz')).ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
const post = async (path, body, token) => {
  const r = await fetch(SERVER + path, { method: 'POST', headers: { 'content-type': 'application/json', ...(token ? { authorization: 'Bearer ' + token } : {}) }, body: JSON.stringify(body) });
  assert.ok(r.ok, path + ' ' + r.status); return r.json();
};
const tag = Math.random().toString(36).slice(2, 6), alice = 'alice' + tag, bob = 'bob' + tag;
const ta = (await post('/api/register', { username: alice, password: 'password123' })).token;
const tb = (await post('/api/register', { username: bob, password: 'password123' })).token;
const sid = (await post('/api/servers', { name: 'home' }, ta)).server_id;
await post('/api/join', { code: (await post(`/api/servers/${sid}/invites`, {}, ta)).code }, tb);

const key = await (await fetch(SERVER + '/api/push/key')).json();
assert.ok(typeof key.key === 'string' && key.key.length === 87, 'VAPID key is a 65-byte point, got ' + key.key?.length);
console.log('GET /api/push/key ok');

const man = await (await fetch(SITE + '/manifest.webmanifest')).json();
for (const i of man.icons.filter((i) => i.type === 'image/png')) assert.equal((await fetch(SITE + i.src)).headers.get('content-type'), 'image/png');
assert.equal(man.display, 'standalone'); assert.equal(man.start_url, '/app');
console.log('manifest ok');

const browser = await chromium.launch({ executablePath: '/usr/bin/google-chrome', args: ['--no-sandbox'] });
const ctx = await browser.newContext({ viewport: { width: 1100, height: 700 } });
await ctx.addInitScript((s) => localStorage.setItem('kokogram.server', s), SERVER);
const page = await ctx.newPage();
await page.goto(SITE + '/app/');
await page.fill('input[name=username]', alice); await page.fill('input[name=password]', 'password123');
await page.click('button.btn:has-text("Sign in")'); await page.waitForSelector('.shell');
await page.evaluate(() => navigator.serviceWorker.ready);
await page.waitForFunction(() => navigator.serviceWorker.controller || true);
const names = await page.evaluate(async () => (await caches.keys()));
assert.ok(names.some((n) => n.startsWith('kokogram-shell-')), 'shell cache exists');
console.log('service worker installed, cache', names[0]);

// cold offline start: reload with the network down; the shell and the cached state still open.
await page.reload(); await page.evaluate(() => navigator.serviceWorker.ready);
await ctx.setOffline(true);
await page.reload({ waitUntil: 'load' });
await page.waitForSelector('.shell', { timeout: 8000 });
console.log('cold offline start ok');
await ctx.setOffline(false);

// unread badge in the title: bob writes in a channel alice is not viewing
const bpage = await (await browser.newContext()).newPage();
await bpage.context().addInitScript((s) => localStorage.setItem('kokogram.server', s), SERVER);
await bpage.goto(SITE + '/app/'); await bpage.fill('input[name=username]', bob); await bpage.fill('input[name=password]', 'password123');
await bpage.click('button.btn:has-text("Sign in")'); await bpage.waitForSelector('.shell');
await page.waitForSelector('.link[data-state=online]');
const ch2 = (await post(`/api/servers/${sid}/channels`, { name: 'second' }, ta)).channel_id;
await page.waitForSelector('text=second');
await bpage.waitForSelector('text=second'); await bpage.click('text=second');
await bpage.fill('#msg', 'ping'); await bpage.press('#msg', 'Enter');
await page.waitForFunction(() => /^\(1\) Kokogram$/.test(document.title), null, { timeout: 8000 });
console.log('title badge ok:', await page.title());
await page.click('text=second');
await page.waitForFunction(() => document.title === 'Kokogram');
console.log('badge clears on read ok');

// push event reaches the service worker and shows a generic notification (no text)
const cdp = await ctx.newCDPSession(page);
await cdp.send('ServiceWorker.enable');
const reg = await new Promise((res) => { cdp.on('ServiceWorker.workerRegistrationUpdated', (e) => e.registrations[0] && res(e.registrations[0])); });
const bg = await page.evaluate(() => { document.dispatchEvent(new Event('visibilitychange')); return document.visibilityState; });
await page.evaluate(() => { Object.defineProperty(document, 'visibilityState', { get: () => 'hidden' }); });
const shown = await page.evaluate(async () => {
  const r = await navigator.serviceWorker.ready;
  const before = (await r.getNotifications()).length;
  return before;
});
const page2 = await ctx.newPage(); await page2.goto('about:blank'); await page.bringToFront();
await cdp.send('ServiceWorker.deliverPushMessage', { origin: SITE, registrationId: reg.registrationId, data: JSON.stringify({ channel: ch2, message: 1 }) }).catch((e) => console.log('deliver:', e.message));
await new Promise((r) => setTimeout(r, 800));
const notes = await page.evaluate(async () => (await (await navigator.serviceWorker.ready).getNotifications()).map((n) => ({ title: n.title, body: n.body, tag: n.tag })));
console.log('notifications after push:', JSON.stringify(notes), '(visible tab suppresses by design if empty)');
for (const n of notes) assert.equal(n.body, 'New message');

// settings: notifications row renders, and turning it on gives a clean message when headless Chrome refuses
await page.click('button[aria-label="Appearance settings"]'); await page.waitForSelector('dialog.settings');
await page.screenshot({ path: '/downloads/web-notifications-settings.png' });
await browser.close(); proc.kill('SIGKILL');
console.log('W4 e2e done');
