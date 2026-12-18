import { readFileSync } from 'node:fs';
import { beforeAll, describe, expect, it } from 'vitest';
import { E2eError, Identity, initCrypto, open, parsePayload, payloadBytes, seal, type BundleJson, type Keep } from './e2e';

class Mem implements Keep {
  pins = new Map<string, string>();
  sessions = new Map<string, { identity: string; pickle: string }>();
  pinGet = async (u: string, d: number) => this.pins.get(`${u}/${d}`);
  pinPut = async (u: string, d: number, i: string) => void this.pins.set(`${u}/${d}`, i);
  sessionGet = async (u: string, d: number) => this.sessions.get(`${u}/${d}`);
  sessionPut = async (u: string, d: number, identity: string, pickle: string) => void this.sessions.set(`${u}/${d}`, { identity, pickle });
}

const side = (k: number) => ({ keep: new Mem(), id: new Identity(), key: new Uint8Array(32).fill(k) });

function bundleOf(s: { id: Identity }): BundleJson {
  const up = JSON.parse(s.id.uploadBundle());
  s.id.markPublished();
  return { identity_key: up.identity_key, signing_key: up.signing_key, signed_prekey: up.signed_prekey, one_time_prekey: up.one_time_prekeys[0] ?? null };
}

const kind = async (p: Promise<unknown>) => {
  try {
    await p;
  } catch (e) {
    return e instanceof E2eError ? e.kind : 'other';
  }
  return 'ok';
};

beforeAll(async () => {
  await initCrypto(readFileSync(new URL('./wasm/kokogram_crypto_bg.wasm', import.meta.url)));
});

describe('payloads', () => {
  it('match the bytes the Rust core writes', () => {
    const p = { kind: 'msg' as const, id: 'c1', text: 'hi', reply: { author: 'bob', id: 'c0' }, ts: 5 };
    expect(new TextDecoder().decode(payloadBytes(p))).toBe('{"kind":"msg","id":"c1","text":"hi","reply":{"author":"bob","id":"c0"},"ts":5}');
    expect(new TextDecoder().decode(payloadBytes({ kind: 'delete', target: 'c1' }))).toBe('{"kind":"delete","target":"c1"}');
    expect(parsePayload(payloadBytes(p))).toEqual(p);
  });
  it('rejects unknown and malformed payloads', () => {
    const enc = (s: string) => new TextEncoder().encode(s);
    expect(parsePayload(enc('{"kind":"nope"}'))).toEqual({ kind: 'ignored' });
    const av = { mime: 'image/webp', data: 'AAAA', w: 128, h: 128 };
    expect(parsePayload(enc(JSON.stringify({ kind: 'avatar', image: av, ts: 3 })))).toEqual({ kind: 'avatar', image: av, ts: 3 });
    expect(parsePayload(enc('{"kind":"avatar","image":null,"ts":3}'))).toEqual({ kind: 'avatar', image: null, ts: 3 });
    expect(parsePayload(enc('{"kind":"name","name":"  Alice  ","ts":3}'))).toEqual({ kind: 'name', name: 'Alice', ts: 3 });
    expect(parsePayload(enc('{"kind":"name","name":null,"ts":3}'))).toEqual({ kind: 'name', name: null, ts: 3 });
    for (const bad of ['{"kind":"name","name":"","ts":3}', '{"kind":"name","name":"   ","ts":3}', '{"kind":"name","name":7,"ts":3}', '{"kind":"name","ts":3}']) expect(parsePayload(enc(bad))).toBeNull();
    for (const bad of ['{"text":"no kind"}', '{"kind":"avatar","ts":3}', '{"kind":"avatar","image":{"mime":"image/svg+xml","data":"AAAA","w":1,"h":1},"ts":3}', 'x', '[]', '{"kind":"msg","id":1,"text":"a","ts":1}', '{"kind":"read","upto":{"author":"a"}}', '{"kind":"msg","id":"a","text":"b","ts":1,"reply":3}', '{"kind":"msg","id":"a","text":"b","ts":1,"image":{"mime":"image/svg+xml","data":"AAAA","w":1,"h":1}}', '{"kind":"msg","id":"a","text":"b","ts":1,"image":{"mime":"image/png","data":"A*AA","w":1,"h":1}}', '{"kind":"msg","id":"a","text":"b","ts":1,"image":{"mime":"image/png","data":"AAAA","w":0,"h":1}}']) expect(parsePayload(enc(bad))).toBeNull();
  });
});

