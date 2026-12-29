import { describe, expect, it } from 'vitest';
import { decryptNotice } from './notice';

describe('a message that could not be decrypted', () => {
  const chats = [
    { id: 4, peer: 'sam' },
    { id: 7, peer: 'bob' },
  ];
  it('names the person and the chat it came from', () => {
    const n = decryptNotice('bob', chats);
    expect(n.text).toContain('bob');
    expect(n.chat).toBe(7);
  });
  it('still says it when that chat is not in the list, rather than saying nothing', () => {
    const n = decryptNotice('nobody', chats);
    expect(n.text).toContain('nobody');
    expect(n.chat).toBeNull();
  });
});
