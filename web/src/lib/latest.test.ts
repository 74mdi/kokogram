import { describe, expect, it } from 'vitest';
import { Latest } from './latest';

const after = <T>(ms: number, v: T) => new Promise<T>((r) => setTimeout(() => r(v), ms));

describe('a refresh that lands out of order', () => {
  it('keeps the newer answer, whichever promise settles last', async () => {
    const latest = new Latest<Record<number, number>>();
    const applied: Record<number, number>[] = [];
    // The older read (two unread) starts first and finishes last; the newer one (one unread) starts second and finishes
    // first. Without the guard the store would keep the stale two, which is a count the person can see is wrong.
    const slow = latest.run(() => after(40, { 1: 2 })).then((v) => v && applied.push(v));
    const fast = latest.run(() => after(5, { 1: 1 })).then((v) => v && applied.push(v));
    await Promise.all([slow, fast]);
    expect(applied).toEqual([{ 1: 1 }]);
  });
});
