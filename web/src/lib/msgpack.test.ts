import { describe, expect, it } from 'vitest';
import { decode, encode } from './msgpack';
import { decodeServer, encodeClient } from './protocol';

const hex = (b: Uint8Array) => [...b].map((x) => x.toString(16).padStart(2, '0')).join('');
const bytes = (h: string) => Uint8Array.from(h.match(/../g)!.map((x) => parseInt(x, 16)));

describe('golden frames (same bytes as kokogram-protocol golden_frames in Rust)', () => {
  it('encodes client frames', () => {
    expect(hex(encodeClient({ t: 'Hello', token: 't', last_seen: 5 }))).toBe('81a548656c6c6f92a17405');
    expect(hex(encodeClient({ t: 'Ping' }))).toBe('a450696e67');
    expect(hex(encodeClient({ t: 'Send', channel_id: 1, client_id: 'c', content: 'hi', reply_to: null }))).toBe('81a453656e649401a163a26869c0');
  });
  it('decodes server frames', () => {
    expect(decodeServer(bytes('a4506f6e67'))).toEqual({ t: 'Pong' });
    expect(decodeServer(bytes('81a757656c636f6d6592a161c2'))).toEqual({ t: 'Welcome', username: 'a', gap: false });
    expect(decodeServer(bytes('81a6547970696e679201a161'))).toEqual({ t: 'Typing', channel_id: 1, username: 'a' });
    expect(decodeServer(bytes('81a850726573656e636592a161c3'))).toEqual({ t: 'Presence', username: 'a', online: true });
  });
});

describe('msgpack', () => {
  it('round-trips integers across widths, including milliseconds since epoch', () => {
    for (const n of [0, 1, 127, 128, 255, 256, 65535, 65536, 4294967295, 4294967296, 1795864457483, -1, -32, -33, -128, -129, -32768, -32769, -2147483648, -2147483649]) {
      expect(decode(encode(n))).toBe(n);
    }
  });
  it('round-trips strings including multibyte and long ones', () => {
    for (const s of ['', 'a', 'héllo ✓', 'x'.repeat(31), 'x'.repeat(32), 'x'.repeat(300), 'y'.repeat(70000)]) expect(decode(encode(s))).toBe(s);
  });
  it('rejects truncated, trailing, unknown and invalid input', () => {
    expect(() => decode(bytes('a3616'.slice(0, 4)))).toThrow();
    expect(() => decode(bytes('c0c0'))).toThrow(/trailing/);
    expect(() => decode(bytes('c1'))).toThrow(/unsupported/);
    expect(() => decode(bytes('a2c328'))).toThrow();
    expect(() => decode(bytes('dcffff'))).toThrow(/truncated/);
  });
  it('rejects deep nesting', () => {
    expect(() => decode(new Uint8Array(40).fill(0x91))).toThrow(/deep/);
  });
  it('rejects malformed server frames', () => {
    expect(() => decodeServer(encode({ Welcome: ['a'] }))).toThrow();
    expect(() => decodeServer(encode({ Nope: [1] }))).toThrow();
    expect(() => decodeServer(encode(5))).toThrow();
    expect(() => decodeServer(encode({ New: [[1, 2]] }))).toThrow();
  });
  it('decodes a message array', () => {
    const f = encode({ New: [[7, 1, 'alice', 'c1', 'hello', null, 1795864457483, null, false]] });
    expect(decodeServer(f)).toEqual({ t: 'New', message: { id: 7, channel_id: 1, author: 'alice', client_id: 'c1', content: 'hello', reply_to: null, created: 1795864457483, edited: null, deleted: false } });
  });
  it('does not let a key named __proto__ reach Object.prototype', () => {
    const v = decode(encode({ ['__proto__']: 1 } as never)) as Record<string, number>;
    expect(({} as Record<string, unknown>).polluted).toBeUndefined();
    expect(Object.getPrototypeOf(v)).toBeNull();
  });
});
