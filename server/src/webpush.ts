// Web Push for browsers: message encryption (RFC 8291, aes128gcm) and VAPID (RFC 8292), on WebCrypto only.
// The payload we send is a bare chat id, so the push service learns nothing about a message. The encryption is
// still required: browsers refuse a push without it.
import type { Db } from "./db.ts";

type Bytes = Uint8Array<ArrayBuffer>;
const utf8 = (s: string): Bytes => new Uint8Array(new TextEncoder().encode(s));

export function b64u(b: Bytes): string {
  return Buffer.from(b).toString("base64url");
}
export function unb64u(s: string): Bytes {
  return new Uint8Array(Buffer.from(s, "base64url"));
}
const cat = (...p: Bytes[]): Bytes => {
  const out = new Uint8Array(p.reduce((n, x) => n + x.length, 0));
  let o = 0;
  for (const x of p) { out.set(x, o); o += x.length; }
  return out;
};

async function hkdf(salt: Bytes, ikm: Bytes, info: Bytes, bytes: number): Promise<Bytes> {
  const k = await crypto.subtle.importKey("raw", ikm, "HKDF", false, ["deriveBits"]);
  return new Uint8Array(await crypto.subtle.deriveBits({ name: "HKDF", hash: "SHA-256", salt, info }, k, bytes * 8));
}

export interface SenderKey { publicRaw: Bytes; privateKey: CryptoKey }

export async function newSenderKey(): Promise<SenderKey> {
  const kp = (await crypto.subtle.generateKey({ name: "ECDH", namedCurve: "P-256" }, true, ["deriveBits"])) as CryptoKeyPair;
  return { publicRaw: new Uint8Array(await crypto.subtle.exportKey("raw", kp.publicKey)), privateKey: kp.privateKey };
}

/** The body of a push message for the subscription's `p256dh` and `auth`. `sender` and `salt` are random unless a test pins them. */
export async function encryptPush(payload: Bytes, p256dh: string, auth: string, sender?: SenderKey, salt?: Bytes): Promise<Bytes> {
  const uaPub = unb64u(p256dh);
  const authSecret = unb64u(auth);
  if (uaPub.length !== 65 || uaPub[0] !== 4) throw new Error("p256dh must be an uncompressed P-256 point");
  if (payload.length > 3993) throw new Error("payload too large");
  const as = sender ?? (await newSenderKey());
  const s: Bytes = salt ?? crypto.getRandomValues(new Uint8Array(16));
  const uaKey = await crypto.subtle.importKey("raw", uaPub, { name: "ECDH", namedCurve: "P-256" }, false, []);
  const ecdh = new Uint8Array(await crypto.subtle.deriveBits({ name: "ECDH", public: uaKey }, as.privateKey, 256));
  const ikm = await hkdf(authSecret, ecdh, cat(utf8("WebPush: info\0"), uaPub, as.publicRaw), 32);
  const cek = await hkdf(s, ikm, utf8("Content-Encoding: aes128gcm\0"), 16);
  const nonce = await hkdf(s, ikm, utf8("Content-Encoding: nonce\0"), 12);
  const key = await crypto.subtle.importKey("raw", cek, "AES-GCM", false, ["encrypt"]);
  const record = new Uint8Array(await crypto.subtle.encrypt({ name: "AES-GCM", iv: nonce }, key, cat(payload, new Uint8Array([2]))));
  const header = new Uint8Array(21 + as.publicRaw.length);
  header.set(s, 0);
  new DataView(header.buffer).setUint32(16, 4096);
  header[20] = as.publicRaw.length;
  header.set(as.publicRaw, 21);
  return cat(header, record);
}

export interface Vapid { privateKey: CryptoKey; publicB64: string }

/** The server's VAPID key, made on first use and kept in the database so subscriptions survive a restart. */
export async function loadVapid(db: Db): Promise<Vapid> {
  const row = db.getVapid();
  if (row) {
    const privateKey = await crypto.subtle.importKey("pkcs8", new Uint8Array(row.priv), { name: "ECDSA", namedCurve: "P-256" }, false, ["sign"]);
    return { privateKey, publicB64: row.pub };
  }
  const kp = (await crypto.subtle.generateKey({ name: "ECDSA", namedCurve: "P-256" }, true, ["sign"])) as CryptoKeyPair;
  const priv = new Uint8Array(await crypto.subtle.exportKey("pkcs8", kp.privateKey));
  const pub = b64u(new Uint8Array(await crypto.subtle.exportKey("raw", kp.publicKey)));
  db.setVapid(priv, pub);
  return { privateKey: kp.privateKey, publicB64: pub };
}

/** The `Authorization` header for a push service at `endpoint`. */
export async function vapidAuth(v: Vapid, endpoint: string, nowSec = Math.floor(Date.now() / 1000)): Promise<string> {
  const head = b64u(utf8(JSON.stringify({ typ: "JWT", alg: "ES256" })));
  const claims = b64u(utf8(JSON.stringify({ aud: new URL(endpoint).origin, exp: nowSec + 12 * 3600, sub: "https://github.com/74mdi/kokogram" })));
  const sig = new Uint8Array(await crypto.subtle.sign({ name: "ECDSA", hash: "SHA-256" }, v.privateKey, utf8(`${head}.${claims}`)));
  return `vapid t=${head}.${claims}.${b64u(sig)}, k=${v.publicB64}`;
}
