// Photographs the desktop client's new-device line, using the AppImage a person would download.
//
// The account's first device is the web client driven by playwright (the only client here that can be driven without a
// display); the desktop then signs in as the same account from the released AppImage, under Xvfb, typed into with xdotool.
// That second device is the one that has to be told the account has another one, so the frame is the claim: what the
// script asserts is only that the app got past the login screen and drew something. The picture is read by a person
// before it is used for anything.
import { chromium } from 'playwright-core';
import { execSync, spawn } from 'node:child_process';
import { mkdirSync } from 'node:fs';

const SERVER = process.env.KOKOGRAM_E2E_SERVER ?? 'http://127.0.0.1:8080';
const SITE = process.env.KOKOGRAM_E2E_SITE ?? 'http://127.0.0.1:4175';
const DB = process.env.KOKOGRAM_DB ?? '/tmp/deskdevice.db';
const APPIMAGE = process.env.KOKOGRAM_APPIMAGE;
const OUT = process.env.KOKOGRAM_SHOTS ?? 'shots';
const DISPLAY = ':99';
mkdirSync(OUT, { recursive: true });
if (!APPIMAGE) throw new Error('KOKOGRAM_APPIMAGE must point at the released AppImage');

let failures = 0;
const check = (ok, what, detail = '') => {
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}${detail ? ` - ${detail}` : ''}`);
  if (!ok) failures++;
};
const sh = (cmd) => execSync(cmd, { env: { ...process.env, DISPLAY }, stdio: 'pipe' }).toString();
const shot = (name) => sh(`scrot -o ${OUT}/${name}.png`);

// The server is the authority on whether the desktop signed in, and the notice below is drawn from that sign-in. The probe
// login names itself and is filtered out of the count: a probe that counted itself would make the check pass on the
// harness's own footprint, which is the failure mode this whole sweep is about.
const PROBE = 'harness-probe';
async function probeToken(name, password) {
  const r = await fetch(SERVER + '/api/login', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ username: name, password, device: PROBE }),
  });
  if (!r.ok) throw new Error(`the probe login answered ${r.status}`);
  return (await r.json()).token;
}
async function otherDevices(token) {
  const r = await fetch(SERVER + '/api/devices', { headers: { authorization: `Bearer ${token}` } });
  if (!r.ok) throw new Error(`the device list answered ${r.status}`);
  return (await r.json()).filter((d) => d.name !== PROBE);
}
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

// ---- the account's first device: the web client, left signed in ----
const tag = Math.random().toString(36).slice(2, 7);
const user = `d${tag}`;
const browser = await chromium.launch({ executablePath: process.env.CHROME ?? '/usr/bin/google-chrome', args: ['--no-sandbox'] });

await startServer();
const ctx = await browser.newContext({ viewport: { width: 900, height: 700 } });
await ctx.addInitScript((s) => localStorage.setItem('kokogram.server', s), SERVER);
const page = await ctx.newPage();
await page.goto(SITE + '/app/');
await page.click('text=Create an account');
await page.fill('input[name=username]', user);
await page.fill('input[name=password]', 'password123');
await page.click('button.primary');
await page.waitForSelector('text=Save your recovery phrase', { timeout: 20000 });
await page.check('input[type=checkbox]');
await page.click('button.primary');
await page.waitForSelector('.shell', { timeout: 20000 });
console.log(`first device ${user} is signed in through the browser`);

// ---- the second device: the released desktop app ----
sh('pkill Xvfb || true');
const xvfb = spawn('Xvfb', [DISPLAY, '-screen', '0', '900x700x24'], { stdio: 'ignore' });
await new Promise((r) => setTimeout(r, 2000));
execSync(`chmod +x ${APPIMAGE} && rm -rf /tmp/appimg squashfs-root && ${APPIMAGE} --appimage-extract >/dev/null 2>&1 && mv squashfs-root /tmp/appimg`, { stdio: 'pipe' });
execSync('rm -rf /tmp/deskhome && mkdir -p /tmp/deskhome', { stdio: 'pipe' });
// Detached, so the app is in a process group of its own: the AppImage execs `kokogram`, so killing the pid we
// launched leaves the real app running, and the next drive on this display finds a signed-in window that is not
// its own. Killing the group does not depend on what the process ends up being called.
const app = spawn('/tmp/appimg/AppRun', [], { env: { ...process.env, DISPLAY, HOME: '/tmp/deskhome' }, stdio: 'ignore', detached: true });
await new Promise((r) => setTimeout(r, 6000));
const win = sh("xdotool search --sync --onlyvisible --name '[Kk]okogram' | tail -1").trim();
console.log('desktop window', win);
check(win.length > 0, 'the desktop app opened a window');
try {
  sh(`xdotool windowfocus ${win}`);
} catch {
  console.log('no window manager to ask for focus; the pointer does it');
}

// The login screen, at the coordinates the presence harness established for this window size: username, password, sign in.
const click = (x, y) => sh(`xdotool mousemove ${x} ${y} click 1`);
const type = (t) => sh(`xdotool type --delay 40 '${t}'`);
click(550, 338);
type(user);
click(550, 390);
type('password123');
const probe = await probeToken(user, 'password123');
const before = (await otherDevices(probe)).length;
click(550, 446);
// Twelve seconds used to stand here, which is the shape that hides a missed click: the frame would show a login screen and
// only a person reading the picture would know. The server says whether the desktop signed in; the notice itself is the
// picture's claim, and the picture is still read by a person before it is used for anything.
const signedIn = await until('the desktop to appear as a device of this account', 30000, async () => {
  const now = await otherDevices(probe);
  return now.length > before ? now : null;
});
check(signedIn !== null, 'the desktop signed in: the account holds one more device than before the click', `before=${before}`);
shot('desktop-4-device-notice');
console.log('took desktop-4-device-notice.png');

try { process.kill(-app.pid, 'SIGKILL'); } catch { /* already gone */ }
xvfb.kill('SIGKILL');
await browser.close();
await stopServer();
console.log(failures === 0 ? 'desktop notice frames taken' : `${failures} check(s) failed`);
process.exit(failures === 0 ? 0 : 1);
