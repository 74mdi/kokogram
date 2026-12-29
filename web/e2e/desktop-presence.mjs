// Photographs the desktop client's presence dot in its three states, using the AppImage a person would download.
//
// The peer is a real second account driven through the web client (playwright), because that is the only client in this
// repository that can be driven without a display. The desktop is the released AppImage, run under Xvfb and typed into with
// xdotool. The server is this script's to stop and start: taking the connection away is the state under test.
import { chromium } from 'playwright-core';
import { execSync, spawn } from 'node:child_process';
import { mkdirSync } from 'node:fs';

const SERVER = process.env.KOKOGRAM_E2E_SERVER ?? 'http://127.0.0.1:8080';
const SITE = process.env.KOKOGRAM_E2E_SITE ?? 'http://127.0.0.1:4173';
const DB = process.env.KOKOGRAM_DB ?? '/tmp/desk.db';
const APPIMAGE = process.env.KOKOGRAM_APPIMAGE;
const OUT = process.env.KOKOGRAM_SHOTS ?? 'shots';
const DISPLAY = ':99';
mkdirSync(OUT, { recursive: true });

let failures = 0;
const check = (ok, what, detail = '') => {
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}${detail ? ` - ${detail}` : ''}`);
  if (!ok) failures++;
};
const sh = (cmd) => execSync(cmd, { env: { ...process.env, DISPLAY }, stdio: 'pipe' }).toString();
const shot = (name) => sh(`scrot -o ${OUT}/${name}.png`);

// The server is the authority on whether the desktop signed in, and the frame below depends on it. A probe login would
// itself create a device, so the probe names itself and is filtered out: the count this asks for cannot be satisfied by
// the probe's own row.
const PROBE = 'harness-probe';
async function probeToken(user, password) {
  const r = await fetch(SERVER + '/api/login', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ username: user, password, device: PROBE }),
  });
  if (!r.ok) throw new Error(`the probe login answered ${r.status}`);
  return (await r.json()).token;
}
async function otherDevices(token) {
  const r = await fetch(SERVER + '/api/devices', { headers: { authorization: `Bearer ${token}` } });
  if (!r.ok) throw new Error(`the device list answered ${r.status}`);
  return (await r.json()).filter((d) => d.name !== PROBE);
}
// The dot itself, read from the frame. Presence is pushed over the socket and the server exposes no way to read it, so the
// pixel is the only evidence there is; the three values below were read off the 0.12.22 frames (green 143,208,160; amber
// 230,194,116; gone is the list background 26,26,25). The at-rest value is asserted before any poll, so a window whose
// layout has moved fails by name instead of watching a pixel that never had the dot in it.
const DOT = { x: 208, y: 201 };
const GREEN = '143,208,160';
const AMBER = '230,194,116';
const NONE = '26,26,25';
const dotNow = (file) =>
  sh(`python3 -c "from PIL import Image;im=Image.open('${OUT}/${file}.png').convert('RGB');print('%d,%d,%d'%im.getpixel((${DOT.x},${DOT.y})))"`).trim();
async function untilDot(want, ms, what) {
  const end = Date.now() + ms;
  for (;;) {
    shot('dot-probe');
    const got = dotNow('dot-probe');
    if (got === want) return true;
    if (Date.now() > end) {
      check(false, `${what}: the pixel at ${DOT.x},${DOT.y} read ${got} and not ${want}, ${ms}ms after the state changed`);
      return false;
    }
    await new Promise((r) => setTimeout(r, 500));
  }
}

// Wait for a state to become true, not for a clock to run out: the caller says what it is waiting for, and how long it is
// willing to wait. A timeout here is a failure with a sentence, not a frame that happens to look right.
async function until(what, ms, probe) {
  const end = Date.now() + ms;
  for (;;) {
    const got = await probe().catch(() => null);
    if (got) return got;
    if (Date.now() > end) {
      check(false, `waited ${ms}ms for ${what}`);
      return null;
    }
    await new Promise((r) => setTimeout(r, 500));
  }
}

let srv = null;
async function startServer() {
  srv = spawn('bun', ['../server/src/main.ts'], {
    env: { ...process.env, KOKOGRAM_CORS_ORIGIN: SITE, KOKOGRAM_BIND: SERVER.replace('http://', ''), KOKOGRAM_DB: DB },
    stdio: 'ignore',
  });
  for (let i = 0; i < 60; i++) {
    try {
      if ((await fetch(SERVER + '/healthz')).ok) return;
    } catch {
      /* not up yet */
    }
    await new Promise((r) => setTimeout(r, 500));
  }
  throw new Error('server never came up');
}
async function stopServer() {
  if (!srv) return;
  const gone = new Promise((r) => srv.once('exit', r));
  srv.kill('SIGKILL');
  await gone;
  srv = null;
}

// ---- the peer, through the web client ----
const tag = Math.random().toString(36).slice(2, 7);
const alice = `d${tag}a`;
const bob = `d${tag}b`;
const browser = await chromium.launch({ executablePath: process.env.CHROME ?? '/usr/bin/google-chrome', args: ['--no-sandbox'] });
async function account(name) {
  const ctx = await browser.newContext({ viewport: { width: 900, height: 700 } });
  await ctx.addInitScript((s) => localStorage.setItem('kokogram.server', s), SERVER);
  const page = await ctx.newPage();
  await page.goto(SITE + '/app/');
  await page.click('text=Create an account');
  await page.fill('input[name=username]', name);
  await page.fill('input[name=password]', 'password123');
  await page.click('button.primary');
  await page.waitForSelector('text=Save your recovery phrase', { timeout: 20000 });
  await page.check('input[type=checkbox]');
  await page.click('button.primary');
  await page.waitForSelector('.shell');
  return { ctx, page };
}

await startServer();
const A = await account(alice);
const B = await account(bob);
await B.page.click('text=New chat');
await B.page.fill('#dmq', alice);
await B.page.click(`.pick button:has-text("${alice}")`);
await B.page.waitForSelector(`.top h1:has-text("${alice}")`);
await B.page.fill('#msg', 'hello from the browser');
await B.page.press('#msg', 'Enter');
console.log(`peer ${bob} is online and has written to ${alice}`);

// ---- the desktop, from the released AppImage ----
sh('pkill Xvfb || true');
const xvfb = spawn('Xvfb', [DISPLAY, '-screen', '0', '900x700x24'], { stdio: 'ignore' });
await new Promise((r) => setTimeout(r, 2000));
// Extracted rather than mounted: a CI runner has no FUSE, and the extraction is what the AppImage offers for exactly that.
execSync(`chmod +x ${APPIMAGE} && rm -rf /tmp/appimg squashfs-root && ${APPIMAGE} --appimage-extract >/dev/null 2>&1 && mv squashfs-root /tmp/appimg`, { stdio: 'pipe' });
execSync('mkdir -p /tmp/deskhome', { stdio: 'pipe' });
// Detached, so the app is in a process group of its own: the AppImage execs `kokogram`, so killing the pid we
// launched leaves the real app running, and the next drive on this display finds a signed-in window that is not
// its own. Killing the group does not depend on what the process ends up being called.
const app = spawn('/tmp/appimg/AppRun', [], { env: { ...process.env, DISPLAY, HOME: '/tmp/deskhome' }, stdio: 'ignore', detached: true });
await new Promise((r) => setTimeout(r, 6000));
const win = sh("xdotool search --sync --onlyvisible --name '[Kk]okogram' | tail -1").trim();
console.log('desktop window', win);
// There is no window manager on a bare Xvfb, so `windowactivate` refuses: it asks the WM to raise the window and there is
// none. Focus follows the pointer here, which is why the clicks below are enough to put the caret in a field.
try {
  sh(`xdotool windowfocus ${win}`);
} catch {
  console.log('no window manager to ask for focus; the pointer does it');
}

// The login screen: username, password, sign in. The server field already points at this server.
const click = (x, y) => sh(`xdotool mousemove ${x} ${y} click 1`);
const type = (t) => sh(`xdotool type --delay 40 '${t}'`);
const probe = await probeToken(alice, 'password123');
const before = (await otherDevices(probe)).length;
click(550, 338);
type(alice);
click(550, 390);
type('password123');
click(550, 446);
// Six seconds used to stand here. A missed click then produced a picture of the login screen that a person had to notice.
const signedIn = await until('the desktop to appear as a device of this account', 30000, async () => {
  const now = await otherDevices(probe);
  return now.length > before ? now : null;
});
check(signedIn !== null, 'the desktop signed in: the account holds one more device than before the click', `before=${before}`);
shot('desktop-1-here');
check(dotNow('desktop-1-here') === GREEN, `the dot at ${DOT.x},${DOT.y} is green while the peer is here`, dotNow('desktop-1-here'));
console.log('took desktop-1-here.png');

await stopServer();
await untilDot(AMBER, 7000, 'the dot to turn amber once the server is stopped');
shot('desktop-2-you-offline');
console.log('took desktop-2-you-offline.png');

await startServer();
await untilDot(GREEN, 15000, 'the dot to come back green once the server returns');
await B.ctx.close();
await untilDot(NONE, 20000, 'the dot to go once the peer is gone');
shot('desktop-3-unknown');
console.log('took desktop-3-unknown.png');

try { process.kill(-app.pid, 'SIGKILL'); } catch { /* already gone */ }
xvfb.kill('SIGKILL');
await browser.close();
await stopServer();
console.log(failures === 0 ? 'three desktop frames taken' : `${failures} check(s) failed`);
process.exit(failures === 0 ? 0 : 1);
