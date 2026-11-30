import { PUBLIC_SERVER_URL } from '$env/static/public';
import { migrateLocalStorage } from './legacy';
import { ui, adopt, setPusher, isDefault } from './ui.svelte';
import { Api, ApiError, serverBase, wsUrl } from './api';
import type { LinkState } from './connection';
import { startLink, type Link } from './link';
import { cacheGet, cachePut, draftGet, draftSet, kvGet, kvSet, outboxAll, outboxDel, outboxPut, wipe } from './idb';
import type { AppState, ChannelInfo, Message, ServerMsg } from './protocol';

/** A message that has been typed but not acknowledged yet. */
export interface Pending {
  client_id: string;
  channel_id: number;
  content: string;
  reply_to: number | null;
  created: number;
}

migrateLocalStorage();
const KEY = 'session';
const LEGACY = 'kokogram.session';
const SESSION_CH = 'kokogram-session';
const SERVER_KEY = 'kokogram.server';
/** Messages kept in memory per channel. Older ones are dropped from the far end and reload on scroll. */
export const KEEP = 300;

const newId = () => {
  const b = crypto.getRandomValues(new Uint8Array(12));
  return [...b].map((x) => x.toString(16).padStart(2, '0')).join('');
};

class Store {
  base = $state('');
  token = $state<string | null>(null);
  me = $state('');
  link = $state<LinkState>('offline');
  data = $state<AppState | null>(null);
  channelId = $state<number | null>(null);
  messages = $state<Record<number, Message[]>>({});
  pending = $state<Pending[]>([]);
  typing = $state<Record<number, Record<string, number>>>({});
  /** Who the server last said has a live socket. Cleared whenever this tab loses its own connection. */
  present = $state<Record<string, boolean>>({});

  /** Your own dot follows your own socket, everyone else's follows the server. */
  isOnline(name: string): boolean {
    return name === this.me ? this.link === 'online' : !!this.present[name];
  }
  error = $state('');
  hasMore = $state<Record<number, boolean>>({});
  private api!: Api;
  /** The signed-in REST client, for settings that talk to the server (push). */
  client(): Api {
    return this.api;
  }
  unreadTotal(): number {
    return this.channels().reduce((n, c) => n + c.unread, 0);
  }
  private conn: Link | null = null;
  private sessionBc: BroadcastChannel | null = null;
  private seen = 0;
  /** Channels whose newest page came from the server in this session, not only from the cache. */
  private fetched = new Set<number>();

  async init(): Promise<void> {
    this.base = serverBase(localStorage.getItem(SERVER_KEY), PUBLIC_SERVER_URL ?? '', location.origin);
    // Dev: the vite proxy serves /api and /ws on this origin, so never go cross-origin to the backend.
    if (import.meta.env.DEV && /^https?:\/\/(127\.0\.0\.1|localhost):8080$/.test(this.base)) this.base = location.origin;
    this.api = new Api(this.base);
    if (typeof BroadcastChannel !== 'undefined') {
      this.sessionBc = new BroadcastChannel(SESSION_CH);
      this.sessionBc.onmessage = (ev) => {
        if (ev.data === 'out' && this.token) this.signedOut(false);
        // Another tab signed in: pick the session up from storage.
        else if (ev.data === 'in' && !this.token) void this.restore();
      };
    }
    await this.restore();
  }

  private async restore(): Promise<void> {
    let s = await kvGet<{ token: string; username: string }>(KEY);
    if (!s) {
      // Older builds kept the session in localStorage. Move it, then remove it there.
      const raw = localStorage.getItem(LEGACY);
      if (raw) {
        try {
          const old = JSON.parse(raw) as { token: string; username: string };
          if (typeof old.token === 'string' && typeof old.username === 'string') {
            s = old;
            await kvSet(KEY, s);
          }
        } catch {
          /* ignore */
        }
        localStorage.removeItem(LEGACY);
      }
    }
    if (s && typeof s.token === 'string' && typeof s.username === 'string') await this.start(s.token, s.username);
  }

  setServer(url: string): void {
    const b = serverBase(url, '', '');
    if (!b) throw new Error('Enter an http or https address.');
    localStorage.setItem(SERVER_KEY, b);
    this.base = b;
    this.api = new Api(b);
  }

