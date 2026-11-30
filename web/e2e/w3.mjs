// W3 checks: one socket per profile, leader handover, persistent outbox through a server restart, drafts, token storage.
// Run: node e2e/w3.mjs   (site on :4173; this script starts and stops its own server on :18091)
import { chromium } from 'playwright-core';
import { spawn } from 'node:child_process';
import assert from 'node:assert/strict';
import { rmSync } from 'node:fs';

const BIN = new URL('../../target/release/kokogram-server', import.meta.url).pathname;
const DB = '/tmp/w3.db';
const SERVER = 'http://127.0.0.1:18091', SITE = 'http://127.0.0.1:4173';
rmSync(DB, { force: true }); rmSync(DB + '-wal', { force: true }); rmSync(DB + '-shm', { force: true });
let proc;
const startServer = async () => {
  if (proc && proc.exitCode === null && proc.signalCode === null) throw new Error('server already running');
  proc = spawn(BIN, [], { env: { KOKOGRAM_BIND: '127.0.0.1:18091', KOKOGRAM_DB: DB, KOKOGRAM_CORS_ORIGIN: SITE }, stdio: 'ignore' });
  for (let i = 0; i < 50; i++) { try { if ((await fetch(SERVER + '/healthz')).ok) return; } catch {} await new Promise((r) => setTimeout(r, 100)); }
  throw new Error('server did not start');
};
const stopServer = () => new Promise((r) => { if (proc.exitCode !== null || proc.signalCode !== null) return r(); proc.once('exit', r); proc.kill('SIGKILL'); });
await startServer();

const post = async (path, body, token) => {
  const r = await fetch(SERVER + path, { method: 'POST', headers: { 'content-type': 'application/json', ...(token ? { authorization: 'Bearer ' + token } : {}) }, body: JSON.stringify(body) });
  assert.ok(r.ok, path + ' ' + r.status);
  return r.json();
};
const tag = Math.random().toString(36).slice(2, 6);
const alice = 'alice' + tag, bob = 'bob' + tag;
const ta = (await post('/api/register', { username: alice, password: 'password123' })).token;
const tb = (await post('/api/register', { username: bob, password: 'password123' })).token;
const sid = (await post('/api/servers', { name: 'home' }, ta)).server_id;
await post('/api/join', { code: (await post(`/api/servers/${sid}/invites`, {}, ta)).code }, tb);

const browser = await chromium.launch({ executablePath: '/usr/bin/google-chrome', args: ['--no-sandbox'] });
const sockets = new Map(); // page -> count
const track = (page) => { sockets.set(page, 0); page.on('websocket', () => sockets.set(page, sockets.get(page) + 1)); };
const ctxFor = async () => { const c = await browser.newContext({ viewport: { width: 1100, height: 700 } }); await c.addInitScript((s) => localStorage.setItem('kokogram.server', s), SERVER); return c; };
const signIn = async (page, name) => {
  await page.goto(SITE + '/app/');
  await page.fill('input[name=username]', name); await page.fill('input[name=password]', 'password123');
  await page.click('button.btn:has-text("Sign in")'); await page.waitForSelector('.shell');
};
const total = () => [...sockets.values()].reduce((a, b) => a + b, 0);

// bob, one tab
const bobCtx = await ctxFor(); const bobPage = await bobCtx.newPage(); track(bobPage); await signIn(bobPage, bob);
// alice, two tabs in one browser profile
const ctx = await ctxFor();
const a1 = await ctx.newPage(); track(a1); await signIn(a1, alice);
await a1.waitForSelector('.link[data-state=online]');
const a2 = await ctx.newPage(); track(a2); await a2.goto(SITE + '/app/'); await a2.waitForSelector('.shell');
await a2.waitForSelector('.link[data-state=online]');
const aliceSockets = sockets.get(a1) + sockets.get(a2);
assert.equal(aliceSockets, 1, 'two tabs share one socket, got ' + aliceSockets);
console.log('one socket for two tabs ok');

