import 'fake-indexeddb/auto';
import { describe, expect, it, vi } from 'vitest';
import { migrateLocalStorage } from './legacy';

const store = (init: Record<string, string>) => {
  const m = new Map(Object.entries(init));
  return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v), removeItem: (k: string) => void m.delete(k), m };
};

describe('rename migration', () => {
  it('moves cord.* localStorage keys to kokogram.* and never overwrites a new value', () => {
    const s = store({ 'cord.server': 'https://x', 'cord.ui': '{"theme":"dark"}', 'kokogram.ui': '{"theme":"light"}' });
    migrateLocalStorage(s);
    expect(s.m.get('kokogram.server')).toBe('https://x');
    expect(s.m.get('kokogram.ui')).toBe('{"theme":"light"}');
    expect([...s.m.keys()].some((k) => k.startsWith('cord.'))).toBe(false);
    migrateLocalStorage(s);
    expect(s.m.size).toBe(2);
  });

  it('copies the old cord IndexedDB (session, outbox, drafts, messages) into kokogram and deletes it', async () => {
    await new Promise<void>((res, rej) => {
      const r = indexedDB.open('cord', 1);
      r.onupgradeneeded = () => {
        const d = r.result;
        d.createObjectStore('kv');
        d.createObjectStore('outbox', { keyPath: 'client_id' });
        d.createObjectStore('drafts');
        d.createObjectStore('messages', { keyPath: ['channel_id', 'id'] }).createIndex('channel', 'channel_id');
        d.createObjectStore('touched');
      };
      r.onsuccess = () => {
        const d = r.result;
        const tx = d.transaction(['kv', 'outbox', 'drafts', 'messages'], 'readwrite');
        tx.objectStore('kv').put({ token: 't', username: 'alice' }, 'session');
        tx.objectStore('outbox').put({ client_id: 'x', channel_id: 1, content: 'unsent', reply_to: null, created: 1 });
        tx.objectStore('drafts').put('half a thought', 7);
        tx.objectStore('messages').put({ id: 5, channel_id: 1, author: 'a', client_id: 'c', content: 'hi', reply_to: null, created: 5, edited: null, deleted: false });
        tx.oncomplete = () => (d.close(), res());
        tx.onerror = () => rej(tx.error);
      };
    });
    vi.resetModules();
    const idb = await import('./idb');
    expect(await idb.kvGet('session')).toEqual({ token: 't', username: 'alice' });
    expect((await idb.outboxAll()).map((p) => p.content)).toEqual(['unsent']);
    expect(await idb.draftGet(7)).toBe('half a thought');
    expect((await idb.cacheGet(1)).map((m) => m.id)).toEqual([5]);
    const names = (await indexedDB.databases()).map((d) => d.name);
    expect(names).toContain('kokogram');
    expect(names).not.toContain('cord');
  });
});