  async auth(mode: 'login' | 'register', username: string, password: string): Promise<void> {
    this.error = '';
    try {
      const r = await (mode === 'login' ? this.api.login(username, password) : this.api.register(username, password));
      await kvSet(KEY, r);
      this.sessionBc?.postMessage('in');
      await this.start(r.token, r.username);
    } catch (e) {
      this.error = e instanceof ApiError ? e.message : 'Something went wrong. Try again.';
    }
  }

  private async start(token: string, username: string): Promise<void> {
    this.token = token;
    this.me = username;
    this.api.token = token;
    this.pending = (await outboxAll()).sort((a, b) => a.created - b.created);
    // Start from the last known state so the app opens and shows cached messages while offline.
    const cached = await kvGet<AppState>('state');
    if (cached && cached.username === username) {
      this.data = cached;
      this.channelId = (await kvGet<number>('channel')) ?? this.channels()[0]?.id ?? null;
      if (this.channelId !== null) await this.select(this.channelId, true);
    }
    try {
      await this.refresh();
    } catch (e) {
      if (e instanceof ApiError && e.status === 401) return this.signedOut(true);
      this.error = e instanceof ApiError ? e.message : '';
    }
    this.conn = startLink(wsUrl(this.base), token, {
      onFrame: (m) => this.frame(m),
      onState: (s) => {
        this.link = s;
        if (s !== 'online') this.present = {};
        if (s === 'auth') this.signedOut(true);
      },
      lastSeen: () => this.seen
    });
  }

  async signOut(): Promise<void> {
    try {
      await this.api.logout();
    } catch {
      /* the token is dropped locally either way */
    }
    this.signedOut(true);
  }

  private signedOut(announce = true): void {
    this.conn?.stop();
    this.conn = null;
    if (announce) this.sessionBc?.postMessage('out');
    void wipe();
    this.token = null;
    this.data = null;
    this.messages = {};
    this.pending = [];
    this.channelId = null;
    this.seen = 0;
    this.fetched.clear();
    this.link = 'offline';
  }

  /// Pulls the account's appearance (last write wins). If the account has none yet, publishes this device's.
  private async syncAppearance(): Promise<void> {
    try {
      const r = (await this.api.appearanceGet()).appearance;
      if (r) adopt(r);
      else if (!isDefault(ui)) void this.api.appearancePut({ ...ui });
    } catch {
      /* offline: the cached local value stays */
    }
  }

  async refresh(): Promise<void> {
    setPusher((u) => void this.api.appearancePut(u).catch(() => {}));
    void this.syncAppearance();
    const s = await this.api.state();
    this.data = s;
    void kvSet('state', $state.snapshot(s));
    const all = this.channels();
    if (this.channelId === null || !all.some((c) => c.id === this.channelId)) this.channelId = all[0]?.id ?? null;
    if (this.channelId !== null && !this.fetched.has(this.channelId)) {
      if (!this.messages[this.channelId]) await this.select(this.channelId);
      else await this.load(this.channelId);
    }
    if (this.channelId !== null) this.readOpen(this.channelId);
  }

  private readOpen(id: number): void {
    const last = this.messages[id]?.at(-1);
    if (last && document.visibilityState === 'visible') this.conn?.send({ t: 'Read', channel_id: id, message_id: last.id });
    this.markRead(id);
  }

  channels(): ChannelInfo[] {
    return this.data ? [...this.data.servers.flatMap((s) => s.channels), ...this.data.dms] : [];
  }

  async select(id: number, cacheOnly = false): Promise<void> {
    this.channelId = id;
    void kvSet('channel', id);
    if (!this.messages[id]) {
      const cached = await cacheGet(id);
      if (cached.length) this.messages[id] = cached;
      if (cacheOnly) return;
      await this.load(id);
    }
    this.readOpen(id);
  }

  private markRead(id: number): void {
    if (!this.data) return;
    for (const c of this.channels()) if (c.id === id) c.unread = 0;
  }

