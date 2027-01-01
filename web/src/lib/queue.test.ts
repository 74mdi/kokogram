// The queue of messages that have not gone out yet is sealed on the way to IndexedDB. These tests check the store
// itself rather than the engine: the point is that the plaintext is not in the database, so they read the rows back
// with the store's own reader, not through the opener that would hide it.
import 'fake-indexeddb/auto';
import { readFileSync } from 'node:fs';
import { beforeAll, beforeEach, describe, expect, it } from 'vitest';
import { initCrypto } from './e2e';
import { openStore, type OutRow, type Store } from './idb';
import { sealingKey } from './keystore';
import { openPayload } from './wasm/kokogram_crypto';
import { openRow, plainRow, queueIsSealed, queueKey, resealQueue, sealRow } from './queue';

/** The crate's opener, which the previous build called the same way. */
const openPayloadText = (k: Uint8Array, stored: string): string => openPayload(k, stored);

const WORDS = 'meet me at the harbour at seven';
let db: Store;
let key: Uint8Array;

const row = (clientId: string, content: string, payload: string): OutRow => ({ client_id: clientId, chat_id: 1, kind: 'msg', content, reply_to: null, payload, prepared: null, created: 1 });

beforeAll(async () => {
  await initCrypto(readFileSync(new URL('./wasm/kokogram_crypto_bg.wasm', import.meta.url)));
}, 30000);

beforeEach(async () => {
  db = openStore('queue-seal-' + Math.random());
  await db.wipe();
  key = queueKey(await sealingKey(db));
});

/**
 * The previous build's reader, quoted from v0.12.61:src/lib/queue.ts. It knows nothing about `prep`, `waiting` or `failed`
 * and it is what a browser that has not reloaded since the update is still running.
 */
const openRowAsThePreviousBuildDid = (k: Uint8Array, r: OutRow): OutRow => {
  const open = (stored: string): string => (stored === '' ? '' : openPayloadText(k, stored));
  return { ...r, content: open(r.content), payload: open(r.payload) };
};

describe('a store this build wrote, read by the build before it', () => {
  it('gives the previous reader the words, and the fields it never heard of do not trouble it', async () => {
    const written = sealRow(key, {
      ...row('d', WORDS, JSON.stringify({ kind: 'msg', id: 'd', text: WORDS })),
      prep: 'unprepared',
      waiting: 'this will go when alice opens Kokogram on a device',
      failed: false,
    });
    await db.outboxPut(written);
    const stored = (await db.outboxAll()).find((r) => r.client_id === 'd')!;
    // The old reader: it spreads the row, so the three fields it does not know about travel through untouched and the
    // words come back exactly as they were written.
    const old = openRowAsThePreviousBuildDid(key, stored);
    expect(old.content).toBe(WORDS);
    expect(old.payload).toBe(JSON.stringify({ kind: 'msg', id: 'd', text: WORDS }));
    // And the store is still sealed by the old build's own test, which is the answer that matters: nothing in the clear.
    expect(plainRow(stored)).toBe(false);
  });
});

