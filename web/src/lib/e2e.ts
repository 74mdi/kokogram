// End-to-end encryption glue for the web client: what goes inside an envelope, and sealing and opening it per
// device. The same design as kokogram-client-core/src/e2e.rs. All cryptography is the Rust crate over WASM;
// this file only decides when to open a session, which key to pin and what a payload looks like.
import init, { Identity, Session, initSync } from './wasm/kokogram_crypto';
import type { OutEnvelope } from './protocol';
import { IMAGE_MAX_BYTES, IMAGE_MAX_SIDE, IMAGE_TYPES } from './rules';

export { Identity, Session };

/** Loads the WASM once. In Node (tests) pass the module bytes; in the browser the bundler supplies the URL. */
export async function initCrypto(bytes?: BufferSource): Promise<void> {
  if (bytes) initSync({ module: bytes });
  else await init();
}

export interface Ref {
  author: string;
  id: string;
}

/** A picture inside a message: the file bytes in base64, so it is sealed with the text and the server never sees it. */
export interface Img {
  mime: string;
  data: string;
  w: number;
  h: number;
}

const B64 = /^[A-Za-z0-9+/]*={0,2}$/;
export const imgBytes = (i: Img) => Math.floor((i.data.length * 3) / 4) - (i.data.endsWith('==') ? 2 : i.data.endsWith('=') ? 1 : 0);

/** True for an image this client is willing to store and draw. */
export function isImg(v: unknown): v is Img {
  if (typeof v !== 'object' || v === null) return false;
  const i = v as Img;
  return (
    (IMAGE_TYPES as readonly string[]).includes(i.mime) &&
    typeof i.data === 'string' && i.data.length > 0 && i.data.length % 4 === 0 && B64.test(i.data) && imgBytes(i) <= IMAGE_MAX_BYTES &&
    Number.isInteger(i.w) && Number.isInteger(i.h) && i.w >= 1 && i.h >= 1 && i.w <= IMAGE_MAX_SIDE && i.h <= IMAGE_MAX_SIDE
  );
}

/** What a sealed envelope carries. The server never sees any of it. */
export type Payload =
  | { kind: 'msg'; id: string; text: string; reply?: Ref; image?: Img; ts: number }
  | { kind: 'edit'; target: string; text: string; ts: number }
  | { kind: 'delete'; target: string }
  /** Sent to your own devices: this chat is read up to `upto`. */
  | { kind: 'read'; upto: Ref }
  /** The sender's profile picture, or null to remove it. Only ever applies to the sender. */
  | { kind: 'avatar'; image: Img | null; ts: number }
  /** A well-formed payload of a kind this version does not know. Dropped quietly so newer clients can add kinds. */
  | { kind: 'ignored' };

const isRef = (v: unknown): v is Ref => typeof v === 'object' && v !== null && typeof (v as Ref).author === 'string' && typeof (v as Ref).id === 'string';

/** Parses a decrypted payload. Returns null for anything that is not a known, well-formed payload. */
export function parsePayload(bytes: Uint8Array): Payload | null {
  let v: unknown;
  try {
    v = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes));
  } catch {
    return null;
  }
  if (typeof v !== 'object' || v === null) return null;
  const o = v as Record<string, unknown>;
  const str = (k: string) => typeof o[k] === 'string';
  const num = (k: string) => typeof o[k] === 'number' && Number.isFinite(o[k]);
  switch (o.kind) {
    case 'msg':
      if (!str('id') || !str('text') || !num('ts') || (o.reply !== undefined && !isRef(o.reply)) || (o.image !== undefined && !isImg(o.image))) return null;
      return { kind: 'msg', id: o.id as string, text: o.text as string, ...(o.reply === undefined ? {} : { reply: o.reply as Ref }), ...(o.image === undefined ? {} : { image: o.image as Img }), ts: o.ts as number };
    case 'edit':
      return str('target') && str('text') && num('ts') ? { kind: 'edit', target: o.target as string, text: o.text as string, ts: o.ts as number } : null;
    case 'delete':
      return str('target') ? { kind: 'delete', target: o.target as string } : null;
    case 'read':
      return isRef(o.upto) ? { kind: 'read', upto: o.upto } : null;
    case 'avatar':
      return num('ts') && (o.image === null || isImg(o.image)) ? { kind: 'avatar', image: o.image as Img | null, ts: o.ts as number } : null;
    default:
      return typeof o.kind === 'string' ? { kind: 'ignored' } : null;
  }
}