// token is not in localStorage (kokogram.ui is appearance settings, meant to survive sign-out)
assert.equal(await a1.evaluate(() => localStorage.getItem('kokogram.session')), null);
assert.equal(await a1.evaluate(() => JSON.stringify(Object.keys(localStorage).filter((k) => k !== 'kokogram.ui'))), '["kokogram.server"]');
console.log('token not in localStorage ok');

// bob writes, both alice tabs see it once
await bobPage.fill('#msg', 'hi from bob'); await bobPage.press('#msg', 'Enter');
for (const p of [a1, a2]) { await p.waitForSelector('.msg:has-text("hi from bob")'); assert.equal(await p.locator('.msg:has-text("hi from bob")').count(), 1); }
console.log('fan-out to both tabs ok');

// a follower can send through the leader
const leader = sockets.get(a1) ? a1 : a2, follower = leader === a1 ? a2 : a1;
await follower.fill('#msg', 'sent from the follower'); await follower.press('#msg', 'Enter');
await bobPage.waitForSelector('.msg:has-text("sent from the follower")');
await leader.waitForSelector('.msg:has-text("sent from the follower")');
assert.equal(await bobPage.locator('.msg:has-text("sent from the follower")').count(), 1);
console.log('follower send via leader ok');

// handover: close the leader tab, the follower takes the socket, nothing lost or doubled
const before = sockets.get(follower);
await leader.close();
for (let i = 0; i < 150 && sockets.get(follower) === before; i++) await new Promise((r) => setTimeout(r, 100));
assert.equal(sockets.get(follower), before + 1, 'follower opened the socket');
await follower.waitForFunction(() => document.querySelector('.link')?.getAttribute('data-state') === 'online', null, { timeout: 15000 });
await bobPage.fill('#msg', 'after handover'); await bobPage.press('#msg', 'Enter');
await follower.waitForSelector('.msg:has-text("after handover")');
assert.equal(await follower.locator('.msg:has-text("after handover")').count(), 1);
console.log('leader handover ok');

// drafts survive a reload
await follower.fill('#msg', 'unfinished thought'); await follower.waitForTimeout(700);
await follower.reload(); await follower.waitForSelector('.shell');
await follower.waitForFunction(() => document.querySelector('#msg')?.value === 'unfinished thought', null, { timeout: 5000 });
await follower.fill('#msg', ''); await follower.waitForTimeout(700);
console.log('draft restored after reload ok');

// outbox: kill the server for real, send, reload, restart, delivered exactly once
await stopServer();
await follower.waitForFunction(() => document.querySelector('.link')?.getAttribute('data-state') !== 'online', null, { timeout: 15000 });
await follower.fill('#msg', 'written while the server was down'); await follower.press('#msg', 'Enter');
await follower.waitForSelector('.msg.dim:has-text("written while the server was down")');
await follower.waitForTimeout(300);
await follower.reload(); await follower.waitForSelector('.shell');
await follower.waitForSelector('.msg.dim:has-text("written while the server was down")', { timeout: 10000 });
console.log('unsent message survives a reload ok');
await startServer();
await bobPage.waitForSelector('.msg:has-text("written while the server was down")', { timeout: 60000 });
await follower.waitForSelector('.msg:not(.dim):has-text("written while the server was down")', { timeout: 60000 });
await new Promise((r) => setTimeout(r, 1500));
assert.equal(await bobPage.locator('.msg:has-text("written while the server was down")').count(), 1);
assert.equal(await follower.locator('.msg:has-text("written while the server was down")').count(), 1);
console.log('outbox delivered once after server restart ok');

// sign out in one tab signs out the profile
const third = await ctx.newPage(); await third.goto(SITE + '/app/'); await third.waitForSelector('.shell');
await follower.click('button:has-text("Sign out")');
await third.waitForSelector('form', { timeout: 10000 });
assert.equal(await third.evaluate(async () => (await new Promise((r) => { const q = indexedDB.open('kokogram'); q.onsuccess = () => { const tx = q.result.transaction('kv'); const g = tx.objectStore('kv').count(); g.onsuccess = () => r(g.result); }; }))), 0);
console.log('sign out clears session in every tab and storage ok');

await browser.close(); proc.kill();
console.log('w3 e2e passed');
