import 'fake-indexeddb/auto';
import { beforeEach, describe, expect, it } from 'vitest';
import { CACHE_CHANNELS, CACHE_PER_CHANNEL, cacheGet, cachePut, draftGet, draftSet, kvGet, kvSet, outboxAll, outboxDel, outboxPut, wipe } from './idb';
import type { Message } from './protocol';

const msg = (channel: number, id: number): Message => ({ id, channel_id: channel, author: 'a', client_id: 'c' + id, content: 'm' + id, reply_to: null, created: id, edited: null, deleted: false });

beforeEach(() => wipe());

describe('idb', () => {
  it('stores and clears the session key', async () => {
    await kvSet('session', { token: 't' });
    expect(await kvGet('session')).toEqual({ token: 't' });
    await wipe();
    expect(await kvGet('session')).toBeUndefined();
  });
  it('keeps the outbox until a message is acknowledged', async () => {
    await outboxPut({ client_id: 'x', channel_id: 1, content: 'hi', reply_to: null, created: 1 });
    await outboxPut({ client_id: 'y', channel_id: 1, content: 'yo', reply_to: null, created: 2 });
    expect((await outboxAll()).map((p) => p.client_id).sort()).toEqual(['x', 'y']);
    await outboxDel('x');
    expect((await outboxAll()).map((p) => p.client_id)).toEqual(['y']);
  });
  it('saves and removes drafts', async () => {
    await draftSet(7, 'half a thought');
    expect(await draftGet(7)).toBe('half a thought');
    await draftSet(7, '');
    expect(await draftGet(7)).toBeUndefined();
  });
  it('caches messages in order and keeps only the newest per channel', async () => {
    await cachePut(1, Array.from({ length: CACHE_PER_CHANNEL + 25 }, (_, i) => msg(1, i + 1)));
    const got = await cacheGet(1);
    expect(got.length).toBe(CACHE_PER_CHANNEL);
    expect(got[0].id).toBe(26);
    expect(got.at(-1)!.id).toBe(CACHE_PER_CHANNEL + 25);
  });
  it('updates a cached message in place', async () => {
    await cachePut(2, [msg(2, 1)]);
    await cachePut(2, [{ ...msg(2, 1), content: 'edited' }]);
    const got = await cacheGet(2);
    expect(got).toHaveLength(1);
    expect(got[0].content).toBe('edited');
  });
  it('evicts the least recently used channels', async () => {
    for (let c = 1; c <= CACHE_CHANNELS + 3; c++) {
      await cachePut(c, [msg(c, 1)]);
      await new Promise((r) => setTimeout(r, 2));
    }
    expect(await cacheGet(1)).toHaveLength(0);
    expect(await cacheGet(CACHE_CHANNELS + 3)).toHaveLength(1);
  });
});
