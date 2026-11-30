export const MAX_CONNS_PER_USER = 5;
export const MAX_CONNS_TOTAL = 2000;
/** A socket with more than this buffered is stuck: drop it so it resumes later, like the Rust queue limit. */
const MAX_BUFFERED = 1 << 20;

export interface Sink {
  send(frame: Uint8Array): number;
  getBufferedAmount(): number;
  close(): void;
}

interface Conn {
  id: number;
  device: number;
  sink: Sink;
}

/** Live sockets per user. A frame is encoded once and shared by all recipients. */
export class Hub {
  private conns = new Map<number, Conn[]>();
  private next = 0;
  private total = 0;

  /** Returns null when the server is full. The oldest socket of a user is dropped past the per-user cap. */
  register(uid: number, device: number, sink: Sink): number | null {
    if (this.total >= MAX_CONNS_TOTAL) return null;
    const id = this.next++;
    const v = this.conns.get(uid) ?? [];
    if (v.length >= MAX_CONNS_PER_USER) {
      const old = v.shift()!;
      this.total--;
      old.sink.close();
    }
    v.push({ id, device, sink });
    this.total++;
    this.conns.set(uid, v);
    return id;
  }

  /** Closes the user's sockets for every device `keep` rejects. A revoked device must not stay connected on its old token. */
  closeDevices(uid: number, keep: (device: number) => boolean): void {
    for (const c of this.conns.get(uid) ?? []) if (!keep(c.device)) c.sink.close();
  }

  /** True when a device has at least one live socket. */
  deviceOnline(uid: number, device: number): boolean {
    return (this.conns.get(uid) ?? []).some((c) => c.device === device);
  }

  /** Send to the live sockets of one device. */
  sendDevice(uid: number, device: number, frame: Uint8Array): void {
    const v = this.conns.get(uid);
    if (!v) return;
    const keep: Conn[] = [];
    for (const c of v) {
      if (c.device !== device) { keep.push(c); continue; }
      if (c.sink.getBufferedAmount() > MAX_BUFFERED) { c.sink.close(); this.total--; continue; }
      const r = c.sink.send(frame);
      if (r === 0) { c.sink.close(); this.total--; continue; }
      keep.push(c);
    }
    if (keep.length === 0) this.conns.delete(uid);
    else this.conns.set(uid, keep);
  }

  /** True when this was the user's last socket. */
  unregister(uid: number, id: number): boolean {
    const v = this.conns.get(uid);
    if (!v) return false;
    const keep = v.filter((c) => c.id !== id);
    this.total -= v.length - keep.length;
    if (keep.length === 0) { this.conns.delete(uid); return true; }
    this.conns.set(uid, keep);
    return false;
  }

  isOnline(uid: number): boolean {
    return this.conns.has(uid);
  }

  /** Send to every socket of `users` except `skip`. */
  send(users: number[], frame: Uint8Array, skip?: number): void {
    for (const u of users) {
      const v = this.conns.get(u);
      if (!v) continue;
      const keep: Conn[] = [];
      for (const c of v) {
        if (c.id === skip) { keep.push(c); continue; }
        if (c.sink.getBufferedAmount() > MAX_BUFFERED) { c.sink.close(); this.total--; continue; }
        const r = c.sink.send(frame);
        if (r === 0) { c.sink.close(); this.total--; continue; }
        keep.push(c);
      }
      if (keep.length === 0) this.conns.delete(u);
      else this.conns.set(u, keep);
    }
  }
}
