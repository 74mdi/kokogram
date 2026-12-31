// A socket that stays open and stops answering. Measured in a real browser at 20 s and 10 s, the app went on saying
// online for 37.1 s, so these timings are the thing under test rather than an implementation detail: the first test
// fails at 20/10 and the rest pin the behaviour a faster dot must not lose.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { Connection, OFFLINE_AFTER, PING_EVERY, PONG_WITHIN, UNPROVEN_AFTER, type LinkState } from './connection';
import { encode, type MP } from './msgpack';

class FakeWS {
  static OPEN = 1;
  static CLOSED = 3;
  static CONNECTING = 0;
  static made: FakeWS[] = [];
  readyState = 0;
  binaryType = 'arraybuffer';
  sent: Uint8Array[] = [];
  onopen: (() => void) | null = null;
  onmessage: ((ev: { data: ArrayBuffer }) => void) | null = null;
  onclose: (() => void) | null = null;
  constructor(public url: string) {
    FakeWS.made.push(this);
  }
  send(b: Uint8Array): void {
    this.sent.push(b);
  }
  close(): void {
    if (this.readyState === FakeWS.CLOSED) return;
    this.readyState = FakeWS.CLOSED;
    this.onclose?.();
  }
  open(): void {
    this.readyState = FakeWS.OPEN;
    this.onopen?.();
  }
  deliver(m: MP): void {
    const u = encode(m);
    this.onmessage?.({ data: u.buffer.slice(u.byteOffset, u.byteOffset + u.byteLength) as ArrayBuffer });
  }
  pings(): number {
    return this.sent.filter((b) => new TextDecoder().decode(b).includes('Ping')).length;
  }
}

function wire() {
  const states: LinkState[] = [];
  const frames: string[] = [];
  const c = new Connection('ws://x/ws', 'tok', { onFrame: (m) => frames.push(m.t), onState: (s) => states.push(s) });
  return { c, states, frames };
}

describe('a link that stops answering', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    FakeWS.made = [];
    vi.stubGlobal('WebSocket', FakeWS);
  });
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.useRealTimers();
  });

  it('admits it by twenty seconds, not the thirty-seven the old timing took', () => {
    expect(UNPROVEN_AFTER).toBeLessThanOrEqual(15_000);
    expect(OFFLINE_AFTER).toBeLessThanOrEqual(20_000);
  });

  it('says reconnecting on one silent probe and offline only on the second', () => {
    const { c, states } = wire();
    c.start();
    const ws = FakeWS.made[0];
    ws.open();
    ws.deliver({ Welcome: ['alice'] });
    expect(states).toEqual(['connecting', 'online']);
    // The link goes silent: no Pong to any Ping.
    vi.advanceTimersByTime(PING_EVERY);
    expect(ws.pings()).toBe(1);
    expect(states).toEqual(['connecting', 'online']);
    vi.advanceTimersByTime(PONG_WITHIN);
    expect(states).toEqual(['connecting', 'online', 'reconnecting']);
    // The second probe goes out at once, and its own deadline is what ends it.
    expect(ws.pings()).toBe(2);
    vi.advanceTimersByTime(PONG_WITHIN - 1);
    expect(states).toEqual(['connecting', 'online', 'reconnecting']);
    vi.advanceTimersByTime(1);
    expect(states).toEqual(['connecting', 'online', 'reconnecting', 'offline']);
  });

  it('goes back to online without ever saying offline when the slow link answers the second probe', () => {
    const { c, states } = wire();
    c.start();
    const ws = FakeWS.made[0];
    ws.open();
    ws.deliver({ Welcome: ['alice'] });
    vi.advanceTimersByTime(PING_EVERY + PONG_WITHIN);
    expect(states.at(-1)).toBe('reconnecting');
    ws.deliver('Pong');
    expect(states.at(-1)).toBe('online');
    expect(states).not.toContain('offline');
    // And the next silence starts over: one missed probe is reconnecting, not the second miss it would be if the
    // counter had not been reset by the pong.
    vi.advanceTimersByTime(PING_EVERY);
    expect(states.at(-1)).toBe('reconnecting');
    expect(states).not.toContain('offline');
  });
});