describe('the sealed queue', () => {
  it('leaves no plaintext in the store, and reads the row back to its words', async () => {
    await db.outboxPut(sealRow(key, row('a', WORDS, JSON.stringify({ kind: 'msg', id: 'a', text: WORDS }))));

    // Read the database back the way anything else would, without the opener: the words must not be there.
    const stored = (await db.outboxAll())[0]!;
    expect(stored.content.startsWith('enc:v1:')).toBe(true);
    expect(JSON.stringify(stored)).not.toContain('harbour');
    expect(JSON.stringify(stored)).not.toContain(WORDS);

    const opened = openRow(key, stored);
    expect(opened.content).toBe(WORDS);
    expect(JSON.parse(opened.payload)).toMatchObject({ text: WORDS });
  });

  it('does not write the same row twice: the nonce is fresh for each seal', async () => {
    const a = sealRow(key, row('a', WORDS, 'p'));
    const b = sealRow(key, row('a', WORDS, 'p'));
    expect(a.content).not.toBe(b.content);
    expect(openRow(key, a).content).toBe(WORDS);
    expect(openRow(key, b).content).toBe(WORDS);
  });

  it('seals what an older build left in the clear, and says the queue is sealed only once it is', async () => {
    // Exactly what a build before this one wrote: the text as it was typed.
    await db.outboxPut(row('old', WORDS, JSON.stringify({ text: WORDS })));
    expect((await db.outboxAll()).some(plainRow)).toBe(true);

    expect(await resealQueue(db, key)).toBe(true);
    const stored = (await db.outboxAll())[0]!;
    expect(plainRow(stored)).toBe(false);
    expect(JSON.stringify(stored)).not.toContain('harbour');
    expect(openRow(key, stored).content).toBe(WORDS);
  });

  it('leaves an empty row empty, so a group-key row carries no text to protect', async () => {
    const sealed = sealRow(key, row('g', '', ''));
    expect(sealed.content).toBe('');
    expect(sealed.payload).toBe('');
    expect(plainRow(sealed)).toBe(false);
  });

  it('a row sealed under another key is not silently readable', async () => {
    await db.outboxPut(sealRow(key, row('a', WORDS, 'p')));
    const other = new Uint8Array(32).fill(4);
    const stored = (await db.outboxAll())[0]!;
    expect(() => openRow(other, stored)).toThrow();
  });
});

describe('a row is sealed once and never re-sealed', () => {
  it('sealing a row that is already sealed leaves it byte for byte the same', async () => {
    const once = sealRow(key, row('a', WORDS, JSON.stringify({ text: WORDS })));
    const twice = sealRow(key, once);
    expect(twice.content).toBe(once.content);
    expect(twice.payload).toBe(once.payload);
    // Which is what makes a later pass safe: it writes the stored row, not the opened one. Writing an opened row back
    // would seal the same words under a fresh nonce - a different row as far as any store is concerned - which is how a
    // queue becomes a loop that never settles. The engine does that through markPrepared, and the test below covers it.
  });

  it('the body survives a second pass unchanged while the rest of the row may change', async () => {
    await db.outboxPut(sealRow(key, row('a', WORDS, 'p')));
    const first = (await db.outboxAll())[0]!;
    // What a later pass does: add the envelopes the row is waiting to send, and nothing else.
    await db.outboxPut({ ...first, prepared: [{ device_id: 1, prekey: false, body: 'sealed envelope' }] });
    const second = (await db.outboxAll())[0]!;
    expect(second.content).toBe(first.content);
    expect(second.payload).toBe(first.payload);
    expect(second.prepared).toHaveLength(1);
    expect(openRow(key, second).content).toBe(WORDS);
  });
});

describe('the answer the line is about', () => {
  const sealed = () => sealRow(key, row('a', WORDS, 'p'));
  const plain = () => row('a', WORDS, 'p');

  it('is sealed only when the record is there and the scan finds nothing in the clear', () => {
    expect(queueIsSealed('1', [sealed()])).toBe(true);
    // A record without a matching scan is a claim, not an answer.
    expect(queueIsSealed('1', [plain()])).toBe(false);
    // A scan without a record is a database the record was never written for.
    expect(queueIsSealed(undefined, [sealed()])).toBe(false);
    expect(queueIsSealed(undefined, [])).toBe(false);
  });

  it('does not answer "sealed" for a store that holds nothing at all', () => {
    // The case the parent named: a universal over an empty set is true, and "sealed" over an empty scan would be a yes
    // nobody earned. With no record the answer is cannot confirm.
    expect(queueIsSealed(undefined, [])).toBe(false);
    // And with the record it is sealed, because a scan did run and found nothing - which is what the record means.
    expect(queueIsSealed('1', [])).toBe(true);
  });
});
