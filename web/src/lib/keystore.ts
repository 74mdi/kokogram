/**
 * The sealing key. The crypto crate pickles the identity and every session under a 32-byte key. That key is
 * random, and it lives in IndexedDB only wrapped (AES-GCM) by a WebCrypto key that is non-extractable: page
 * script can ask the browser to use that key, but cannot read its bytes, so a copied database does not open.
 * Script running on this origin can still unwrap while it runs. That is the limit of any browser client, and
 * docs/crypto.md says so.
 */
import type { Store } from './idb';

interface Wrapped {
  wrapper: CryptoKey;
  iv: Uint8Array;
  ct: ArrayBuffer;
}

/** The 32-byte sealing key for this browser profile. Creates it on first use. */
export async function sealingKey(db: Store): Promise<Uint8Array> {
  const w = await db.kvGet<Wrapped>('sealing-key');
  if (w) {
    const raw = await crypto.subtle.decrypt({ name: 'AES-GCM', iv: w.iv as BufferSource }, w.wrapper, w.ct);
    return new Uint8Array(raw);
  }
  const key = crypto.getRandomValues(new Uint8Array(32));
  const wrapper = await crypto.subtle.generateKey({ name: 'AES-GCM', length: 256 }, false, ['encrypt', 'decrypt']);
  const iv = crypto.getRandomValues(new Uint8Array(12));
  const ct = await crypto.subtle.encrypt({ name: 'AES-GCM', iv }, wrapper, key);
  await db.kvSet('sealing-key', { wrapper, iv, ct } satisfies Wrapped);
  return key;
}
