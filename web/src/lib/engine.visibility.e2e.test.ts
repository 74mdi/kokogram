// One real server and two real clients: a message that arrives while the tab is hidden must not be reported as read.
// This is the web half of the off-screen read-receipt fix; the core guard it exercises is set_visible in
// kokogram-client-core, and the Android and iOS clients report their lifecycle to the same core.
// Needs `bun` on the PATH and the WASM build (npm run crypto).
import 'fake-indexeddb/auto';
import { readFileSync } from 'node:fs';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { initCrypto } from './e2e';
import { Engine } from './engine';
import { openStore } from './idb';
import { startServer, until, type TestServer } from './testserver';

let server: TestServer;
let url: string;
const engines: Engine[] = [];

let dbCount = 0;
async function client(name: string): Promise<Engine> {
  const e = new Engine(url, 'test-' + dbCount, openStore('vis-' + dbCount++));
  engines.push(e);
  await e.signIn(name, 'correct horse battery', true);
  await until('socket', () => e.online);
  return e;
}

beforeAll(async () => {
  await initCrypto(readFileSync(new URL('./wasm/kokogram_crypto_bg.wasm', import.meta.url)));
  server = await startServer(0);
  url = server.url;
}, 30000);

afterAll(() => {
  for (const e of engines) e.stop();
  server?.stop();
});

describe('reading while the tab is hidden', () => {
  it('does not tell the other person a message was read while the tab is hidden', async () => {
    const alice = await client('vis-alice');
    const bob = await client('vis-bob');
    const aChat = await alice.openChat('vis-bob');
    const bChat = await bob.openChat('vis-alice');

    // The conversation is on screen, then the tab is hidden - the state a background tab is in.
    alice.setForeground(aChat);
    alice.setVisible(false);
    await bob.send(bChat, 'while you were away');
    await until('arrived', async () => (await alice.history(aChat, null, 50)).length > 0);

    // The message arrived in the open conversation, and the read path was walked with the tab hidden. A hidden tab has
    // not seen it, so the other person must not be told.
    await alice.markRead(aChat);
    await new Promise((r) => setTimeout(r, 1500));
    expect(await bob.peerRead(bChat)).toBeNull();

    // Back on screen with the conversation still open, the message is read for real - without anyone calling markRead
    // by hand, which is the path a reader actually takes.
    alice.setVisible(true);
    await until('receipt', async () => (await bob.peerRead(bChat)) !== null);
  }, 30000);
});
