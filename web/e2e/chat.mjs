// End-to-end check against a real kokogram-server. Run: node e2e/chat.mjs (server on :18090, site on :4173).
import { chromium } from 'playwright-core';
import assert from 'node:assert/strict';

const SERVER = 'http://127.0.0.1:18090';
const SITE = 'http://127.0.0.1:4173';
const post = async (path, body, token) => {
  const r = await fetch(SERVER + path, { method: 'POST', headers: { 'content-type': 'application/json', ...(token ? { authorization: 'Bearer ' + token } : {}) }, body: JSON.stringify(body) });
  assert.ok(r.ok, path + ' ' + r.status);
  return r.json();
};
const tag = Math.random().toString(36).slice(2, 8);
const alice = 'alice' + tag, bob = 'bob' + tag;
const ta = (await post('/api/register', { username: alice, password: 'password123' })).token;
const tb = (await post('/api/register', { username: bob, password: 'password123' })).token;
const sid = (await post('/api/servers', { name: 'home' }, ta)).server_id;
const code = (await post(`/api/servers/${sid}/invites`, {}, ta)).code;
await post('/api/join', { code }, tb);

const browser = await chromium.launch({ executablePath: '/usr/bin/google-chrome', args: ['--no-sandbox'] });
async function open(name) {
  const ctx = await browser.newContext({ viewport: { width: 1200, height: 800 } });
  await ctx.addInitScript((s) => localStorage.setItem('kokogram.server', s), SERVER);
  const page = await ctx.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  await page.goto(SITE + '/app/');
  await page.fill('input[name=username]', name);
  await page.fill('input[name=password]', 'password123');
  await page.click('button.btn:has-text("Sign in")');
  await page.waitForSelector('.shell');
  return { ctx, page, errors };
}
const A = await open(alice), B = await open(bob);
await A.page.waitForSelector('.link[data-state=online]');
await B.page.waitForSelector('.link[data-state=online]');

// send and receive, with markdown and an XSS payload kept as text
await A.page.fill('#msg', 'hello **bob** <img src=x onerror="window.__x=1">');
await A.page.press('#msg', 'Enter');
await B.page.waitForSelector('.msg:has-text("hello")');
assert.equal(await B.page.locator('.msg strong').first().innerText(), 'bob');
assert.equal(await B.page.locator('.msg img').count(), 0, 'no img element created');
assert.equal(await B.page.evaluate(() => window.__x), undefined);
assert.match(await B.page.locator('.msg').first().innerText(), /<img src=x/);
console.log('send/receive + markdown + xss ok');

// reconnect: take B offline, A sends, B comes back and resumes without a gap or duplicate
await B.ctx.setOffline(true);
await B.page.evaluate(() => dispatchEvent(new Event('offline')));
await A.page.fill('#msg', 'while you were away');
await A.page.press('#msg', 'Enter');
await B.ctx.setOffline(false);
await B.page.waitForSelector('.msg:has-text("while you were away")', { timeout: 40000 });
assert.equal(await B.page.locator('.msg:has-text("while you were away")').count(), 1);
console.log('reconnect resume ok');

// outbox: kill the server socket for A by going offline, send, come back
await A.ctx.setOffline(true);
await A.page.waitForSelector('.link[data-state=offline],.link[data-state=connecting]', { timeout: 40000 }).catch(() => {});
await A.page.fill('#msg', 'sent from the outbox');
await A.page.press('#msg', 'Enter');
await A.ctx.setOffline(false);
await B.page.waitForSelector('.msg:has-text("sent from the outbox")', { timeout: 60000 });
assert.equal(await B.page.locator('.msg:has-text("sent from the outbox")').count(), 1);
console.log('outbox ok');

const heap = await A.page.evaluate(() => performance.memory?.usedJSHeapSize ?? null);
console.log('A js heap bytes', heap);
for (const t of [A, B]) assert.deepEqual(t.errors.filter((e) => !/net::ERR|Failed to load resource|WebSocket/.test(e)), []);
await browser.close();
console.log('e2e passed');
