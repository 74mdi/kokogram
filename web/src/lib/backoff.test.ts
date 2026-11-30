import { describe, expect, it } from 'vitest';
import { backoffDelay } from './backoff';
import { serverBase, wsUrl } from './api';

describe('backoff', () => {
  it('grows, is jittered between 0 and the ceiling, and is capped', () => {
    expect(backoffDelay(0, () => 0.999)).toBe(499);
    expect(backoffDelay(3, () => 0.5)).toBe(2000);
    expect(backoffDelay(30, () => 0.999)).toBeLessThan(30000);
    expect(backoffDelay(5, () => 0)).toBe(0);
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
