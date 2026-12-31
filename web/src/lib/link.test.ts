import { describe, expect, it } from 'vitest';
import { linkText } from './link';

describe('the connection line', () => {
  it('says it will send later only when something is actually waiting', () => {
    expect(linkText('offline', 0)).toBe('offline');
    expect(linkText('offline', 1)).toBe('offline, sending later');
    expect(linkText('offline', 3)).toBe('offline, sending later');
  });
  it('names a link that is not answering yet without calling it offline', () => {
    expect(linkText('reconnecting', 0)).toBe('reconnecting');
    expect(linkText('reconnecting', 2)).toBe('reconnecting, sending later');
  });
  it('says nothing while it is online, and names the other two states', () => {
    expect(linkText('online', 0)).toBe('');
    expect(linkText('online', 2)).toBe('');
    expect(linkText('connecting', 0)).toBe('connecting');
    expect(linkText('auth', 0)).toBe('sign in again');
  });
});
