// W5: mentions, server settings + icon, channel CRUD, DM search on the web client.
// Run: node e2e/w5.mjs (site on :4173 from `npm run build && npx vite preview --port 4173`; starts its own server on :18095)
import { chromium } from 'playwright-core';
import { spawn } from 'node:child_process';
import { rmSync, mkdirSync } from 'node:fs';
import assert from 'node:assert/strict';
const SERVER = 'http://127.0.0.1:18095', SITE = 'http://127.0.0.1:4173', DB = '/tmp/kokogram-w5.db', OUT = process.env.SHOTS || '/tmp/w5';
mkdirSync(OUT, { recursive: true });
for (const s of ['', '-wal', '-shm']) rmSync(DB + s, { force: true });
const proc = spawn('../target/debug/kokogram-server', [], { env: { KOKOGRAM_BIND: '127.0.0.1:18095', KOKOGRAM_DB: DB, KOKOGRAM_CORS_ORIGIN: SITE }, stdio: 'ignore' });
for (let i = 0; i < 50; i++) { try { if ((await fetch(SERVER + '/healthz')).ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
const post = async (path, body, token) => { const r = await fetch(SERVER + path, { method: 'POST', headers: { 'content-type': 'application/json', ...(token ? { authorization: 'Bearer ' + token } : {}) }, body: JSON.stringify(body) }); assert.ok(r.ok, path + ' ' + r.status); return r.json(); };
const ta = (await post('/api/register', { username: 'alice', password: 'password123' })).token;
const tb = (await post('/api/register', { username: 'bobby', password: 'password123' })).token;
const sid = (await post('/api/servers', { name: 'Kokogram HQ' }, ta)).server_id;
await post('/api/join', { code: (await post(`/api/servers/${sid}/invites`, {}, ta)).code }, tb);
await post(`/api/servers/${sid}/channels`, { name: 'dev' }, ta);
const browser = await chromium.launch({ executablePath: '/usr/bin/google-chrome', args: ['--no-sandbox'] });
const ctx = await browser.newContext({ viewport: { width: 1200, height: 760 } });
await ctx.addInitScript((s) => localStorage.setItem('kokogram.server', s), SERVER);
const page = await ctx.newPage();
const errors = [];
page.on('pageerror', (e) => errors.push(String(e)));
await page.goto(SITE + '/app/');
await page.fill('input[name=username]', 'alice'); await page.fill('input[name=password]', 'password123');
await page.click('button.btn:has-text("Sign in")');
await page.waitForSelector('.shell'); await page.waitForSelector('.link[data-state=online]');
await page.click('.chan:has-text("general")');

// mentions
await page.fill('#msg', 'hey @');
const opts = await page.locator('.pop [role=option]').allTextContents();
assert.deepEqual(opts, ['@everyone', '@alice', '@bobby']);
await page.screenshot({ path: OUT + '/1-popup.png' });
await page.fill('#msg', 'hey @bo');
assert.deepEqual(await page.locator('.pop [role=option]').allTextContents(), ['@bobby']);
await page.press('#msg', 'ArrowDown'); await page.press('#msg', 'Enter');
assert.equal(await page.inputValue('#msg'), 'hey @bobby ');
await page.keyboard.type('and @everyone and @nobody'); await page.press('#msg', 'Enter');
await page.waitForSelector('.mention:has-text("@bobby")');
assert.equal(await page.locator('.mention').count(), 2, 'bobby + everyone accent, @nobody plain');
await page.screenshot({ path: OUT + '/2-mention-sent.png' });
await page.click('button.mention:has-text("@bobby")');
await page.waitForSelector('dialog.card[open]');
assert.ok(await page.locator('dialog.card').innerText().then((t) => t.includes('bobby')));
await page.screenshot({ path: OUT + '/3-mention-card.png' });
await page.keyboard.press('Escape');

// settings + icon + channels
await page.click('.chan:has-text("Server settings")');
await page.fill('#sname', 'HQ renamed');
await page.fill('input[aria-label="Icon letter"]', 'Q');
await page.selectOption('select[aria-label="Icon font"]', 'serif');
await page.locator('input[aria-label="Background color"]').fill('#8a3a3a');
await page.click('button:has-text("Save")');
await page.waitForFunction(() => document.querySelector('.rail .tile.icon')?.textContent === 'Q');
await page.waitForTimeout(500);
assert.equal(await page.locator('.rail .tile.icon').evaluate((e) => getComputedStyle(e).backgroundColor), 'rgb(138, 58, 58)');
await page.fill('input[aria-label="New category name"]', 'Text'); await page.click('button:has-text("Add")');
await page.waitForSelector('h3.cat:has-text("Text")');
await page.selectOption('select[aria-label="Category of dev"]', { label: 'Text' });
await page.waitForFunction(() => document.querySelector('.chans h3.cat + .chan')?.textContent.includes('dev'));
await page.screenshot({ path: OUT + '/8-categories.png' });
await page.click('button[aria-label="Rename general"]');
await page.fill('input[aria-label="Channel name"]', 'lobby'); await page.press('input[aria-label="Channel name"]', 'Enter');
await page.waitForSelector('.srow:has-text("# lobby")');
await page.screenshot({ path: OUT + '/4-settings.png' });
await page.click('button[aria-label="Delete lobby"]');
await page.screenshot({ path: OUT + '/5-delete-confirm.png' });
await page.click('button:has-text("Delete lobby and its messages")');
await page.waitForFunction(() => ![...document.querySelectorAll('.srow')].some((r) => r.textContent.includes('# lobby')));
// a server keeps its last channel
const left = await page.locator('button[aria-label^="Rename"]').count();
if (left === 1) assert.ok(await page.locator('button[aria-label^="Delete"]').isDisabled());
await page.keyboard.press('Escape');

// DM search
await page.click('.tile[aria-label="Direct messages"]');
await page.fill('#dmq', 'bo');
await page.waitForSelector('.pick button:has-text("bobby")');
assert.equal(await page.locator('.pick button').count(), 1, 'self is not listed');
await page.screenshot({ path: OUT + '/6-dm-search.png' });
await page.click('.pick button:has-text("bobby")');
await page.waitForSelector('.chans h2:has-text("Direct messages")');
await page.waitForSelector('.top h1:has-text("bobby")');
await page.screenshot({ path: OUT + '/7-dm-open.png' });
// slash commands + invite in a DM
const tc = (await post('/api/register', { username: 'carol', password: 'password123' })).token;
await page.click('.chan:has-text("Server settings")', { trial: true }).catch(() => {});
await page.click('.rail .tile[aria-label="HQ renamed"]');
await page.fill('#msg', '/invite carol'); await page.press('#msg', 'Enter');
await page.waitForSelector('p.typing:has-text("Sent an invite to carol")');
const dmc = await fetch(SERVER + '/api/state', { headers: { authorization: 'Bearer ' + tc } }).then((r) => r.json());
assert.equal(dmc.dms.length, 1, 'carol got a DM');
await page.fill('#msg', '/kick bobby'); await page.press('#msg', 'Enter');
await page.waitForSelector('p.typing:has-text("Removed bobby")');
await page.screenshot({ path: OUT + '/9-slash.png' });
// carol sees a Join button and joins
const ctx2 = await browser.newContext({ viewport: { width: 1200, height: 760 } });
await ctx2.addInitScript((s) => localStorage.setItem('kokogram.server', s), SERVER);
const p2 = await ctx2.newPage();
await p2.goto(SITE + '/app/');
await p2.fill('input[name=username]', 'carol'); await p2.fill('input[name=password]', 'password123');
await p2.click('button.btn:has-text("Sign in")'); await p2.waitForSelector('.shell');
await p2.click('.rail .tile[aria-label="Direct messages"]');
await p2.waitForSelector('button.join');
await p2.screenshot({ path: OUT + '/10-dm-invite.png' });
await p2.click('button.join');
await p2.waitForSelector('.chans h2:has-text("HQ renamed")');
await browser.close(); proc.kill();
assert.deepEqual(errors, []);
console.log('w5 ok');
