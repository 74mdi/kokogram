// Screenshots of the real web client against a real server. node e2e/shots.mjs OUTDIR
import { chromium } from 'playwright-core';
const out = process.argv[2] ?? '/tmp/w2';
const S = 'http://127.0.0.1:18090', SITE = 'http://127.0.0.1:4173';
const post = async (p, b, t) => (await fetch(S + p, { method: 'POST', headers: { 'content-type': 'application/json', ...(t ? { authorization: 'Bearer ' + t } : {}) }, body: JSON.stringify(b) })).json();
const tag = Math.random().toString(36).slice(2, 6);
const me = 'maya' + tag, other = 'jon' + tag;
const tm = (await post('/api/register', { username: me, password: 'password123' })).token;
const to = (await post('/api/register', { username: other, password: 'password123' })).token;
const sid = (await post('/api/servers', { name: 'family' }, tm)).server_id;
await post(`/api/servers/${sid}/channels`, { name: 'trips' }, tm);
await post('/api/join', { code: (await post(`/api/servers/${sid}/invites`, {}, tm)).code }, to);
const state = await (await fetch(S + '/api/state', { headers: { authorization: 'Bearer ' + tm } })).json();
const cid = state.servers[0].channels[0].id;
const b = await chromium.launch({ executablePath: '/usr/bin/google-chrome', args: ['--no-sandbox'] });
async function shot(w, h, scheme, name, uipref, openSettings) {
  const ctx = await b.newContext({ viewport: { width: w, height: h }, colorScheme: scheme });
  await ctx.addInitScript((s) => localStorage.setItem('kokogram.server', s), S);
  if (uipref) await ctx.addInitScript((u) => localStorage.setItem('kokogram.ui', u), uipref);
  const p = await ctx.newPage();
  await p.goto(SITE + '/app/');
  await p.fill('input[name=username]', me); await p.fill('input[name=password]', 'password123');
  await p.click('button.btn:has-text("Sign in")'); await p.waitForSelector('.link[data-state=online]');
  if (openSettings) { await p.click('button[aria-label="Appearance settings"]'); await p.waitForSelector('dialog.settings'); }
  await p.screenshot({ path: `${out}/${name}.png` });
  await ctx.close();
}
// messages go through the real UI of a second browser so the data is real traffic
const ctx2 = await b.newContext(); await ctx2.addInitScript((s) => localStorage.setItem('kokogram.server', s), S);
const p2 = await ctx2.newPage(); await p2.goto(SITE + '/app/');
await p2.fill('input[name=username]', other); await p2.fill('input[name=password]', 'password123'); await p2.click('button.btn:has-text("Sign in")');
await p2.waitForSelector('.link[data-state=online]');
for (const t of ['landed, bags are out', 'pick-up is at **gate 4**', `@${me} did you book the hotel?`, '> still waiting on the confirmation\nsent it, check `inbox`', 'see https://example.org/map', 'the code is ||4417||']) { await p2.fill('#msg', t); await p2.press('#msg', 'Enter'); await p2.waitForTimeout(150); }
await p2.waitForTimeout(500);
await shot(1280, 760, 'dark', 'web-desktop-dark');
await shot(1280, 760, 'light', 'web-desktop-light');
await shot(390, 760, 'dark', 'web-phone-dark');
await shot(1280, 760, 'dark', 'web-settings-dark', null, true);
await shot(1280, 760, 'dark', 'web-custom-theme', '{"theme":"amoled","accent":"#d897b8","shape":"pill"}');
await b.close();
