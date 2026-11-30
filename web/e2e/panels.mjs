import { chromium } from 'playwright-core';
const B = 'http://localhost:5173';
const post = async (path, body, tok) => (await fetch(B + path, { method: 'POST', headers: { 'content-type': 'application/json', ...(tok ? { authorization: 'Bearer ' + tok } : {}) }, body: JSON.stringify(body) })).json();
const a = await post('/api/register', { username: 'hamdi', password: 'correct horse battery' });
const bb = await post('/api/register', { username: 'alice', password: 'correct horse battery' });
const sv = await post('/api/servers', { name: 'kokogram hq' }, a.token);
const inv = await post(`/api/servers/${sv.server_id}/invites`, {}, a.token);
await post('/api/join', { code: inv.code }, bb.token);
const st = await (await fetch(B + '/api/state', { headers: { authorization: 'Bearer ' + a.token } })).json();
const ch = st.servers[0].channels[0].id;
const ws = []; // messages via the browser instead
const b = await chromium.launch({ executablePath: '/usr/bin/google-chrome', args: ['--no-sandbox'] });
const p = await b.newPage({ viewport: { width: 1280, height: 760 } });
const logs = []; p.on('console', (m) => ['error', 'warning'].includes(m.type()) && logs.push(m.type() + ': ' + m.text())); p.on('pageerror', (e) => logs.push('pageerror ' + e.message));
await p.goto(B + '/app/');
await p.fill('input[type=text], input:not([type])', 'hamdi'); await p.fill('input[type=password]', 'correct horse battery');
await p.click('button:has-text("Sign in")'); await p.waitForSelector('.shell');
await p.waitForTimeout(800);
for (const t of ['hey, this is the first message', 'second message right below', 'and a third one']) { await p.fill('#msg', t); await p.press('#msg', 'Enter'); await p.waitForTimeout(250); }
const shot = (n) => p.screenshot({ path: `/tmp/${n}.png` });
const cols = () => p.evaluate(() => getComputedStyle(document.querySelector('.shell')).gridTemplateColumns);
await shot('w-1280'); console.log('1280', await cols());
// drag the channels grip right 80px
const g = await p.locator('.g1').boundingBox();
await p.mouse.move(g.x + 3, g.y + 300); await p.mouse.down(); await p.mouse.move(g.x + 83, g.y + 300, { steps: 5 }); await p.mouse.up();
console.log('after drag', await cols()); await shot('w-resized');
await p.click('[aria-label="Channels panel"]'); console.log('list collapsed', await cols());
await p.click('[aria-label="Members panel"]'); console.log('both collapsed', await cols()); await shot('w-collapsed');
await p.click('[aria-label="Channels panel"]'); await p.click('[aria-label="Members panel"]');
await p.click('.mem >> text=alice'); await p.waitForSelector('.card dl'); await p.waitForTimeout(200); await shot('w-card');
console.log('card:', (await p.locator('.card').innerText()).replace(/\n+/g, ' | '));
await p.keyboard.press('Escape');
for (const w of [900, 700, 400]) { await p.setViewportSize({ width: w, height: 700 }); await p.waitForTimeout(200); const o = await p.evaluate(() => document.documentElement.scrollWidth - innerWidth); console.log(w, await cols(), 'overflowX', o); await shot('w-' + w); }
console.log('console problems:', logs.join('\n') || 'none');
await b.close();
