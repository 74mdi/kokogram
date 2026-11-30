/**
 * Migration after the Cord to Kokogram rename. localStorage keys moved from `cord.*` to `kokogram.*`, and the
 * IndexedDB database from `cord` to `kokogram`. Existing installs keep their login, drafts, unsent messages,
 * cache and appearance: the old data is copied once, then removed. A new value is never overwritten.
 */
export const LEGACY_KEYS: [string, string][] = [
  ['cord.server', 'kokogram.server'],
  ['cord.ui', 'kokogram.ui'],
  ['cord.session', 'kokogram.session'],
];

export function migrateLocalStorage(storage: Pick<Storage, 'getItem' | 'setItem' | 'removeItem'> | undefined = typeof localStorage === 'undefined' ? undefined : localStorage): void {
  if (!storage) return;
  try {
    for (const [oldKey, newKey] of LEGACY_KEYS) {
      const v = storage.getItem(oldKey);
      if (v === null) continue;
      if (storage.getItem(newKey) === null) storage.setItem(newKey, v);
      storage.removeItem(oldKey);
    }
  } catch {
    /* storage blocked: nothing to migrate */
  }
}

const OLD_DB = 'cord';
const STORES: { name: string; inline: boolean }[] = [
  { name: 'kv', inline: false },
  { name: 'outbox', inline: true },
  { name: 'drafts', inline: false },
  { name: 'messages', inline: true },
  { name: 'touched', inline: false },
];

const req = <T>(r: IDBRequest<T>) => new Promise<T>((res, rej) => ((r.onsuccess = () => res(r.result)), (r.onerror = () => rej(r.error))));

/**
 * Copies every row of the old `cord` database into `target` (an open `kokogram` database with the same stores),
 * then deletes the old database. Does nothing when there is no old database. Safe to run on every start.
 */
export async function migrateIndexedDb(target: IDBDatabase): Promise<void> {
  if (typeof indexedDB === 'undefined') return;
  const old = await new Promise<IDBDatabase | null>((resolve) => {
    let r: IDBOpenDBRequest;
    try {
      r = indexedDB.open(OLD_DB);
    } catch {
      return resolve(null);
    }
    // The database did not exist: opening would create an empty one, so cancel that.
    r.onupgradeneeded = () => r.transaction?.abort();
    r.onsuccess = () => resolve(r.result);
    r.onerror = () => resolve(null);
    r.onblocked = () => resolve(null);
  });
  if (!old) return;
  try {
    const names = STORES.filter((s) => old.objectStoreNames.contains(s.name) && target.objectStoreNames.contains(s.name));
    if (names.length) {
      const rows = new Map<string, { keys: IDBValidKey[]; vals: unknown[] }>();
      const rtx = old.transaction(names.map((s) => s.name), 'readonly');
      for (const s of names) {
        const st = rtx.objectStore(s.name);
        rows.set(s.name, { keys: s.inline ? [] : await req(st.getAllKeys()), vals: await req(st.getAll()) });
      }
      const wtx = target.transaction(names.map((s) => s.name), 'readwrite');
      for (const s of names) {
        const st = wtx.objectStore(s.name);
        const { keys, vals } = rows.get(s.name)!;
        // Keep anything already written to the new database.
        vals.forEach((v, i) => (s.inline ? st.add(v).addEventListener('error', (e) => e.preventDefault()) : st.add(v, keys[i]).addEventListener('error', (e) => e.preventDefault())));
      }
      await new Promise<void>((res, rej) => ((wtx.oncomplete = () => res()), (wtx.onerror = () => rej(wtx.error)), (wtx.onabort = () => rej(wtx.error))));
    }
  } finally {
    old.close();
  }
  await new Promise<void>((res) => {
    const d = indexedDB.deleteDatabase(OLD_DB);
    d.onsuccess = d.onerror = d.onblocked = () => res();
  });
}
