import { describe, expect, test } from "bun:test";
import { Db } from "../src/db.ts";
import { Limiter } from "../src/limit.ts";
import { afterEnvelopes } from "../src/push.ts";
import { b64u, encryptPush, loadVapid, unb64u, vapidAuth } from "../src/webpush.ts";

// RFC 8291 section 5 and appendix A: the one worked example for aes128gcm Web Push.
const rfc = {
  plaintext: "When I grow up, I want to be a watermelon",
  auth: "BTBZMqHH6r4Tts7J_aSIgg",
  uaPublic: "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4",
  asPublic: "BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8",
  asPrivate: "yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw",
  salt: "DGv6ra1nlYgDCS1FRnbzlw",
  header: "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8",
  cek: "oIhVW04MRdy2XN9CiKLxTg",
  nonce: "4h_95klXJ5E_qnoN",
};

async function rfcSender() {
  const pub = unb64u(rfc.asPublic);
  // WebCrypto imports a private key as JWK: d plus the public x and y.
  const jwk = { kty: "EC", crv: "P-256", d: rfc.asPrivate, x: b64u(pub.slice(1, 33)), y: b64u(pub.slice(33, 65)) };
  const privateKey = await crypto.subtle.importKey("jwk", jwk, { name: "ECDH", namedCurve: "P-256" }, false, ["deriveBits"]);
  return { publicRaw: pub, privateKey };
}

describe("web push encryption", () => {
  test("matches the RFC 8291 example header and decrypts with the RFC's key and nonce", async () => {
    const body = await encryptPush(new TextEncoder().encode(rfc.plaintext), rfc.uaPublic, rfc.auth, await rfcSender(), unb64u(rfc.salt));
    expect(b64u(body.slice(0, 86))).toBe(rfc.header);
    expect(body.length).toBe(144); // 86 header + 41 text + 1 delimiter + 16 tag; the RFC prints 145
    const key = await crypto.subtle.importKey("raw", unb64u(rfc.cek), "AES-GCM", false, ["decrypt"]);
    const plain = new Uint8Array(await crypto.subtle.decrypt({ name: "AES-GCM", iv: unb64u(rfc.nonce) }, key, body.slice(86)));
    expect(new TextDecoder().decode(plain.slice(0, -1))).toBe(rfc.plaintext);
    expect(plain[plain.length - 1]).toBe(2);
  });

  test("a bad key is refused", async () => {
    await expect(encryptPush(new Uint8Array(3), "AAAA", rfc.auth)).rejects.toThrow();
  });
});

describe("vapid", () => {
  test("the key survives a reload and the token verifies", async () => {
    const db = new Db(":memory:");
    const a = await loadVapid(db);
    const b = await loadVapid(db);
    expect(b.publicB64).toBe(a.publicB64);
    const header = await vapidAuth(a, "https://push.example/send/abc", 1_000_000);
    const m = /^vapid t=([^.]+)\.([^.]+)\.([^,]+), k=(.+)$/.exec(header)!;
    expect(m[4]).toBe(a.publicB64);
    expect(JSON.parse(Buffer.from(m[2]!, "base64url").toString())).toEqual({ aud: "https://push.example", exp: 1_000_000 + 43200, sub: "https://github.com/74mdi/kokogram" });
    const pub = await crypto.subtle.importKey("raw", unb64u(a.publicB64), { name: "ECDSA", namedCurve: "P-256" }, false, ["verify"]);
    const ok = await crypto.subtle.verify({ name: "ECDSA", hash: "SHA-256" }, pub, unb64u(m[3]!), new TextEncoder().encode(`${m[1]}.${m[2]}`));
    expect(ok).toBe(true);
  });
});

describe("web push delivery", () => {
  test("an offline browser gets an encrypted bare chat id with a VAPID header", async () => {
    const db = new Db(":memory:");
    await db.register("alice", "correct-horse");
    await db.register("bob", "correct-horse");
    const a = db.uidOf("alice")!, b = db.uidOf("bob")!;
    const ua = (await crypto.subtle.generateKey({ name: "ECDH", namedCurve: "P-256" }, true, ["deriveBits"])) as CryptoKeyPair;
    const uaPub = new Uint8Array(await crypto.subtle.exportKey("raw", ua.publicKey));
    const auth = crypto.getRandomValues(new Uint8Array(16));
    db.addPush(b, "webpush", "https://push.example/b", b64u(uaPub), b64u(auth));
    const calls: { url: string; body: Uint8Array; headers: Record<string, string> }[] = [];
    const fetcher = (async (url: string, init: RequestInit) => {
      calls.push({ url, body: new Uint8Array(await new Response(init.body as Blob).arrayBuffer()), headers: init.headers as Record<string, string> });
      return new Response(null, { status: 201 });
    }) as unknown as typeof fetch;
    const hub = { isOnline: () => false, deviceOnline: () => false } as any;
    afterEnvelopes({ db, hub, limiter: new Limiter(() => 0), fetcher }, a, [{ uid: b, device_id: 2 }], 7);
    await Bun.sleep(100);
    expect(calls.length).toBe(1);
    const c = calls[0]!;
    expect(c.headers["content-encoding"]).toBe("aes128gcm");
    expect(c.headers.authorization).toMatch(/^vapid t=/);
    // Decrypt as the browser would.
    const salt = c.body.slice(0, 16), idlen = c.body[20]!, asPub = c.body.slice(21, 21 + idlen);
    const asKey = await crypto.subtle.importKey("raw", asPub, { name: "ECDH", namedCurve: "P-256" }, false, []);
    const ecdh = new Uint8Array(await crypto.subtle.deriveBits({ name: "ECDH", public: asKey }, ua.privateKey, 256));
    const hk = async (s: Uint8Array<ArrayBuffer>, ikm: Uint8Array<ArrayBuffer>, info: Uint8Array<ArrayBuffer>, n: number) =>
      new Uint8Array(await crypto.subtle.deriveBits({ name: "HKDF", hash: "SHA-256", salt: s, info }, await crypto.subtle.importKey("raw", ikm, "HKDF", false, ["deriveBits"]), n * 8));
    const t = new TextEncoder();
    const ikm = await hk(auth, ecdh, new Uint8Array([...t.encode("WebPush: info\0"), ...uaPub, ...asPub]), 32);
    const cek = await crypto.subtle.importKey("raw", await hk(salt, ikm, t.encode("Content-Encoding: aes128gcm\0"), 16), "AES-GCM", false, ["decrypt"]);
    const plain = new Uint8Array(await crypto.subtle.decrypt({ name: "AES-GCM", iv: await hk(salt, ikm, t.encode("Content-Encoding: nonce\0"), 12) }, cek, c.body.slice(21 + idlen)));
    expect(new TextDecoder().decode(plain.slice(0, -1))).toBe('{"chat":7}');
  });
});
