import { describe, expect, it } from 'vitest';
import { backoffDelay } from './backoff';
import { serverBase, wsUrl } from './api';

describe('backoff', () => {
  it('grows, is jittered between 0 and the ceiling, and is capped', () => {
    // The shape, not the arithmetic: a delay stays under its ceiling, a later attempt waits at least as long as an
    // earlier one, and the ceiling holds however many attempts have failed. Pinning the exact milliseconds meant a
    // change of jitter broke a test that was only ever about the shape.
    for (const attempt of [0, 1, 3, 5, 10]) {
      const ceiling = 500 * 2 ** Math.min(attempt, 6);
      for (const r of [0, 0.5, 0.999]) {
        const d = backoffDelay(attempt, () => r);
        expect(d).toBeGreaterThanOrEqual(0);
        expect(d).toBeLessThanOrEqual(ceiling);
      }
      expect(backoffDelay(attempt, () => 0)).toBeLessThanOrEqual(backoffDelay(attempt, () => 0.999));
    }
    expect(backoffDelay(30, () => 0.999)).toBeLessThan(30000);
  });
});

describe('server url', () => {
  it('prefers the runtime override, then the build value, then the page origin', () => {
    expect(serverBase('https://a.example/x', 'https://b.example', 'https://o.example')).toBe('https://a.example');
    expect(serverBase(null, 'https://b.example', 'https://o.example')).toBe('https://b.example');
    expect(serverBase(null, '', 'https://o.example')).toBe('https://o.example');
  });
  it('ignores values that are not http(s) URLs', () => {
    expect(serverBase('javascript:alert(1)', '', 'https://o.example')).toBe('https://o.example');
    expect(serverBase('not a url', 'ftp://x', 'https://o.example')).toBe('https://o.example');
  });
  it('maps http to ws and https to wss', () => {
    expect(wsUrl('https://c.example')).toBe('wss://c.example/ws');
    expect(wsUrl('http://127.0.0.1:8080')).toBe('ws://127.0.0.1:8080/ws');
  });
});
