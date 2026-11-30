// Recovery phrase against the real Bun server: sign-up makes it, it signs a lost account back in, and it is replaced
// only with the password. A file of its own, because the sign-in limit is shared by every call from one address.
import 'fake-indexeddb/auto';
import { readFileSync } from 'node:fs';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { initCrypto } from './e2e';
import { Engine } from './engine';
import { openStore } from './idb';
import { startServer, until, type TestServer } from './testserver';

let server: TestServer;
const engines: Engine[] = [];
let dbCount = 0;
const engine = (device: string) => {
  const e = new Engine(server.url, device, openStore('rec-' + dbCount++));
  engines.push(e);
  return e;
};

beforeAll(async () => {
  await initCrypto(readFileSync(new URL('./wasm/kokogram_crypto_bg.wasm', import.meta.url)));
  server = await startServer(1);
}, 30000);

afterAll(() => {
  for (const e of engines) e.stop();
  server?.stop();
});

describe('recovery phrase', () => {
  it('is made at sign-up, signs a lost account back in and signs the old device out', async () => {
    const old = engine('laptop');
    await old.signIn('dana', 'correct horse battery', true);
    await until('socket', () => old.online);
    const phrase = (await old.recoveryPhrase())!;
    expect(phrase.split(' ')).toHaveLength(12);
    expect(await old.recoveryUnconfirmed()).toBe(true);
    await old.confirmRecoverySaved();
    expect(await old.recoveryUnconfirmed()).toBe(false);
    expect(await old.api.recoveryIsSet()).toBe(true);

    const lost = engine('phone');
    // A phrase that is not 12 known words with a good checksum never leaves the device.
    await expect(lost.recoverAccount('dana', 'not twelve words', 'brand new password')).rejects.toThrow(/valid recovery phrase/);
    await expect(lost.recoverAccount('dana', phrase.split(' ').reverse().join(' '), 'brand new password')).rejects.toThrow(/valid recovery phrase/);
    await lost.recoverAccount('dana', phrase.toUpperCase(), 'brand new password');
    await until('the recovered device connects', () => lost.online);
    expect(await lost.recoveryPhrase()).toBe(phrase);
    expect(await lost.recoveryUnconfirmed()).toBe(false);
    await until('the old device is signed out', () => old.username === null);

    const again = engine('tablet');
    await expect(again.signIn('dana', 'correct horse battery', false)).rejects.toThrow();
    await again.signIn('dana', 'brand new password', false);
    expect(await again.recoveryPhrase()).toBeUndefined();
  });

  it('is replaced only with the password, and the old phrase stops working', async () => {
    const dev = engine('laptop');
    await dev.signIn('erin', 'correct horse battery', true);
    const first = (await dev.recoveryPhrase())!;
    await expect(dev.newRecoveryPhrase('wrong password')).rejects.toThrow();
    const second = await dev.newRecoveryPhrase('correct horse battery');
    expect(second).not.toBe(first);
    expect(await dev.recoveryPhrase()).toBe(second);
    const lost = engine('phone');
    await expect(lost.recoverAccount('erin', first, 'brand new password')).rejects.toThrow();
    await lost.recoverAccount('erin', second, 'brand new password');
  });
});
