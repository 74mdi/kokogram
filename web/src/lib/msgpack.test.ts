import { describe, expect, it } from 'vitest';
import { decode, encode } from './msgpack';
import { decodeServer, encodeClient } from './protocol';

const hex = (b: Uint8Array) => [...b].map((x) => x.toString(16).padStart(2, '0')).join('');
const bytes = (h: string) => Uint8Array.from(h.match(/../g)!.map((x) => parseInt(x, 16)));

describe('golden frames (same bytes as kokogram-protocol golden_frames in Rust)', () => {
  it('encodes client frames', () => {
    expect(hex(encodeClient({ t: 'Hello', token: 't', version: 3 }))).toBe('81a548656c6c6f92a17403');
    expect(hex(encodeClient({ t: 'Ping' }))).toBe('a450696e67');
    expect(hex(encodeClient({ t: 'Send', chat_id: 1, client_id: 'c', envelopes: [{ device_id: 5, prekey: false, body: 'e1' }] }))).toBe('81a453656e649301a163919305c2a26531');
    expect(hex(encodeClient({ t: 'Ack', ids: [1, 2] }))).toBe('81a341636b91920102');
  });
  it('decodes server frames', () => {
    expect(decodeServer(bytes('a4506f6e67'))).toEqual({ t: 'Pong' });
    expect(decodeServer(bytes('81a757656c636f6d6591a161'))).toEqual({ t: 'Welcome', username: 'a' });
    expect(decodeServer(bytes('81a6547970696e679201a161'))).toEqual({ t: 'Typing', chat_id: 1, username: 'a' });
    expect(decodeServer(bytes('81a850726573656e636592a161c3'))).toEqual({ t: 'Presence', username: 'a', online: true });
    expect(decodeServer(bytes('81a8456e76656c6f706591970301a16102a163c2a178'))).toEqual({
      t: 'Envelope',
      envelope: { id: 3, chat_id: 1, sender: 'a', sender_device: 2, client_id: 'c', prekey: false, body: 'x' }
    });
    expect(decodeServer(bytes('81a341636b92a1639107'))).toEqual({ t: 'Ack', client_id: 'c', ids: [7] });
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
    expect(() => decodeServer(encode({ Welcome: [5] }))).toThrow();
    expect(() => decodeServer(encode({ Nope: [1] }))).toThrow();
    expect(() => decodeServer(encode(5))).toThrow();
    expect(() => decodeServer(encode({ Envelope: [[1, 2]] }))).toThrow();
  });
  it('does not let a key named __proto__ reach Object.prototype', () => {
    const v = decode(encode({ ['__proto__']: 1 } as never)) as Record<string, number>;
    expect(({} as Record<string, unknown>).polluted).toBeUndefined();
    expect(Object.getPrototypeOf(v)).toBeNull();
  });
});