  async load(id: number, before?: number): Promise<void> {
    try {
      const page = await this.api.history(id, before);
      const cur = this.messages[id] ?? [];
      const merged = before ? [...page, ...cur] : mergeById(cur, page);
      this.messages[id] = merged;
      this.hasMore[id] = page.length >= 50;
      this.fetched.add(id);
      for (const m of page) this.seen = Math.max(this.seen, m.id);
      void cachePut(id, page);
    } catch (e) {
      this.error = e instanceof ApiError ? e.message : '';
    }
  }

  loadOlder(id: number): Promise<void> {
    const first = this.messages[id]?.[0];
    return first ? this.load(id, first.id) : Promise.resolve();
  }

  send(channel: number, content: string, replyTo: number | null = null): void {
    const p: Pending = { client_id: newId(), channel_id: channel, content, reply_to: replyTo, created: Date.now() };
    this.pending.push(p);
    void outboxPut($state.snapshot(p));
    this.flush();
  }

  private flush(): void {
    for (const p of this.pending) this.conn?.send({ t: 'Send', channel_id: p.channel_id, client_id: p.client_id, content: p.content, reply_to: p.reply_to });
  }

  typingPing = 0;
  sendTyping(channel: number): void {
    const now = Date.now();
    if (now - this.typingPing < 3000) return;
    this.typingPing = now;
    this.conn?.send({ t: 'Typing', channel_id: channel });
  }

  getDraft = (channel: number) => draftGet(channel);
  setDraft = (channel: number, text: string) => draftSet(channel, text);

  edit = (id: number, content: string) => this.conn?.send({ t: 'Edit', id, content });
  remove = (id: number) => this.conn?.send({ t: 'Delete', id });

  private put(m: Message): void {
    this.seen = Math.max(this.seen, m.id);
    void cachePut(m.channel_id, [m]);
    const list = this.messages[m.channel_id];
    if (!list) return; // channel not opened yet: history loads it on first view
    const i = list.findIndex((x) => x.id === m.id);
    if (i >= 0) list[i] = m;
    else {
      list.push(m);
      if (list.length > KEEP + 50) list.splice(0, list.length - KEEP);
    }
  }

  private frame(m: ServerMsg): void {
    switch (m.t) {
      case 'Welcome':
        if (m.gap) {
          this.messages = {};
          this.fetched.clear();
          if (this.channelId !== null) void this.load(this.channelId);
        }
        this.flush();
        void this.refresh();
        break;
      case 'Ack':
      case 'New':
        for (const p of this.pending) if (p.client_id === m.message.client_id && m.message.author === this.me) void outboxDel(p.client_id);
        this.pending = this.pending.filter((p) => p.client_id !== m.message.client_id || m.message.author !== this.me);
        this.put(m.message);
        if (m.t === 'New' && m.message.channel_id === this.channelId && document.visibilityState === 'visible') this.conn?.send({ t: 'Read', channel_id: m.message.channel_id, message_id: m.message.id });
        else if (m.t === 'New') for (const c of this.channels()) if (c.id === m.message.channel_id) c.unread++;
        break;
      case 'Edited':
        this.put(m.message);
        break;
      case 'Deleted': {
        const l = this.messages[m.channel_id];
        const x = l?.find((y) => y.id === m.id);
        if (x) {
          x.deleted = true;
          x.content = '';
          void cachePut(m.channel_id, [$state.snapshot(x)]);
        }
        break;
      }
      case 'Rejected':
        void outboxDel(m.client_id);
        this.pending = this.pending.filter((p) => p.client_id !== m.client_id);
        this.error = m.message;
        break;
      case 'Typing': {
        const t = (this.typing[m.channel_id] ??= {});
        t[m.username] = Date.now() + 4000;
        break;
      }
      case 'Presence':
        this.present[m.username] = m.online;
        break;
      case 'ReadUpTo':
        this.markRead(m.channel_id);
        break;
      case 'StateChanged':
        void this.refresh();
        break;
      case 'Error':
        this.error = m.message;
        break;
    }
  }
}

function mergeById(a: Message[], b: Message[]): Message[] {
  const m = new Map<number, Message>();
  for (const x of a) m.set(x.id, x);
  for (const x of b) m.set(x.id, x);
  return [...m.values()].sort((x, y) => x.id - y.id);
}

export const store = new Store();
