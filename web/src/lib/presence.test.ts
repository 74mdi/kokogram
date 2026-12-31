import { describe, expect, it } from 'vitest';
import { presenceDot, presenceWords } from './presence';

describe('the presence dot', () => {
  it('claims nothing about anyone while this browser has no connection', () => {
    expect(presenceDot('offline', true, true)).toBe('you-offline');
    expect(presenceDot('offline', true, false)).toBe('you-offline');
    expect(presenceDot('connecting', true, false)).toBe('you-offline');
    expect(presenceDot('auth', true, true)).toBe('you-offline');
  });
  it('draws a dot for a person the server says is online, and nothing for one it does not', () => {
    expect(presenceDot('online', true, true)).toBe('here');
    expect(presenceDot('online', true, false)).toBeNull();
  });
  it('never draws one for a group, which is not a person who can be around', () => {
    expect(presenceDot('online', false, true)).toBeNull();
  });
});

describe('presence in words', () => {
  it('says what it knows and no more', () => {
    expect(presenceWords('online', true)).toBe('online now');
    expect(presenceWords('online', false)).toBe('offline');
    expect(presenceWords('offline', true)).toContain('cannot be checked');
    expect(presenceWords('offline', false)).toContain('cannot be checked');
    // A link that is being rechecked is not a link that is down: the profile says what is happening rather than
    // claiming the device is offline while the socket may still be alive.
    expect(presenceWords('reconnecting', true)).toBe('reconnecting, so their presence cannot be checked');
    expect(presenceWords('reconnecting', false)).not.toContain('you are offline');
  });
});