export const payloadBytes = (p: Payload): Uint8Array => new TextEncoder().encode(JSON.stringify(p));

/** Where pins and session pickles live. IndexedDB in the app, a Map in tests. */
export interface Keep {
  pinGet(user: string, device: number): Promise<string | undefined>;
  pinPut(user: string, device: number, identity: string): Promise<void>;
  sessionGet(user: string, device: number): Promise<{ identity: string; pickle: string } | undefined>;
  sessionPut(user: string, device: number, identity: string, pickle: string): Promise<void>;
}

/** A bundle as the server returns it, plus nothing else the crypto does not need. */
export interface BundleJson {
  identity_key: string;
  signing_key: string;
  signed_prekey: { id: number; key: string; signature: string };
  one_time_prekey: { id: number; key: string } | null;
}

export type E2eFailure =
  /** The peer device now holds a different identity than the one we pinned. */
  | 'key-changed'
  /** No session yet: fetch this device's bundle and try again. */
  | 'need-bundle'
  /** A prekey frame starts a session and we do not know who sent it: look up their identity key. */
  | 'need-identity'
  /** The ciphertext was malformed, replayed or for another session. */
  | 'crypto';

export class E2eError extends Error {
  constructor(public kind: E2eFailure, public user = '') {
    super(kind);
  }
}

async function pin(keep: Keep, user: string, device: number, identity: string): Promise<void> {
  const p = await keep.pinGet(user, device);
  if (p === undefined) await keep.pinPut(user, device, identity);
  else if (p !== identity) throw new E2eError('key-changed', user);
}

async function load(keep: Keep, key: Uint8Array, user: string, device: number): Promise<Session | null> {
  const row = await keep.sessionGet(user, device);
  if (!row) return null;
  try {
    return Session.fromEncrypted(row.pickle, key, row.identity);
  } catch {
    return null;
  }
}

async function save(keep: Keep, key: Uint8Array, user: string, device: number, s: Session): Promise<void> {
  await keep.sessionPut(user, device, s.theirIdentity(), s.toEncrypted(key));
}

export async function hasSession(keep: Keep, user: string, device: number): Promise<boolean> {
  return (await keep.sessionGet(user, device)) !== undefined;
}

/** Seals `plaintext` for one device. `identity` is the identity key the server lists for it. With no session
 *  yet, `bundle` must hold that device's bundle. */
export async function seal(keep: Keep, key: Uint8Array, me: Identity, user: string, device: number, identity: string, bundle: BundleJson | undefined, plaintext: Uint8Array): Promise<OutEnvelope> {
  await pin(keep, user, device, identity);
  let session = await load(keep, key, user, device);
  if (!session || session.theirIdentity() !== identity) {
    if (!bundle) throw new E2eError('need-bundle');
    if (bundle.identity_key !== identity) throw new E2eError('key-changed', user);
    try {
      session = me.createOutbound(JSON.stringify(bundle));
    } catch {
      throw new E2eError('crypto');
    }
  }
  let wire: { prekey: boolean; body: string };
  try {
    wire = JSON.parse(session.encrypt(plaintext));
  } catch {
    throw new E2eError('crypto');
  }
  await save(keep, key, user, device, session);
  return { device_id: device, prekey: wire.prekey, body: wire.body };
}

/** Opens an envelope from `user`'s `device`. Throws `need-identity` when a prekey frame starts a session and the
 *  caller must say which identity key that device holds. */
export async function open(keep: Keep, key: Uint8Array, me: Identity, user: string, device: number, identity: string | undefined, prekey: boolean, body: string): Promise<Uint8Array> {
  const s = await load(keep, key, user, device);
  if (s) {
    await pin(keep, user, device, s.theirIdentity());
    try {
      const plain = s.decrypt(prekey, body);
      await save(keep, key, user, device, s);
      return plain;
    } catch {
      // A prekey frame our session cannot read starts a new session: the peer reset.
      if (!prekey) throw new E2eError('crypto');
    }
  }
  if (!prekey) throw new E2eError('crypto');
  if (identity === undefined) throw new E2eError('need-identity');
  await pin(keep, user, device, identity);
  try {
    const opened = me.createInbound(identity, prekey, body);
    const session = opened.takeSession();
    const plain = opened.plaintext;
    await save(keep, key, user, device, session);
    return plain;
  } catch {
    throw new E2eError('crypto');
  }
}
