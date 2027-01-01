/**
 * Everything the browser keeps: the device identity, ratchet sessions, pinned identity keys, message history,
 * the outbox and a few settings. IndexedDB only. There is no silent fallback: an end-to-end encrypted client
 * that quietly forgets its keys would lose every conversation, so a missing IndexedDB is an error the caller
 * shows. Identity and session pickles are already encrypted by the crypto crate under the sealing key
 * (see keystore.ts); pins and messages are stored as they are, like the native cache.
 */
import type { Img, Keep } from './e2e';

export interface Msg {
  /** Local, per device, ascending. Orders the chat. */
  id: number;
  chat_id: number;
  author: string;
  client_id: string;
  content: string;
  image?: Img;
  reply_to: number | null;
  /** Seconds since the epoch. */
  created: number;
  edited: number | null;
  deleted: boolean;
}

/** A message waiting for the server. `prepared` holds the sealed envelopes once they exist, so a resend never
 *  encrypts the same payload twice. */
export interface OutRow {
  client_id: string;
  chat_id: number;
  kind: 'msg' | 'edit' | 'delete' | 'read' | 'receipt' | 'avatar' | 'name' | 'gkey';
  /** The text the UI shows while the message is pending. */
  content: string;
  image?: Img;
  reply_to: number | null;
  payload: string;
  prepared: { device_id: number; prekey: boolean; body: string }[] | null;
  created: number;
  /** Whether this store recorded the row as prepared: 'prepared', 'unprepared', 'queued' or absent for a row written
   *  before the app knew the difference. Only 'unprepared' has words on a screen; the others draw as they always did. */
  prep?: 'prepared' | 'unprepared' | 'queued';
  /** Why this row cannot go yet, when the reason is not the connection: the person it is for has no device. */
  waiting?: string;
  /** The server refused this one. It stays in the store so the screen can say so and offer a retry - a message a person
   *  wrote must never be deleted to make a queue simpler. */
  failed?: boolean;
}

const VERSION = 1;
/** Group sender-key state lives in `kv` under this prefix, so adding groups needed no schema change. */
export const GROUP_KEYS = 'g:';
const STORES = ['kv', 'pins', 'sessions', 'messages', 'outbox', 'reads', 'processed'] as const;
type StoreName = (typeof STORES)[number];

