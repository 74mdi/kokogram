// The login screen says: "Messages are end-to-end encrypted. Your keys stay in this browser."
//
// Two things that sentence can mean, and this checks both against a real server in a real browser:
//   1. the keys are never sent to the server, so nothing the server holds could decrypt anything;
//   2. they are this browser's, so signing out and back in is a new device on the server, not a recovered one.
// What it does not prove: that the crypto is sound. It proves what the sentence promises about where the keys are.
import { chromium } from 'playwright-core';
import { mkdirSync } from 'node:fs';
import { spawn } from 'node:child_process';

const SERVER = process.env.KOKOGRAM_E2E_SERVER ?? 'http://127.0.0.1:18100';
const SITE = process.env.KOKOGRAM_E2E_SITE ?? 'http://127.0.0.1:4182';
const DB = process.env.KOKOGRAM_DB ?? '/tmp/keys.db';
const OUT = process.env.KOKOGRAM_SHOTS ?? 'shots';
const tag = Math.random().toString(36).slice(2, 7);
mkdirSync(OUT, { recursive: true });

let failures = 0;
const check = (ok, what, detail = '') => {
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}${detail ? ` - ${detail}` : ''}`);
  if (!ok) failures++;
};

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

await startServer();
const browser = await chromium.launch({ executablePath: process.env.CHROME ?? '/usr/bin/google-chrome', args: ['--no-sandbox'] });
const ctx = await browser.newContext({ viewport: { width: 900, height: 700 } });
await ctx.addInitScript((s) => localStorage.setItem('kokogram.server', s), SERVER);
const page = await ctx.newPage();

// Every request body the page sends, so "never sent" is something observed rather than assumed.
const sent = [];
page.on('request', (r) => {
  const body = r.postData();
  if (body) sent.push(`${r.method()} ${r.url()} ${body}`);
});

const user = `k${tag}`;
await page.goto(SITE + '/app/');
await page.click('text=Create an account');
await page.fill('input[name=username]', user);
await page.fill('input[name=password]', 'password123');
await page.click('button.primary');
await page.waitForSelector('text=Save your recovery phrase', { timeout: 20000 });
await page.check('input[type=checkbox]');
await page.click('button.primary');
await page.waitForSelector('.shell', { timeout: 20000 });

// What this browser keeps, and what the server was told, for the same account.
const stored = await page.evaluate(async () => {
  const db = await new Promise((res, rej) => {
    const r = indexedDB.open('kokogram');
    r.onsuccess = () => res(r.result);
    r.onerror = () => rej(r.error);
  });
  const keys = [...db.objectStoreNames];
  const read = (store) =>
    new Promise((res) => {
      const q = db.transaction(store, 'readonly').objectStore(store).getAll();
      q.onsuccess = () => res(q.result);
      q.onerror = () => res([]);
    });
  const kv = await read('kv');
  db.close();
  return { stores: keys, kvKeys: kv.map((r) => r.key ?? r.id ?? Object.keys(r).join(',')) };
});
console.log('browser stores:', JSON.stringify(stored.stores));
console.log('browser kv keys:', JSON.stringify(stored.kvKeys).slice(0, 400));

// 1. The identity blob this browser holds must never appear in anything it sends.
const identity = await page.evaluate(async () => {
  const db = await new Promise((res) => {
    const r = indexedDB.open('kokogram');
    r.onsuccess = () => res(r.result);
  });
  const got = await new Promise((res) => {
    const q = db.transaction('kv', 'readonly').objectStore('kv').get('identity');
    q.onsuccess = () => res(q.result);
    q.onerror = () => res(undefined);
  });
  db.close();
  return got ?? null;
});
const blob = typeof identity === 'string' ? identity : identity ? JSON.stringify(identity) : '';
check(blob.length > 0, 'the browser holds an identity of its own', `${blob.length} bytes`);
if (blob.length > 20) {
  const leaked = sent.filter((s) => s.includes(blob) || (blob.length > 60 && s.includes(blob.slice(0, 60))));
  check(leaked.length === 0, 'nothing the browser sent contains that identity', leaked[0]?.slice(0, 120) ?? '');
}
// 2. Sign out and back in: the sentence says the keys are this browser's, so this is a new device, not a recovered one.
// Signing out forgets this browser's keys and messages, so it asks first and says so. The first click must not sign out.
await page.click('text=Sign out ' + user);
await page.waitForSelector('text=Sign out and forget', { timeout: 10000 });
const stillHere = await page.evaluate(async () => {
  const db = await new Promise((res) => {
    const r = indexedDB.open('kokogram');
    r.onsuccess = () => res(r.result);
  });
  const got = await new Promise((res) => {
    const q = db.transaction('kv', 'readonly').objectStore('kv').get('identity');
    q.onsuccess = () => res(q.result);
    q.onerror = () => res(undefined);
  });
  db.close();
  return got ?? null;
});
check(stillHere !== null, 'the first click only asks; the keys are still here until it is confirmed');
await page.click('text=Sign out and forget');
await page.waitForSelector('input[name=username]', { timeout: 20000 });
const afterSignOut = await page.evaluate(async () => {
  const db = await new Promise((res) => {
    const r = indexedDB.open('kokogram');
    r.onsuccess = () => res(r.result);
  });
  const got = await new Promise((res) => {
    const q = db.transaction('kv', 'readonly').objectStore('kv').get('identity');
    q.onsuccess = () => res(q.result);
    q.onerror = () => res(undefined);
  });
  db.close();
  return got ?? null;
});
console.log('identity after sign out:', afterSignOut === null ? 'gone' : `${JSON.stringify(afterSignOut).length} bytes`);

await page.fill('input[name=username]', user);
await page.fill('input[name=password]', 'password123');
await page.click('button.primary');
await page.waitForSelector('.shell', { timeout: 20000 });
const afterSignIn = await page.evaluate(async () => {
  const db = await new Promise((res) => {
    const r = indexedDB.open('kokogram');
    r.onsuccess = () => res(r.result);
  });
  const got = await new Promise((res) => {
    const q = db.transaction('kv', 'readonly').objectStore('kv').get('identity');
    q.onsuccess = () => res(q.result);
    q.onerror = () => res(undefined);
  });
  db.close();
  return got ?? null;
});
const second = typeof afterSignIn === 'string' ? afterSignIn : afterSignIn ? JSON.stringify(afterSignIn) : '';
check(second.length > 0 && second !== blob, 'signing back in makes a new identity rather than restoring the old one');
console.log('identity after sign in:', second.length ? `${second.length} bytes, ${second === blob ? 'same as before' : 'different'}` : 'none');

await browser.close();
srv?.kill('SIGKILL');
console.log(failures === 0 ? 'all key checks passed' : `${failures} key check(s) failed`);
process.exit(failures === 0 ? 0 : 1);
