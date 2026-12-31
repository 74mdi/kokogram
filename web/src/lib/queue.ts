// The queue of messages that have not gone out yet is the one piece of text the web client has to keep after it has been
// typed, so it is written sealed rather than in the clear: the words live in the clear only for as long as it takes to
// send them. The construction is not here. The derivation, the cipher, the nonce length and the format live in
// kokogram-crypto::seal, the same functions the desktop, Android and iOS apps write this queue with, and they reach this
// file through the wasm build. What is here is only the IndexedDB side: which fields of a row are sealed, and what a row
// written by a build that stored its text in the clear reads like.
import type { OutRow, Store } from './idb';
import { openPayload, payloadKey, sealPayload } from './wasm/kokogram_crypto';

/** The crate's format prefix. Repeated here only so a row can be recognised as sealed without opening it. */
const PREFIX = 'enc:v1:';
/** The crate's nonce length, in bytes. */
const NONCE = 12;

const isSealed = (s: string): boolean => s.startsWith(PREFIX);

/** The subkey the queue is sealed under, derived by the crate from this device's storage key. */
export const queueKey = (storageKey: Uint8Array): Uint8Array => payloadKey(storageKey);

function sealField(key: Uint8Array, text: string): string {
  if (text === '' || isSealed(text)) return text;
  return sealPayload(key, crypto.getRandomValues(new Uint8Array(NONCE)), text);
}

function openText(key: Uint8Array, stored: string): string {
  return stored === '' ? '' : openPayload(key, stored);
}

/**
 * Seals the two text fields a queued row carries. Empty stays empty: a group-key row has no text to protect.
 *
 * A field that is already sealed is left exactly as it is, which is what makes this safe to call on a row that has been
 * stored once already: the row's sealed body is written once, at the moment it is queued, and no later pass may rewrite
 * it. Sealing it again would give the same words a different nonce, and a store cannot tell a rewrite of the same row
 * from a new one.
 */
export const sealRow = (key: Uint8Array, row: OutRow): OutRow => ({ ...row, content: sealField(key, row.content), payload: sealField(key, row.payload) });

/** Reads a stored row back. A row without the prefix was written before the queue was sealed, and comes back as it is. */
export const openRow = (key: Uint8Array, row: OutRow): OutRow => ({ ...row, content: openText(key, row.content), payload: openText(key, row.payload) });

/** Whether this row still holds its text in the clear, which is the state the notice is about. */
export const plainRow = (row: OutRow): boolean => (row.content !== '' && !isSealed(row.content)) || (row.payload !== '' && !isSealed(row.payload));

/**
 * Seals every row a build before this one left in the clear, so the database stops holding message text after the first
 * open. A row that cannot be sealed stays as it was: losing a queued message to a migration is worse than a row in the
 * clear, and the read path still understands it. Returns whether every row is sealed afterwards.
 */
export async function resealQueue(store: Store, key: Uint8Array): Promise<boolean> {
  for (const row of await store.outboxAll()) {
    if (!plainRow(row)) continue;
    try {
      await store.outboxPut(sealRow(key, row));
    } catch {
      // Left as it was; the answer below says the queue is not sealed, which is what the person is told.
    }
  }
  return (await store.outboxAll()).every((row) => !plainRow(row));
}

/**
 * The decision the line is about, as the core makes it on its own file: the record written when a scan found nothing in
 * the clear is still there, and a scan taken now still finds nothing in the clear.
 *
 * Both halves matter. The record alone is a claim about a scan that may have looked at no rows at all; a scan alone could
 * be reading a database the record was never written for. And a store with no record is "cannot confirm", which is the
 * state the line exists for - not "sealed", which is the answer that looks right over an empty set.
 */
export function queueIsSealed(record: string | undefined, rows: OutRow[]): boolean {
  return record === '1' && rows.every((row) => !plainRow(row));
}
