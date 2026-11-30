import { describe, expect, it } from 'vitest';
import { b64urlToBytes, bytesToB64url } from './push';

describe('push key encoding', () => {
  it('round-trips url-safe base64 without padding', () => {
    const raw = new Uint8Array([251, 255, 254, 0, 1, 2, 3]);
    const s = bytesToB64url(raw.buffer);
    expect(s).not.toMatch(/[+/=]/);
    expect([...b64urlToBytes(s)]).toEqual([...raw]);
  });
  it('decodes a 65-byte P-256 point length', () => {
    expect(b64urlToBytes('BA' + 'A'.repeat(85)).length).toBe(65);
  });
});