/** One database. The app opens `kokogram`; tests open one per simulated device. */
export function openStore(name = 'kokogram') {

  let opening: Promise<IDBDatabase> | null = null;

  function db(): Promise<IDBDatabase> {
    if (opening) return opening;
    opening = new Promise((resolve, reject) => {
      if (typeof indexedDB === 'undefined') return reject(new Error('This browser cannot store encryption keys (IndexedDB is unavailable).'));
      const req = indexedDB.open(name, VERSION);
      req.onupgradeneeded = () => {
        const d = req.result;
        d.createObjectStore('kv');
        d.createObjectStore('pins');
        d.createObjectStore('sessions');
        const m = d.createObjectStore('messages', { keyPath: 'id', autoIncrement: true });
        m.createIndex('chat', ['chat_id', 'id']);
        m.createIndex('ref', ['chat_id', 'author', 'client_id'], { unique: true });
        d.createObjectStore('outbox', { keyPath: 'client_id' });
        d.createObjectStore('reads');
        d.createObjectStore('processed');
      };
      req.onsuccess = () => {
        // Another tab upgrading or deleting the database must not leave this one holding a dead handle.
        req.result.onversionchange = () => {
          req.result.close();
          opening = null;
        };
        resolve(req.result);
      };
      req.onerror = () => reject(req.error ?? new Error('IndexedDB would not open.'));
      req.onblocked = () => reject(new Error('Close the other Kokogram tabs and reload.'));
    });
    opening.catch(() => (opening = null));
    return opening;
  }

  const wrap = <T>(r: IDBRequest<T>): Promise<T> =>
    new Promise((res, rej) => {
      r.onsuccess = () => res(r.result);
      r.onerror = () => rej(r.error);
    });

  /** Runs `fn` in one transaction and resolves once it has committed. */
  async function tx<T>(stores: StoreName[], mode: IDBTransactionMode, fn: (t: IDBTransaction) => Promise<T>): Promise<T> {
    const t = (await db()).transaction(stores, mode);
    const done = new Promise<void>((res, rej) => {
      t.oncomplete = () => res();
      t.onerror = () => rej(t.error);
      t.onabort = () => rej(t.error ?? new Error('transaction aborted'));
    });
    const out = await fn(t);
    await done;
    return out;
  }

  const kvGet = <T>(key: string): Promise<T | undefined> => tx(['kv'], 'readonly', (t) => wrap<T | undefined>(t.objectStore('kv').get(key)));
  const kvSet = (key: string, v: unknown): Promise<void> => tx(['kv'], 'readwrite', async (t) => void (await wrap(t.objectStore('kv').put(v, key))));
  const kvDel = (key: string): Promise<void> => tx(['kv'], 'readwrite', async (t) => void (await wrap(t.objectStore('kv').delete(key))));

  const pk = (user: string, device: number) => `${user}/${device}`;

  /** Pins and sessions for the E2EE layer. */
  const keep: Keep = {
    pinGet: (u, d) => tx(['pins'], 'readonly', (t) => wrap<string | undefined>(t.objectStore('pins').get(pk(u, d)))),
    pinPut: (u, d, i) => tx(['pins'], 'readwrite', async (t) => void (await wrap(t.objectStore('pins').put(i, pk(u, d))))),
    sessionGet: (u, d) => tx(['sessions'], 'readonly', (t) => wrap<{ identity: string; pickle: string } | undefined>(t.objectStore('sessions').get(pk(u, d)))),
    sessionPut: (u, d, identity, pickle) => tx(['sessions'], 'readwrite', async (t) => void (await wrap(t.objectStore('sessions').put({ identity, pickle }, pk(u, d)))))
  };

  const sessionDrop = (user: string, device: number): Promise<void> => tx(['sessions'], 'readwrite', async (t) => void (await wrap(t.objectStore('sessions').delete(pk(user, device)))));

  /** Safety numbers: every pinned device of a user, with the identity key we hold for it. */
  const pinsOf = (user: string): Promise<{ device: number; identity: string }[]> =>
    tx(['pins'], 'readonly', async (t) => {
      const s = t.objectStore('pins');
      const keys = (await wrap(s.getAllKeys())) as string[];
      const vals = (await wrap(s.getAll())) as string[];
      const out: { device: number; identity: string }[] = [];
      keys.forEach((k, i) => {
        const cut = k.lastIndexOf('/');
        if (k.slice(0, cut) === user) out.push({ device: Number(k.slice(cut + 1)), identity: vals[i]! });
      });
      return out.sort((a, b) => a.device - b.device);
    });

  /** Accepting a changed key: forget every pin and session for the user so the next send starts clean. */
  const forgetPeer = (user: string): Promise<void> =>
    tx(['pins', 'sessions'], 'readwrite', async (t) => {
      for (const name of ['pins', 'sessions'] as const) {
        const s = t.objectStore(name);
        const keys = (await wrap(s.getAllKeys())) as string[];
        for (const k of keys) if (k.slice(0, k.lastIndexOf('/')) === user) await wrap(s.delete(k));
      }
    });

  const isProcessed = (id: number): Promise<boolean> => tx(['processed'], 'readonly', async (t) => (await wrap(t.objectStore('processed').getKey(id))) !== undefined);
  const markProcessed = (id: number): Promise<void> => tx(['processed'], 'readwrite', async (t) => void (await wrap(t.objectStore('processed').put(1, id))));

  /** Stores a message. Returns it with its local id, or null when (chat, author, client id) is already there. */
  function putMessage(m: Omit<Msg, 'id'>): Promise<Msg | null> {
    return tx(['messages'], 'readwrite', async (t) => {
      const s = t.objectStore('messages');
      if ((await wrap(s.index('ref').getKey([m.chat_id, m.author, m.client_id]))) !== undefined) return null;
      const id = (await wrap(s.add(m))) as number;
      return { ...m, id };
    });
  }

  const findMessage = (chat: number, author: string, clientId: string): Promise<Msg | undefined> =>
    tx(['messages'], 'readonly', (t) => wrap<Msg | undefined>(t.objectStore('messages').index('ref').get([chat, author, clientId])));

  const getMessage = (id: number): Promise<Msg | undefined> => tx(['messages'], 'readonly', (t) => wrap<Msg | undefined>(t.objectStore('messages').get(id)));

  async function patchMessage(id: number, f: (m: Msg) => void): Promise<void> {
    await tx(['messages'], 'readwrite', async (t) => {
      const s = t.objectStore('messages');
      const m = await wrap<Msg | undefined>(s.get(id));
      if (!m) return;
      f(m);
      await wrap(s.put(m));
    });
  }

  const setContent = (id: number, content: string, edited: number) => patchMessage(id, (m) => ((m.content = content), (m.edited = edited)));
  const markDeleted = (id: number) => patchMessage(id, (m) => ((m.content = ''), (m.deleted = true)));

  /** Up to `limit` messages of a chat older than `before` (or the newest), oldest first. */
  function history(chat: number, before: number | null, limit: number): Promise<Msg[]> {
    return tx(['messages'], 'readonly', (t) => {
      const range = IDBKeyRange.bound([chat, 0], [chat, before === null ? Number.MAX_SAFE_INTEGER : before - 1]);
      return new Promise<Msg[]>((res, rej) => {
        const out: Msg[] = [];
        const c = t.objectStore('messages').index('chat').openCursor(range, 'prev');
        c.onerror = () => rej(c.error);
        c.onsuccess = () => {
          const cur = c.result;
          if (!cur || out.length >= limit) return res(out.reverse());
          out.push(cur.value as Msg);
          cur.continue();
        };
      });
    });
  }

  const readUpto = async (chat: number): Promise<number> => (await tx(['reads'], 'readonly', (t) => wrap<number | undefined>(t.objectStore('reads').get(chat)))) ?? 0;

  /** Moves the read marker forward. Returns whether it moved. */
  const setReadUpto = (chat: number, upto: number): Promise<boolean> =>
    tx(['reads'], 'readwrite', async (t) => {
      const s = t.objectStore('reads');
      const cur = (await wrap<number | undefined>(s.get(chat))) ?? 0;
      if (upto <= cur) return false;
      await wrap(s.put(upto, chat));
      return true;
    });

  /** Messages from other people in the chat that are newer than the read marker and not deleted. */
  async function unread(chat: number, me: string): Promise<number> {
    const upto = await readUpto(chat);
    return tx(['messages'], 'readonly', (t) => {
      const range = IDBKeyRange.bound([chat, upto + 1], [chat, Number.MAX_SAFE_INTEGER]);
      return new Promise<number>((res, rej) => {
        let n = 0;
        const c = t.objectStore('messages').index('chat').openCursor(range);
        c.onerror = () => rej(c.error);
        c.onsuccess = () => {
          const cur = c.result;
          if (!cur) return res(n);
          const m = cur.value as Msg;
          if (m.author !== me && !m.deleted) n++;
          cur.continue();
        };
      });
    });
  }

  const outboxPut = (o: OutRow): Promise<void> => tx(['outbox'], 'readwrite', async (t) => void (await wrap(t.objectStore('outbox').put(o))));
  const outboxDel = (clientId: string): Promise<void> => tx(['outbox'], 'readwrite', async (t) => void (await wrap(t.objectStore('outbox').delete(clientId))));
  /** Oldest first, so sends and their edits and deletes keep their order. */
  const outboxAll = async (): Promise<OutRow[]> => ((await tx(['outbox'], 'readonly', (t) => wrap<OutRow[]>(t.objectStore('outbox').getAll()))) as OutRow[]).sort((a, b) => a.created - b.created || (a.client_id < b.client_id ? -1 : 1));

  /** A fresh login is a new device on the server: it gets its own identity and starts with no sessions. History stays. */
  async function resetDevice(): Promise<void> {
    await tx(['kv', 'pins', 'sessions', 'outbox', 'processed'], 'readwrite', async (t) => {
      for (const s of ['pins', 'sessions', 'outbox', 'processed'] as const) await wrap(t.objectStore(s).clear());
      for (const k of ['identity', 'published']) await wrap(t.objectStore('kv').delete(k));
      // Group sender keys belong to the old device identity too.
      await wrap(t.objectStore('kv').delete(IDBKeyRange.bound(GROUP_KEYS, GROUP_KEYS + '\uffff')));
    });
  }

  /** Signing out: forget everything this browser held. */
  async function wipe(): Promise<void> {
    await tx([...STORES], 'readwrite', async (t) => {
      for (const s of STORES) await wrap(t.objectStore(s).clear());
    });
  }

  /**
   * Every message this browser holds whose text contains `query`, newest first. A search that only looked at the
   * chat on screen would miss the conversation the person is trying to find, so this walks the whole store.
   */
  async function searchMessages(query: string, limit = 100): Promise<Msg[]> {
    const needle = query.trim().toLowerCase();
    if (!needle) return [];
    const rows = (await tx(['messages'], 'readonly', (t) => wrap<Msg[]>(t.objectStore('messages').getAll()))) as Msg[];
    return rows.filter((m) => !m.deleted && m.content.toLowerCase().includes(needle)).sort((a, b) => b.created - a.created).slice(0, limit);
  }

  return { kvGet, kvSet, kvDel, keep, sessionDrop, pinsOf, forgetPeer, isProcessed, markProcessed, putMessage, findMessage, getMessage, patchMessage, setContent, markDeleted, history, readUpto, setReadUpto, unread, outboxPut, outboxDel, outboxAll, resetDevice, wipe, searchMessages };
}

export type Store = ReturnType<typeof openStore>;
