import 'fake-indexeddb/auto';
import { beforeEach, describe, expect, it } from 'vitest';
import { openStore, type Msg, type Store, type OutRow } from './idb';
import { sealingKey } from './keystore';

let db: Store;
const m = (chat: number, author: string, cid: string): Omit<Msg, 'id'> => ({ chat_id: chat, author, client_id: cid, content: 'text ' + cid, reply_to: null, created: 1, edited: null, deleted: false });
const out = (cid: string, created: number): OutRow => ({ client_id: cid, chat_id: 1, kind: 'msg', content: 'hi', reply_to: null, payload: '{}', prepared: null, created });

const { findMessage, forgetPeer, history, isProcessed, keep, kvGet, kvSet, markDeleted, markProcessed, outboxAll, outboxDel, outboxPut, pinsOf, putMessage, readUpto, setContent, setReadUpto, unread, wipe } = (db = openStore('t'));
beforeEach(() => wipe());

describe('messages', () => {
  it('assigns ascending local ids and refuses a duplicate (chat, author, client id)', async () => {
    const a = await putMessage(m(1, 'bob', 'a'));
    const b = await putMessage(m(1, 'bob', 'b'));
    expect(a!.id).toBeLessThan(b!.id);
    expect(await putMessage(m(1, 'bob', 'a'))).toBeNull();
    expect(await putMessage(m(1, 'eve', 'a'))).not.toBeNull();
    expect((await findMessage(1, 'bob', 'b'))!.id).toBe(b!.id);
  });
  it('pages history oldest first and per chat', async () => {
    for (let i = 0; i < 5; i++) await putMessage(m(1, 'bob', 'c' + i));
    await putMessage(m(2, 'bob', 'other'));
    const newest = await history(1, null, 3);
    expect(newest.map((x) => x.client_id)).toEqual(['c2', 'c3', 'c4']);
    const older = await history(1, newest[0]!.id, 3);
    expect(older.map((x) => x.client_id)).toEqual(['c0', 'c1']);
  });
  it('edits and deletes in place', async () => {
    const a = (await putMessage(m(1, 'bob', 'a')))!;
    await setContent(a.id, 'new', 9);
    expect(await findMessage(1, 'bob', 'a')).toMatchObject({ content: 'new', edited: 9 });
    await markDeleted(a.id);
    expect(await findMessage(1, 'bob', 'a')).toMatchObject({ content: '', deleted: true });
  });
  it('counts unread from others after the read marker, ignoring own and deleted messages', async () => {
    const a = (await putMessage(m(1, 'bob', 'a')))!;
    await putMessage(m(1, 'me', 'mine'));
    const c = (await putMessage(m(1, 'bob', 'c')))!;
    await putMessage(m(1, 'bob', 'd'));
    await markDeleted(c.id);
    expect(await unread(1, 'me')).toBe(2);
    expect(await setReadUpto(1, a.id)).toBe(true);
    expect(await setReadUpto(1, a.id)).toBe(false);
    expect(await readUpto(1)).toBe(a.id);
    expect(await unread(1, 'me')).toBe(1);
  });
});

describe('keys and the rest', () => {
  it('keeps pins and sessions per device and forgets a peer completely', async () => {
    await keep.pinPut('bob', 1, 'k1');
    await keep.pinPut('bob', 2, 'k2');
    await keep.pinPut('bobby', 1, 'other');
    await keep.sessionPut('bob', 1, 'k1', 'pickle');
    expect(await pinsOf('bob')).toEqual([{ device: 1, identity: 'k1' }, { device: 2, identity: 'k2' }]);
    expect(await keep.sessionGet('bob', 1)).toEqual({ identity: 'k1', pickle: 'pickle' });
    await forgetPeer('bob');
    expect(await pinsOf('bob')).toEqual([]);
    expect(await keep.sessionGet('bob', 1)).toBeUndefined();
    expect(await pinsOf('bobby')).toHaveLength(1);
  });
  it('keeps the outbox in send order until acknowledged', async () => {
    await outboxPut(out('y', 2));
    await outboxPut(out('x', 1));
    expect((await outboxAll()).map((p) => p.client_id)).toEqual(['x', 'y']);
    await outboxDel('x');
    expect((await outboxAll()).map((p) => p.client_id)).toEqual(['y']);
  });
  it('remembers processed envelopes', async () => {
    expect(await isProcessed(7)).toBe(false);
    await markProcessed(7);
    expect(await isProcessed(7)).toBe(true);
  });
  it('wipe forgets everything', async () => {
    await kvSet('x', 1);
    await putMessage(m(1, 'bob', 'a'));
    await wipe();
    expect(await kvGet('x')).toBeUndefined();
    expect(await history(1, null, 10)).toEqual([]);
  });
});

describe('sealing key', () => {
  it('is 32 random bytes, stable across calls, and never stored in the clear', async () => {
    const k = await sealingKey(db);
    expect(k).toHaveLength(32);
    expect(await sealingKey(db)).toEqual(k);
    const stored = (await kvGet<{ wrapper: CryptoKey; ct: ArrayBuffer }>('sealing-key'))!;
    expect(stored.wrapper.extractable).toBe(false);
    expect(new Uint8Array(stored.ct)).not.toEqual(k);
  });
});
