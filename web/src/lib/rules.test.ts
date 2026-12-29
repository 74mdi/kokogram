import { describe, expect, it } from 'vitest';
import type { ChatInfo } from './protocol';
import { chatOrder } from './rules';

describe('chat order', () => {
  const chat = (id: number, over: Partial<ChatInfo> = {}): ChatInfo => ({ id, kind: 'dm', peer: 'p' + id, pinned: false, muted: false, archived: false, ...over });

  it('puts the note to self first because it is the note to self, then pinned, then the most recent', () => {
    const list = [chat(1, { last_activity: 100 }), chat(2, { kind: 'self', last_activity: 50 }), chat(3, { last_activity: 900 }), chat(4, { pinned: true, last_activity: 10 })];
    expect([...list].sort(chatOrder).map((c) => c.id)).toEqual([2, 4, 3, 1]);
  });

  it('keeps creation order for a chat the server has no last activity for, rather than inventing recency', () => {
    const list = [chat(5), chat(2), chat(9, { last_activity: 700 })];
    expect([...list].sort(chatOrder).map((c) => c.id)).toEqual([9, 2, 5]);
  });
});