describe('sealing and opening', () => {
  it('two devices talk in both directions', async () => {
    const a = side(1), b = side(2);
    const bb = bundleOf(b);
    const aIdk = a.id.identityKey();
    expect(await kind(seal(a.keep, a.key, a.id, 'bob', 7, bb.identity_key, undefined, new Uint8Array([1])))).toBe('need-bundle');
    const first = await seal(a.keep, a.key, a.id, 'bob', 7, bb.identity_key, bb, new TextEncoder().encode('hello bob'));
    expect(first.prekey && first.device_id === 7).toBe(true);
    expect(await kind(open(b.keep, b.key, b.id, 'alice', 3, undefined, first.prekey, first.body))).toBe('need-identity');
    expect(new TextDecoder().decode(await open(b.keep, b.key, b.id, 'alice', 3, aIdk, first.prekey, first.body))).toBe('hello bob');
    const reply = await seal(b.keep, b.key, b.id, 'alice', 3, aIdk, undefined, new TextEncoder().encode('hi alice'));
    expect(new TextDecoder().decode(await open(a.keep, a.key, a.id, 'bob', 7, undefined, reply.prekey, reply.body))).toBe('hi alice');
    const next = await seal(a.keep, a.key, a.id, 'bob', 7, bb.identity_key, undefined, new TextEncoder().encode('again'));
    expect(next.prekey).toBe(false);
    expect(new TextDecoder().decode(await open(b.keep, b.key, b.id, 'alice', 3, undefined, next.prekey, next.body))).toBe('again');
  });

  it('a replayed frame does not decrypt twice', async () => {
    const a = side(1), b = side(2);
    const bb = bundleOf(b);
    const aIdk = a.id.identityKey();
    const first = await seal(a.keep, a.key, a.id, 'bob', 7, bb.identity_key, bb, new Uint8Array([1]));
    await open(b.keep, b.key, b.id, 'alice', 3, aIdk, first.prekey, first.body);
    const reply = await seal(b.keep, b.key, b.id, 'alice', 3, aIdk, undefined, new Uint8Array([2]));
    await open(a.keep, a.key, a.id, 'bob', 7, undefined, reply.prekey, reply.body);
    const second = await seal(a.keep, a.key, a.id, 'bob', 7, bb.identity_key, undefined, new Uint8Array([3]));
    await open(b.keep, b.key, b.id, 'alice', 3, undefined, second.prekey, second.body);
    expect(await kind(open(b.keep, b.key, b.id, 'alice', 3, undefined, second.prekey, second.body))).toBe('crypto');
  });

  it('refuses a changed identity when sending and when receiving', async () => {
    const a = side(1), b = side(2), x = side(3);
    const bb = bundleOf(b), xb = bundleOf(x);
    await seal(a.keep, a.key, a.id, 'bob', 7, bb.identity_key, bb, new Uint8Array([1]));
    const sent = await kind(seal(a.keep, a.key, a.id, 'bob', 7, xb.identity_key, xb, new Uint8Array([1])));
    expect(sent).toBe('key-changed');
    // A bundle whose identity differs from the listed one is the same attack from another angle.
    a.keep.sessions.clear();
    expect(await kind(seal(a.keep, a.key, a.id, 'bob', 7, bb.identity_key, xb, new Uint8Array([1])))).toBe('key-changed');
    const first = await seal(b.keep, b.key, b.id, 'alice', 3, a.id.identityKey(), bundleOf(a), new Uint8Array([9]));
    await open(a.keep, a.key, a.id, 'bob', 7, bb.identity_key, first.prekey, first.body);
    expect(await kind(open(a.keep, a.key, a.id, 'bob', 7, x.id.identityKey(), first.prekey, first.body))).toBe('key-changed');
  });
});
