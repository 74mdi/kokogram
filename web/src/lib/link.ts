import { Connection, type Handlers, type LinkState } from './connection';
import type { ClientMsg, ServerMsg } from './protocol';

/**
 * One WebSocket per browser profile, not per tab.
 * Tabs compete for a Web Lock. The holder is the leader: it owns the socket and fans every frame
 * and state change out over a BroadcastChannel. The other tabs send their actions to the leader.
 * When the leader tab closes the browser releases the lock and the next tab takes over, then resumes
 * from its own last_seen. Without Web Locks every tab is its own leader.
 */
export interface Link {
  send(m: ClientMsg): void;
  stop(): void;
  readonly isLeader: boolean;
}

type Wire = { k: 'frame'; m: ServerMsg } | { k: 'state'; s: LinkState } | { k: 'send'; m: ClientMsg } | { k: 'who' };

const CHANNEL = 'kokogram-link';
const LOCK = 'kokogram-leader';

export function startLink(url: string, token: string, h: Handlers): Link {
  const canShare = typeof BroadcastChannel !== 'undefined' && typeof navigator !== 'undefined' && 'locks' in navigator;
  if (!canShare) {
    const c = new Connection(url, token, h);
    c.start();
    return { send: (m) => void c.send(m), stop: () => c.stop(), isLeader: true };
  }
  const bc = new BroadcastChannel(CHANNEL);
  let conn: Connection | null = null;
  let state: LinkState = 'connecting';
  let release: (() => void) | null = null;
  let stopped = false;
  h.onState('connecting');

  bc.onmessage = (ev: MessageEvent<Wire>) => {
    const w = ev.data;
    if (conn) {
      if (w.k === 'send') conn.send(w.m);
      else if (w.k === 'who') bc.postMessage({ k: 'state', s: state } satisfies Wire);
    } else if (w.k === 'frame') h.onFrame(w.m);
    else if (w.k === 'state') h.onState(w.s);
  };

  void navigator.locks.request(LOCK, () => {
    if (stopped) return;
    return new Promise<void>((resolve) => {
      release = resolve;
      conn = new Connection(url, token, {
        lastSeen: h.lastSeen,
        onState: (s) => {
          state = s;
          h.onState(s);
          bc.postMessage({ k: 'state', s } satisfies Wire);
        },
        onFrame: (m) => {
          h.onFrame(m);
          bc.postMessage({ k: 'frame', m } satisfies Wire);
        }
      });
      conn.start();
    });
  });
  bc.postMessage({ k: 'who' } satisfies Wire);

  return {
    get isLeader() {
      return conn !== null;
    },
    send(m) {
      if (conn) conn.send(m);
      else bc.postMessage({ k: 'send', m } satisfies Wire);
    },
    stop() {
      stopped = true;
      conn?.stop();
      conn = null;
      release?.();
      bc.close();
    }
  };
}
