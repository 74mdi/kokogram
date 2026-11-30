// Appearance sync: change it on device A, device B (same account) follows live; a fresh login picks it up; REST rejects junk.
// Run: node e2e/sync.mjs (site on :4173; starts its own server on :18093)
import { chromium } from 'playwright-core';
import { spawn } from 'node:child_process';
import assert from 'node:assert/strict';
import { rmSync } from 'node:fs';
const BIN = new URL('../../target/release/kokogram-server', import.meta.url).pathname;
const DB = '/tmp/sync.db', SERVER = 'http://127.0.0.1:18093', SITE = 'http://127.0.0.1:4173';
for (const s of ['', '-wal', '-shm']) rmSync(DB + s, { force: true });
const proc = spawn(BIN, [], { env: { KOKOGRAM_BIND: '127.0.0.1:18093', KOKOGRAM_DB: DB, KOKOGRAM_CORS_ORIGIN: SITE }, stdio: 'ignore' });
for (let i = 0; i < 50; i++) { try { if ((await fetch(SERVER + '/healthz')).ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
const name = 'sync' + Math.random().toString(36).slice(2, 6);
const reg = await (await fetch(SERVER + '/api/register', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: name, password: 'password123' }) })).json();
const put = (b) => fetch(SERVER + '/api/appearance', { method: 'PUT', headers: { 'content-type': 'application/json', authorization: 'Bearer ' + reg.token }, body: JSON.stringify(b) });
assert.equal((await put({ theme: 'neon', shape: 'pill', accent: '' })).status, 400);
assert.equal((await put({ theme: 'dark', shape: 'pill', accent: 'red' })).status, 400);
assert.equal((await fetch(SERVER + '/api/appearance')).status, 401);
console.log('REST validation + auth ok');

const browser = await chromium.launch({ executablePath: '/usr/bin/google-chrome', args: ['--no-sandbox'] });
const device = async () => {
  const c = await browser.newContext({ viewport: { width: 1100, height: 700 } });
  await c.addInitScript((s) => localStorage.setItem('kokogram.server', s), SERVER);
  const p = await c.newPage(); await p.goto(SITE + '/app/');
  await p.fill('input[name=username]', name); await p.fill('input[name=password]', 'password123');
  await p.click('button.btn:has-text("Sign in")'); await p.waitForSelector('.shell'); await p.waitForSelector('.link[data-state=online]');
  return p;
};
const A = await device(), B = await device();
const look = (p) => p.evaluate(() => ({ theme: document.documentElement.dataset.theme ?? 'system', accent: document.documentElement.style.getPropertyValue('--accent'), r: document.documentElement.style.getPropertyValue('--r-md') }));
await A.click('button[aria-label="Appearance settings"]'); await A.waitForSelector('dialog.settings');
await A.click('.seg button:has-text("Amoled")'); await A.click('.seg button:has-text("Pill")'); await A.click('button.swatch[aria-label="Rose"]');
await B.waitForFunction(() => document.documentElement.dataset.theme === 'amoled' && document.documentElement.style.getPropertyValue('--r-md') === '22px' && document.documentElement.style.getPropertyValue('--accent') === '#d897b8', null, { timeout: 8000 });
console.log('device B followed live:', JSON.stringify(await look(B)));
// last write wins: B changes, A follows
await B.click('button[aria-label="Appearance settings"]'); await B.waitForSelector('dialog.settings');
await B.click('.seg button:has-text("Sharp")');
await A.waitForFunction(() => document.documentElement.style.getPropertyValue('--r-md') === '5px', null, { timeout: 8000 });
console.log('B change reached A (last write wins) ok');
const C = await device(); // fresh device, fresh login
await C.waitForFunction(() => document.documentElement.dataset.theme === 'amoled' && document.documentElement.style.getPropertyValue('--r-md') === '5px', null, { timeout: 8000 });
console.log('fresh device picked it up ok');
await A.screenshot({ path: '/downloads/web-synced.png' });
await browser.close(); proc.kill('SIGKILL'); console.log('sync e2e passed');
