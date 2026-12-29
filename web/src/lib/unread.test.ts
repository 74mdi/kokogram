import { describe, expect, it } from 'vitest';
import { countedChats, totalUnread } from './unread';

describe('what the title counts', () => {
  const visible = [{ id: 1 }, { id: 2 }];
  const archived = [{ id: 3 }];
  it('counts an archived chat, because out of the way is not the same as nothing arrived', () => {
    expect(countedChats(visible, archived).map((c) => c.id)).toEqual([1, 2, 3]);
  });
  it('counts a chat once, even if it is in both lists', () => {
    expect(countedChats(visible, [{ id: 2 }, { id: 3 }]).map((c) => c.id)).toEqual([1, 2, 3]);
  });
  it('adds them up', () => {
    expect(totalUnread({ 1: 2, 3: 1 })).toBe(3);
    expect(totalUnread({})).toBe(0);
  });
});
