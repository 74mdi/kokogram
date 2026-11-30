/**
 * A very small IndexedDB wrapper: key-value, outbox, drafts and a message cache.
 * Every call opens the shared connection once and resolves or rejects with the request result.
 * If IndexedDB is unavailable (private mode in some browsers) every call degrades to a no-op,
 * and the app works without persistence.
 */
import type { Message } from './protocol';
import { migrateIndexedDb } from './legacy';

export interface PendingRow {
  client_id: string;
  channel_id: number;
  content: string;
  reply_to: number | null;
  created: number;
}

const NAME = 'kokogram';
const VERSION = 1;
/** Newest messages kept per channel, and how many channels are kept in the cache. */
export const CACHE_PER_CHANNEL = 300;
export const CACHE_CHANNELS = 40;

let opening: Promise<IDBDatabase | null> | null = null;

function db(): Promise<IDBDatabase | null> {
  if (opening) return opening;
  opening = new Promise((resolve) => {
    if (typeof indexedDB === 'undefined') return resolve(null);
    let req: IDBOpenDBRequest;
    try {
      req = indexedDB.open(NAME, VERSION);
    } catch {
      return resolve(null);
    }
    req.onupgradeneeded = () => {
      const d = req.result;
      d.createObjectStore('kv');
      d.createObjectStore('outbox', { keyPath: 'client_id' });
      d.createObjectStore('drafts');
      const m = d.createObjectStore('messages', { keyPath: ['channel_id', 'id'] });
      m.createIndex('channel', 'channel_id');
      d.createObjectStore('touched');
    };
    req.onsuccess = () => {
      // Rename migration: bring over the old `cord` database once. A failure must not block the app.
      migrateIndexedDb(req.result).catch(() => {}).finally(() => resolve(req.result));
    };
    req.onerror = () => resolve(null);
    req.onblocked = () => resolve(null);
  });
  return opening;
}

function wrap<T>(r: IDBRequest<T>): Promise<T> {
  return new Promise((res, rej) => {
    r.onsuccess = () => res(r.result);
    r.onerror = () => rej(r.error);
  });
}

async function run<T>(stores: string[], mode: IDBTransactionMode, fn: (tx: IDBTransaction) => Promise<T>, fallback: T): Promise<T> {
  const d = await db();
  if (!d) return fallback;
  try {
    const tx = d.transaction(stores, mode);
    const out = await fn(tx);
    await new Promise<void>((res) => {
      tx.oncomplete = () => res();
      tx.onerror = () => res();
      tx.onabort = () => res();
      if (mode === 'readonly') res();
    });
    return out;
  } catch {
    return fallback;
  }
}

export const kvGet = <T>(key: string): Promise<T | undefined> => run(['kv'], 'readonly', (tx) => wrap<T | undefined>(tx.objectStore('kv').get(key)), undefined);
export const kvSet = (key: string, value: unknown): Promise<void> => run(['kv'], 'readwrite', async (tx) => void tx.objectStore('kv').put(value, key), undefined);
export const kvDel = (key: string): Promise<void> => run(['kv'], 'readwrite', async (tx) => void tx.objectStore('kv').delete(key), undefined);

export const outboxAll = (): Promise<PendingRow[]> => run(['outbox'], 'readonly', (tx) => wrap<PendingRow[]>(tx.objectStore('outbox').getAll()), []);
export const outboxPut = (p: PendingRow): Promise<void> => run(['outbox'], 'readwrite', async (tx) => void tx.objectStore('outbox').put(p), undefined);
export const outboxDel = (clientId: string): Promise<void> => run(['outbox'], 'readwrite', async (tx) => void tx.objectStore('outbox').delete(clientId), undefined);

export const draftGet = (channel: number): Promise<string | undefined> => run(['drafts'], 'readonly', (tx) => wrap<string | undefined>(tx.objectStore('drafts').get(channel)), undefined);
export const draftSet = (channel: number, text: string): Promise<void> =>
  run(['drafts'], 'readwrite', async (tx) => void (text ? tx.objectStore('drafts').put(text, channel) : tx.objectStore('drafts').delete(channel)), undefined);

/** Newest cached messages of a channel, oldest first. */
export const cacheGet = (channel: number): Promise<Message[]> =>
  run(['messages'], 'readonly', async (tx) => {
    const all = await wrap<Message[]>(tx.objectStore('messages').index('channel').getAll(channel));
    return all.sort((a, b) => a.id - b.id).slice(-CACHE_PER_CHANNEL);
  }, []);

/** Stores messages, then trims the channel to its newest CACHE_PER_CHANNEL and the cache to the most recently used channels. */
export const cachePut = (channel: number, msgs: Message[]): Promise<void> =>
  run(['messages', 'touched'], 'readwrite', async (tx) => {
    const store = tx.objectStore('messages');
    for (const m of msgs) store.put(m);
    tx.objectStore('touched').put(Date.now(), channel);
    const have = await wrap<Message[]>(store.index('channel').getAll(channel));
    if (have.length > CACHE_PER_CHANNEL) {
      have.sort((x, y) => x.id - y.id).slice(0, have.length - CACHE_PER_CHANNEL).forEach((m) => store.delete([m.channel_id, m.id]));
    }
    const t = tx.objectStore('touched');
    const stamps = await wrap<IDBValidKey[]>(t.getAllKeys());
    if (stamps.length > CACHE_CHANNELS) {
      const vals = await Promise.all(stamps.map(async (k) => [k, (await wrap<number>(t.get(k))) as number] as const));
      vals.sort((a, b) => a[1] - b[1]).slice(0, stamps.length - CACHE_CHANNELS).forEach(([k]) => {
        t.delete(k);
        const range = IDBKeyRange.bound([k, -Infinity], [k, Infinity]);
        store.delete(range);
      });
    }
  }, undefined);

export const cacheDelete = (channel: number, id: number): Promise<void> => run(['messages'], 'readwrite', async (tx) => void tx.objectStore('messages').delete([channel, id]), undefined);

/** Removes everything this app stored. Called on sign out. */
export const wipe = (): Promise<void> =>
  run(['kv', 'outbox', 'drafts', 'messages', 'touched'], 'readwrite', async (tx) => {
    for (const s of ['kv', 'outbox', 'drafts', 'messages', 'touched']) tx.objectStore(s).clear();
  }, undefined);
