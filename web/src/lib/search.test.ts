import { describe, expect, it } from 'vitest';
import { around, highlight, when } from './search';

describe('search results', () => {
  it('marks every match and keeps the rest of the text', () => {
    const parts = highlight('did the notification ask? Notification again', 'notification');
    expect(parts.map((p) => p.text).join('')).toBe('did the notification ask? Notification again');
    expect(parts.filter((p) => p.hit).map((p) => p.text)).toEqual(['notification', 'Notification']);
  });

  it('marks nothing when the query is empty', () => {
    expect(highlight('hello', '  ')).toEqual([{ text: 'hello', hit: false }]);
  });

  it('shows a window around the match in a long message', () => {
    const long = 'x'.repeat(200) + ' needle ' + 'y'.repeat(200);
    const cut = around(long, 'needle', 40);
    expect(cut).toContain('needle');
    expect(cut.length).toBeLessThan(60);
    expect(cut.startsWith('...')).toBe(true);
  });

  it('shows the time for today and the day for older messages', () => {
    const now = new Date('2026-12-18T12:00:00Z').getTime();
    const today = Math.floor(new Date('2026-12-18T09:30:00Z').getTime() / 1000);
    const older = Math.floor(new Date('2026-12-15T09:30:00Z').getTime() / 1000);
    expect(when(today, now)).not.toMatch(/Dec/);
    expect(when(older, now)).toMatch(/Dec/);
  });
});
