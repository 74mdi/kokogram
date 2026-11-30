// Two real clients and one real server process (the Bun server): register, publish keys, open a chat, send,
// receive, reply, edit, delete, read sync between a user's own devices, and delivery to a device that was offline.
// Needs `bun` on the PATH and the WASM build (npm run crypto).
import 'fake-indexeddb/auto';
import { spawn, type ChildProcess } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { initCrypto } from './e2e';
import { Engine, type EngineEvent } from './engine';
import { openStore } from './idb';

let server: ChildProcess;
let dir: string;
let url: string;
const engines: Engine[] = [];

async function until(what: string, ok: () => Promise<boolean> | boolean): Promise<void> {
  const start = Date.now();
  while (!(await ok())) {
    if (Date.now() - start > 15000) throw new Error('timed out waiting for: ' + what);
    await new Promise((r) => setTimeout(r, 40));
  }
}

let dbCount = 0;
async function client(name: string, register: boolean): Promise<Engine> {
  const e = new Engine(url, 'test-' + dbCount, openStore('e2e-' + dbCount++));
  engines.push(e);
  await e.signIn(name, 'correct horse battery', register);
  await until('socket', () => e.online);
  return e;
}

const texts = async (e: Engine, chat: number) => (await e.history(chat, null, 50)).map((m) => (m.deleted ? '(deleted)' : m.content));

beforeAll(async () => {
  await initCrypto(readFileSync(new URL('./wasm/kokogram_crypto_bg.wasm', import.meta.url)));
  dir = mkdtempSync(join(tmpdir(), 'kokogram-web-e2e-'));
  const port = 31000 + (process.pid % 20000);
  server = spawn('bun', [join(__dirname, '../../../server/src/main.ts')], { env: { ...process.env, KOKOGRAM_BIND: `127.0.0.1:${port}`, KOKOGRAM_DB: join(dir, 'server.db') }, stdio: 'ignore' });
  url = `http://127.0.0.1:${port}`;
  await until('server', async () => {
    try {
      return (await fetch(url + '/healthz')).ok;
    } catch {
      return false;
    }
  });
}, 30000);

afterAll(() => {
  for (const e of engines) e.stop();
  server?.kill();
  if (dir) rmSync(dir, { recursive: true, force: true });
});

describe('encrypted conversation across devices', () => {
  it('sends, receives, replies, edits, deletes and syncs reads', async () => {
    const alice = await client('alice', true);
    const bob = await client('bob', true);
    const events: EngineEvent[] = [];
    bob.on((e) => events.push(e));

    const chat = await alice.openChat('bob');
    await bob.refreshState();
    expect(bob.state!.chats.some((c) => c.id === chat && c.peer === 'alice')).toBe(true);

    await alice.send(chat, 'hello bob');
    await until('bob receives', async () => (await texts(bob, chat)).includes('hello bob'));
    await until('alice keeps her copy', async () => (await texts(alice, chat)).includes('hello bob'));
    expect(events.some((e) => e.t === 'notify')).toBe(true);
    expect(await bob.unread(chat)).toBe(1);

    const first = (await bob.history(chat, null, 10))[0]!;
    await bob.send(chat, 'hi alice', first.id);
    await until('alice receives the reply', async () => (await texts(alice, chat)).includes('hi alice'));
    const reply = (await alice.history(chat, null, 10)).find((m) => m.content === 'hi alice')!;
    const mine = (await alice.history(chat, null, 10)).find((m) => m.content === 'hello bob')!;
    expect(reply.reply_to).toBe(mine.id);

    await alice.edit(mine.id, 'hello bob (edited)');
    await until('bob sees the edit', async () => (await texts(bob, chat)).includes('hello bob (edited)'));
    await alice.delete(mine.id);
    await until('bob sees the delete', async () => (await texts(bob, chat)).includes('(deleted)'));

    // Marking read on one device moves the marker on the user's other device.
    const bob2 = await client('bob', false);
    await bob.send(chat, 'to both of my devices');
    await until('own other device gets the copy', async () => (await texts(bob2, chat)).includes('to both of my devices'));
    await alice.send(chat, 'unread one');
    await until('bob2 receives', async () => (await texts(bob2, chat)).includes('unread one'));
    await until('bob receives', async () => (await texts(bob, chat)).includes('unread one'));
    expect(await bob2.unread(chat)).toBe(1);
    await bob.markRead(chat);
    await until('read sync', async () => (await bob2.unread(chat)) === 0);

    // The safety number is the same on both sides.
    const a = await alice.safetyNumbers('bob');
    const b = await bob.safetyNumbers('alice');
    expect(a.length).toBeGreaterThan(0);
    expect(a[0]!.number).toBe(b[0]!.number);
  }, 60000);

  it('delivers to a device that was offline', async () => {
    const carol = await client('carol', true);
    const dave = await client('dave', true);
    const chat = await carol.openChat('dave');
    await dave.refreshState();
    await carol.send(chat, 'first');
    await until('dave gets first', async () => (await texts(dave, chat)).includes('first'));
    dave.stop();
    await carol.send(chat, 'while you were away');
    await until('carol keeps her copy', async () => (await texts(carol, chat)).includes('while you were away'));
    await dave.restore();
    await until('dave catches up', async () => (await texts(dave, chat)).includes('while you were away'));
  }, 60000);

  it('refuses an empty or oversized message', async () => {
    const erin = await client('erin', true);
    const chat = await erin.openChat('erin');
    await expect(erin.send(chat, '   ')).rejects.toThrow(/empty/);
    await expect(erin.send(chat, 'x'.repeat(4001))).rejects.toThrow(/longer/);
  }, 30000);
});
