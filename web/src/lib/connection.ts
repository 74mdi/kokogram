import { backoffDelay } from './backoff';
import { decodeServer, encodeClient, PROTOCOL_VERSION, type ClientMsg, type ServerMsg } from './protocol';

export type LinkState = 'connecting' | 'online' | 'offline' | 'auth';

export interface Handlers {
  onFrame(m: ServerMsg): void;
  onState(s: LinkState): void;
}

const PING_EVERY = 20_000;
const PONG_WITHIN = 10_000;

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

  private kick = (): void => {
    if (this.stopped || (typeof document !== 'undefined' && document.visibilityState === 'hidden')) return;
    if (this.ws?.readyState === WebSocket.OPEN && this.ready) {
      // Prove the link is alive after sleep or a network change.
      this.armPong();
      this.ws.send(encodeClient({ t: 'Ping' }));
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
  }

  private armPong(): void {
    if (this.pongTimer) return;
    this.pongTimer = setTimeout(() => {
      this.pongTimer = null;
      this.ws?.close();
    }, PONG_WITHIN);
  }

  private open(): void {
    this.h.onState('connecting');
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
        return;
      }
      if (m.t === 'Welcome') {
        this.ready = true;
        this.attempt = 0;
        this.ping = setInterval(() => {
          this.armPong();
          this.ws?.send(encodeClient({ t: 'Ping' }));
        }, PING_EVERY);
        this.h.onState('online');
      }
      if (m.t === 'Error' && m.code === 'auth') {
        this.stopped = true;
        this.h.onState('auth');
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
      this.h.onState('offline');
      this.timer = setTimeout(() => this.open(), backoffDelay(this.attempt++));
    };
  }
}
