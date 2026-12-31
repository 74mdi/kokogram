import { backoffDelay } from './backoff';
import { decodeServer, encodeClient, PROTOCOL_VERSION, type ClientMsg, type ServerMsg } from './protocol';

// 'reconnecting' is one missed probe on a socket that is still open: a bad link, not yet a dead one. Saying 'offline'
// there would make the app cry wolf on a train; saying 'online' would be the lie the 37-second measurement found.
export type LinkState = 'connecting' | 'reconnecting' | 'online' | 'offline' | 'auth';

export interface Handlers {
  onFrame(m: ServerMsg): void;
  onState(s: LinkState): void;
}

// A silent socket is named at PING_EVERY + PONG_WITHIN and given up on at PING_EVERY + 2 * PONG_WITHIN. Measured at
// 20 s and 10 s, on a socket that stayed open and stopped carrying frames, the app went on saying online for 37.1 s:
// the dot claimed a link that was not there while messages sat in the outbox. Ten and five, with a second probe before
// giving up, say reconnecting by 15 s and offline by 20 s, and a link that is merely slow is never called offline.
export const PING_EVERY = 10_000;
export const PONG_WITHIN = 5_000;
/** When the app first admits the link is not answering, in milliseconds. */
export const UNPROVEN_AFTER = PING_EVERY + PONG_WITHIN;
/** The longest the app can keep claiming a link that has gone silent, in milliseconds. */
export const OFFLINE_AFTER = PING_EVERY + 2 * PONG_WITHIN;

/**
 * One WebSocket with reconnect. Reconnects with jittered backoff, reconnects at once when the
 * browser says it is back online or the tab becomes visible, and drops a link that stops answering.
 */
export class Connection {
  private ws: WebSocket | null = null;
  private attempt = 0;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private ping: ReturnType<typeof setInterval> | null = null;
  private pongTimer: ReturnType<typeof setTimeout> | null = null;
  private missed = 0;
  // Null until the first report: the store starts from its own default and must hear the first state too.
  private state: LinkState | null = null;
  private stopped = true;
  private ready = false;

  constructor(private url: string, private token: string, private h: Handlers) {}

  start(): void {
    if (!this.stopped) return;
    this.stopped = false;
    if (typeof addEventListener === 'function') addEventListener('online', this.kick);
    if (typeof document !== 'undefined') document.addEventListener('visibilitychange', this.kick);
    this.open();
  }

  stop(): void {
    this.stopped = true;
    if (typeof removeEventListener === 'function') removeEventListener('online', this.kick);
    if (typeof document !== 'undefined') document.removeEventListener('visibilitychange', this.kick);
    this.clear();
    this.ws?.close();
    this.ws = null;
  }

  /** False when the frame could not be put on the wire; the caller keeps it queued. */
  send(m: ClientMsg): boolean {
    if (!this.ready || this.ws?.readyState !== WebSocket.OPEN) return false;
    this.ws.send(encodeClient(m));
    return true;
  }

  private setState(s: LinkState): void {
    if (this.state === s) return;
    this.state = s;
    this.h.onState(s);
  }

  private kick = (): void => {
    if (this.stopped || (typeof document !== 'undefined' && document.visibilityState === 'hidden')) return;
    if (this.ws?.readyState === WebSocket.OPEN && this.ready) {
      // Prove the link is alive after sleep or a network change.
      this.probe();
      return;
    }
    if (this.timer) clearTimeout(this.timer);
    this.timer = null;
    if (!this.ws || this.ws.readyState === WebSocket.CLOSED) this.open();
  };

  private clear(): void {
    if (this.timer) clearTimeout(this.timer);
    if (this.ping) clearInterval(this.ping);
    if (this.pongTimer) clearTimeout(this.pongTimer);
    this.timer = this.ping = this.pongTimer = null;
    this.ready = false;
    this.missed = 0;
  }

  private probe(): void {
    this.armPong();
    this.ws?.send(encodeClient({ t: 'Ping' }));
  }

  private armPong(): void {
    if (this.pongTimer) return;
    this.pongTimer = setTimeout(() => {
      this.pongTimer = null;
      this.missed++;
      if (this.missed === 1) {
        // One silent probe is a bad link. Probe again at once and say reconnecting: a slow phone that answers the
        // second probe is never called offline, and a socket that answers neither is.
        this.setState('reconnecting');
        this.probe();
        return;
      }
      this.setState('offline');
      this.ws?.close();
    }, PONG_WITHIN);
  }

  private open(): void {
    this.setState('connecting');
    const ws = new WebSocket(this.url);
    ws.binaryType = 'arraybuffer';
    this.ws = ws;
    ws.onopen = () => ws.send(encodeClient({ t: 'Hello', token: this.token, version: PROTOCOL_VERSION }));
    ws.onmessage = (ev) => {
      if (!(ev.data instanceof ArrayBuffer)) return;
      let m: ServerMsg;
      try {
        m = decodeServer(new Uint8Array(ev.data));
      } catch {
        return;
      }
      if (m.t === 'Pong') {
        if (this.pongTimer) clearTimeout(this.pongTimer);
        this.pongTimer = null;
        // The link answered, so whatever it was, it is back.
        this.missed = 0;
        if (this.state === 'reconnecting') this.setState('online');
        return;
      }
      if (m.t === 'Welcome') {
        this.ready = true;
        this.attempt = 0;
        this.missed = 0;
        if (this.ping) clearInterval(this.ping);
        this.ping = setInterval(() => this.probe(), PING_EVERY);
        this.setState('online');
      }
      if (m.t === 'Error' && m.code === 'auth') {
        this.stopped = true;
        this.setState('auth');
        ws.close();
        return;
      }
      this.h.onFrame(m);
    };
    ws.onclose = () => {
      if (this.ws !== ws) return;
      this.clear();
      this.ws = null;
      if (this.stopped) return;
      this.setState('offline');
      this.timer = setTimeout(() => this.open(), backoffDelay(this.attempt++));
    };
  }
}
