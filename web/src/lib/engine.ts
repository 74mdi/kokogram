// The client brain: sessions, keys, the mailbox, the outbox and local history. No UI and no Svelte, so the same
// code runs under Node against the real server in the tests. The design is kokogram-client-core/src/core.rs.
import { Api, ApiError, wsUrl, type DeviceKey } from './api';
import { Connection, type LinkState } from './connection';
import { E2eError, GROUP_PREFIX, Identity, groupAccept, groupKeyGiven, groupKeysNeeded, groupOpen, groupSeal, hasSession, imgBytes, isImg, open, parsePayload, payloadBytes, seal, type GroupKeep, type Img, type Payload, type BundleJson } from './e2e';
import type { Msg, OutRow, Store } from './idb';
import type { AppState, InEnvelope, OutEnvelope, ServerMsg } from './protocol';
import { AVATAR_MAX_BYTES, AVATAR_SIDE, IMAGE_TEXT, MESSAGE_MAX_BYTES } from './rules';
import { sealingKey } from './keystore';
import { openRow, queueIsSealed, queueKey, resealQueue, sealRow } from './queue';
import { cleanPhrase, newPhrase, verifier } from './recovery';

/** One-time prekeys uploaded per batch, and the level below which the device tops them up. */
const OTK_LOW = 25;
/**
 * How many times one flush may ask for another pass before it is treated as a loop. Every pass handles every waiting row,
 * so a real queue settles in one or two; the bound exists so a queue that cannot settle stops and says so rather than
 * spinning until the tab runs out of memory.
 */
const FLUSH_PASS_LIMIT = 8;

/** What the app says when the state it needs did not arrive. It names the request, not the server: see refreshState. */
export const MESSAGES_NOT_LOADING = "Messages aren't loading.";

export type EngineEvent =
  | { t: 'link'; state: LinkState }
  | { t: 'state' }
  | { t: 'messages'; chat: number }
  | { t: 'outbox'; chat: number }
  | { t: 'chat-read'; chat: number }
  | { t: 'receipt'; chat: number }
  | { t: 'presence' }
  | { t: 'avatars' }
  | { t: 'names' }
  | { t: 'typing'; chat: number; user: string }
  | { t: 'notify'; chat: number; message: Msg; direct: boolean }
  | { t: 'key-changed'; user: string }
  | { t: 'decrypt-failed'; user: string }
  | { t: 'send-failed'; client_id: string; chat: number; message: string }
  | { t: 'signed-out'; reason: string }
  | { t: 'state-failed'; message: string };

interface Saved {
  username: string;
  token: string;
}

class Retry extends Error {}
class Fail extends Error {}
/** Not a failure: the message cannot go yet, and the reason is a sentence a person can read. */
class Wait extends Error {
  constructor(readonly reason: string) {
    super(reason);
  }
}

const nowSecs = () => Math.floor(Date.now() / 1000);

export class Engine {
  api: Api;
  state: AppState | null = null;
  username: string | null = null;
  link: LinkState = 'offline';
  private conn: Connection | null = null;
  private identity: Identity | null = null;
  private key: Uint8Array | null = null;
  private ownDevice: number | null = null;
  private present = new Set<string>();
  private foreground: number | null = null;
  /** Whether the tab is on screen. A read receipt is a claim to the other person, and a hidden tab cannot make it. */
  private visible = true;
  private inbox: Promise<void> = Promise.resolve();
  /** Group messages that came before their key. They stay unacknowledged, so a restart gets them again from the server. */
  private keyless: InEnvelope[] = [];
  /**
   * Messages from someone whose encryption key changed, held until the person accepts the new key. They are not
   * acknowledged either, so a reload before the person decides does not lose them: the server sends them again. Holding
   * rather than dropping is what the phone and the desktop do, and dropping it here would make "a message was thrown
   * away" the one thing the screen never says.
   */
  private held: InEnvelope[] = [];
  private flushing: Promise<void> | null = null;
  private flushAgain = false;
  private retryTimer: ReturnType<typeof setTimeout> | null = null;
  private mutex: Promise<unknown> = Promise.resolve();
  private counter = 0;
  private nonce = Math.floor(Math.random() * 2 ** 32).toString(16);
  private listeners = new Set<(e: EngineEvent) => void>();

  constructor(private base: string, private deviceName: string, readonly db: Store) {
    this.api = new Api(base);
  }

  on(f: (e: EngineEvent) => void): () => void {
    this.listeners.add(f);
    return () => this.listeners.delete(f);
  }

  private emit(e: EngineEvent): void {
    for (const f of this.listeners) f(e);
  }

  get online(): boolean {
    return this.link === 'online';
  }

  userOnline(name: string): boolean {
    return this.present.has(name);
  }

  /** Resumes the saved session, if any. Returns whether there was one. */
  async restore(): Promise<boolean> {
    const s = await this.db.kvGet<Saved>('session');
    if (!s) return false;
    this.api.token = s.token;
    this.username = s.username;
    this.state = (await this.db.kvGet<AppState>('state')) ?? null;
    this.key = await sealingKey(this.db);
    this.queueSubkey = null;
    await this.openQueue();
    await this.loadIdentity();
    this.connect();
    return true;
  }

  async signIn(username: string, password: string, register: boolean): Promise<void> {
    // A new account makes its recovery phrase here, on the device. The server gets only a verifier.
    const phrase = register ? newPhrase() : null;
    const r = phrase !== null ? await this.api.register(username, password, this.deviceName, verifier(phrase)) : await this.api.login(username, password, this.deviceName);
    await this.begin(r, phrase, phrase !== null);
  }

  /** Signs in with the recovery phrase and sets a new password. The server signs every other device out. */
  async recoverAccount(username: string, rawPhrase: string, password: string): Promise<void> {
    const phrase = cleanPhrase(rawPhrase);
    if (phrase === null) throw new Error('That is not a valid recovery phrase. Check the 12 words.');
    await this.begin(await this.api.recover(username, verifier(phrase), password, this.deviceName), phrase, false);
  }

  /** The recovery phrase this browser holds. A device that signed in with a password alone has none. */
  recoveryPhrase(): Promise<string | undefined> {
    return this.db.kvGet<string>('recovery');
  }

  async recoveryUnconfirmed(): Promise<boolean> {
    return (await this.db.kvGet<boolean>('recovery-unconfirmed')) === true;
  }

  confirmRecoverySaved(): Promise<void> {
    return this.db.kvDel('recovery-unconfirmed');
  }

  /** Makes a new phrase and replaces the old one on the server. Needs the password. */
  async newRecoveryPhrase(password: string): Promise<string> {
    const phrase = newPhrase();
    await this.api.recoveryPut(password, verifier(phrase));
    await this.db.kvSet('recovery', phrase);
    return phrase;
  }

  private async begin(r: { token: string; username: string }, phrase: string | null, unconfirmed: boolean): Promise<void> {
    const lastUser = await this.db.kvGet<string>('last-user');
    if (lastUser !== undefined && lastUser !== r.username) await this.db.wipe();
    else await this.db.resetDevice();
    this.identity = null;
    this.ownDevice = null;
    this.key = await sealingKey(this.db);
    this.queueSubkey = null;
    await this.openQueue();
    this.api.token = r.token;
    this.username = r.username;
    await this.db.kvSet('session', { username: r.username, token: r.token } satisfies Saved);
    await this.db.kvSet('last-user', r.username);
    if (phrase !== null) await this.db.kvSet('recovery', phrase);
    if (unconfirmed) await this.db.kvSet('recovery-unconfirmed', true);
    await this.ensureKeys();
    await this.refreshState();
    this.connect();
  }

  async signOut(): Promise<void> {
    try {
      await this.api.logout();
    } catch {
      /* the token may already be dead; the local sign out is what matters */
    }
    await this.signedOut('Signed out');
  }

  private async signedOut(reason: string): Promise<void> {
    this.conn?.stop();
    this.conn = null;
    this.api.token = null;
    this.username = null;
    this.state = null;
    this.identity = null;
    this.ownDevice = null;
    this.present.clear();
    await this.db.kvDel('session');
    await this.db.kvDel('state');
    await this.db.kvDel('recovery');
    await this.db.kvDel('recovery-unconfirmed');
    this.link = 'offline';
    this.emit({ t: 'signed-out', reason });
  }

  stop(): void {
    if (this.retryTimer) clearTimeout(this.retryTimer);
    this.retryTimer = null;
    this.conn?.stop();
    this.conn = null;
  }

  private connect(): void {
    if (!this.api.token) return;
    this.conn?.stop();
    this.conn = new Connection(wsUrl(this.base), this.api.token, {
      onState: (s) => {
        this.link = s;
        if (s !== 'online') this.present.clear();
        this.emit({ t: 'link', state: s });
        if (s === 'online') void this.afterConnect();
        if (s === 'auth') void this.signedOut('Your session ended. Sign in again.');
      },
      onFrame: (m) => this.onFrame(m)
    });
    this.conn.start();
  }

  private async afterConnect(): Promise<void> {
    await this.ensureKeys();
    // The gate belongs to the engine, so the engine asks: a tab whose store has not spoken yet still must not tell the
    // other person that you are typing or that you read something the account has turned off.
    await this.loadPrivacy();
    await this.refreshState();
    await this.flush();
  }

  /** Reads the account's privacy settings into the gate. A failure leaves them off and the store says why. */
  async loadPrivacy(): Promise<void> {
    try {
      const p = await this.api.settings();
      this.privacy = { presence: !!p.presence, read_receipts: !!p.read_receipts, typing: !!p.typing };
    } catch {
      // Off until an answer arrives; the settings card reports the failure it saw.
    }
  }

  private onFrame(m: ServerMsg): void {
    switch (m.t) {
      case 'Envelope':
        this.inbox = this.inbox.then(() => this.exclusive(() => this.handleEnvelope(m.envelope))).catch(() => {});
        break;
      case 'Ack':
        void this.complete(m.client_id);
        break;
      case 'Presence':
        if (m.online) this.present.add(m.username);
        else this.present.delete(m.username);
        this.emit({ t: 'presence' });
        break;
      case 'Typing':
        this.emit({ t: 'typing', chat: m.chat_id, user: m.username });
        break;
      case 'Rejected':
        // A rate limit is not a refusal: the item stays queued and goes out again shortly.
        if (m.code === 'rate') this.retrySoon();
        else void this.failOut(m.client_id, m.message);
        break;
      case 'StateChanged':
        // The state is what the queue needs: a device publishing its keys is how a waiting message learns it can go, and
        // without the flush here it would wait for a reload.
        void this.refreshState().then(() => this.flush());
        break;
      case 'Error':
        if (m.code === 'update') void this.signedOut('This app is too old for the server. Reload to update Kokogram.');
        // The socket-level limiter answers a burst of sends this way. A rate limit is not a refusal: the item is
        // still in the outbox, so try again shortly rather than leaving it there for good.
        else if (m.code === 'rate') this.retrySoon();
        break;
      default:
        break;
    }
  }

  async refreshState(): Promise<void> {
    try {
      this.state = await this.api.state();
      await this.db.kvSet('state', this.state);
      this.emit({ t: 'state' });
    } catch (e) {
      if (e instanceof ApiError && e.status === 401) await this.signedOut('Your session ended. Sign in again.');
      // A state that could not be fetched is not a state that is empty: the app goes on showing what it cached, so it has
      // to say the answer never came rather than looking like a working app with an old list. The line names the request
      // and not the server, because the dot beside it is the socket's truth: a green dot with "can't reach the server"
      // under it reads as a contradiction, and the person then trusts the dot, which is the wrong one for a list that
      // will not load.
      else this.emit({ t: 'state-failed', message: MESSAGES_NOT_LOADING });
      return;
    }
    await this.syncAvatar();
    await this.syncName();
  }

  /** The display names this device knows, by username. A person without one is shown by username. */
  async names(): Promise<Record<string, string>> {
    return (await this.db.kvGet<Record<string, string>>('names')) ?? {};
  }

  /** Sets or clears your display name here and sends it to every chat, including your own other devices. */
  async setName(name: string | null): Promise<void> {
    const me = this.needSession();
    const clean = name === null ? null : name.trim();
    if (clean !== null && clean.length > 32) throw new Error('A display name can be at most 32 characters.');
    if (clean !== null && /[\u0000-\u001f\u007f]/.test(clean)) throw new Error('A display name cannot hold line breaks or control characters.');
    const value = clean ? clean : null;
    // Milliseconds, so a change right after another one still wins.
    const ts = Date.now();
    await this.db.kvSet('name-mine', { name: value, ts });
    await this.db.kvSet('name-ts', { ...((await this.db.kvGet<Record<string, number>>('name-ts')) ?? {}), [me]: ts });
    await this.keepName(me, value);
    await this.syncName();
  }

  private async keepName(user: string, name: string | null): Promise<void> {
    const all = await this.names();
    if (name) all[user] = name;
    else delete all[user];
    await this.db.kvSet('names', all);
    this.emit({ t: 'names' });
  }

  /** Sends your current name to each chat that has not got this version of it yet. A send that failed is tried again on the next refresh. */
  private async syncName(): Promise<void> {
    const mine = await this.db.kvGet<{ name: string | null; ts: number }>('name-mine');
    if (!mine || !this.state) return;
    const pending = (await this.outboxAll()).filter((o) => o.kind === 'name');
    for (const c of this.state.chats) {
      const queued = pending.filter((o) => o.chat_id === c.id);
      if (queued.some((o) => o.content === String(mine.ts)) || (await this.db.kvGet<string>(`name-sent:${c.id}`)) === String(mine.ts)) continue;
      await this.queue(c.id, 'name', String(mine.ts), null, () => ({ kind: 'name', name: mine.name, ts: mine.ts }));
    }
  }

  /** The profile pictures this device knows, by username. */
  async avatars(): Promise<Record<string, Img>> {
    return (await this.db.kvGet<Record<string, Img>>('avatars')) ?? {};
  }

  /** Sets or removes your picture here and sends it to every chat, including your own other devices. */
  async setAvatar(image: Img | null): Promise<void> {
    const me = this.needSession();
    if (image) {
      image = { mime: image.mime, data: image.data, w: image.w, h: image.h };
      if (!isImg(image) || image.w !== image.h || image.w > AVATAR_SIDE || imgBytes(image) > AVATAR_MAX_BYTES) throw new Error('That is not a usable profile picture.');
    }
    // Milliseconds, so a change right after another one still wins.
    const ts = Date.now();
    await this.db.kvSet('avatar-mine', { image, ts });
    await this.db.kvSet('avatar-ts', { ...((await this.db.kvGet<Record<string, number>>('avatar-ts')) ?? {}), [me]: ts });
    await this.keepAvatar(me, image);
    await this.syncAvatar();
  }

  private async keepAvatar(user: string, image: Img | null): Promise<void> {
    const all = await this.avatars();
    if (image) all[user] = image;
    else delete all[user];
    await this.db.kvSet('avatars', all);
    this.emit({ t: 'avatars' });
  }

  /** Sends your current picture to each chat that has not got this version of it yet. A send that failed is tried again on the next refresh. */
  private async syncAvatar(): Promise<void> {
    const mine = await this.db.kvGet<{ image: Img | null; ts: number }>('avatar-mine');
    if (!mine || !this.state) return;
    const pending = (await this.outboxAll()).filter((o) => o.kind === 'avatar');
    for (const c of this.state.chats) {
      const queued = pending.filter((o) => o.chat_id === c.id);
      if (queued.some((o) => o.content === String(mine.ts)) || (await this.db.kvGet<string>(`avatar-sent:${c.id}`)) === String(mine.ts)) continue;
      // An older picture still waiting goes out first. The receiver keeps the newest by its timestamp.
      await this.queue(c.id, 'avatar', String(mine.ts), null, () => ({ kind: 'avatar', image: mine.image, ts: mine.ts }));
    }
  }

  // ---- keys ----

  private async loadIdentity(): Promise<void> {
    const p = await this.db.kvGet<string>('identity');
    if (p && this.key) {
      try {
        this.identity = Identity.fromEncrypted(p, this.key);
      } catch {
        this.identity = null;
      }
    }
  }

  private async saveIdentity(): Promise<void> {
    if (this.identity && this.key) await this.db.kvSet('identity', this.identity.toEncrypted(this.key));
  }

  /** Makes sure this device has an identity and that the server holds its bundle with enough one-time keys. */
  async ensureKeys(): Promise<void> {
    if (!this.key || !this.api.token) return;
    if (!this.identity) {
      this.identity = new Identity();
      await this.saveIdentity();
      await this.db.kvSet('published', false);
    }
    try {
      const published = (await this.db.kvGet<boolean>('published')) === true;
      if (!published) {
        const up = JSON.parse(this.identity.uploadBundle());
        await this.saveIdentity();
        await this.api.putBundle(up);
        this.identity.markPublished();
        await this.saveIdentity();
        await this.db.kvSet('published', true);
      } else if ((await this.api.keyCount()) < OTK_LOW) {
        const up = JSON.parse(this.identity.uploadBundle());
        await this.saveIdentity();
        await this.api.addOtks(up.one_time_prekeys);
        this.identity.markPublished();
        await this.saveIdentity();
      }
    } catch {
      /* offline or a server hiccup: the next connect tries again */
    }
  }

  private async myDevice(): Promise<number> {
    if (this.ownDevice !== null) return this.ownDevice;
    const d = (await this.api.devices()).find((x) => x.current);
    if (!d) throw new Retry();
    return (this.ownDevice = d.id);
  }

  // ---- sending ----

  /** Sealing and opening both load, advance and save ratchet pickles, so they never overlap. */
  private exclusive<T>(f: () => Promise<T>): Promise<T> {
    const run = this.mutex.then(f, f);
    this.mutex = run.catch(() => {});
    return run;
  }

  private get groups(): GroupKeep {
    return { get: (k) => this.db.kvGet(k), set: (k, v) => this.db.kvSet(k, v), del: (k) => this.db.kvDel(k) };
  }

  // ---- the sealed queue ----

  private queueSubkey: Uint8Array | null = null;

  private get sealKey(): Uint8Array | null {
    return this.key ? (this.queueSubkey ??= queueKey(this.key)) : null;
  }

  /** A queued row as it goes to disk, and as it comes back. Everything else in this file sees the text. */
  private putOut(row: OutRow): Promise<void> {
    const key = this.sealKey;
    // Only reachable before the device key has loaded, which is before there is an account to queue anything for.
    if (!key) return Promise.reject(new Error('a queued message cannot be stored before this device key is loaded'));
    return this.db.outboxPut(sealRow(key, row));
  }

  private async outboxAll(): Promise<OutRow[]> {
    const key = this.sealKey;
    const rows = await this.db.outboxAll();
    // Before there is a key there is nothing sealed to open either; a reader asking then gets the rows as stored.
    return key ? rows.map((row) => openRow(key, row)) : rows;
  }

  /**
   * Records the envelopes a row is waiting to send. The row's sealed body is written once, when it is queued, and this
   * touches only `prepared`: a later pass that re-sealed the text would give the same words a new ciphertext, which is
   * how a queue turns into a loop that never settles.
   */
  private async markPrepared(clientId: string, envs: NonNullable<OutRow['prepared']>): Promise<void> {
    const stored = (await this.db.outboxAll()).find((row) => row.client_id === clientId);
    if (!stored) return;
    // The envelopes and the fact that this store holds them are one write: a row that has them and does not say so is the
    // state the screen cannot describe.
    await this.db.outboxPut({ ...stored, prepared: envs, prep: 'prepared', waiting: undefined });
  }

  /**
   * Says the flush is about to prepare this row and that this store has not recorded a preparation.
   *
   * Written before the attempt, because the failure this state exists for is the write after it: a row prepared in memory
   * whose envelopes cannot be stored keeps this value, which is the truth the screen needs. A row that already says
   * 'prepared' keeps saying it, so a resend never walks backwards.
   */
  private async markTrying(clientId: string): Promise<void> {
    const stored = (await this.db.outboxAll()).find((row) => row.client_id === clientId);
    // Once either real state is recorded there is nothing to say: 'unprepared' is what this write is for, and rewriting it
    // on every pass would touch a row that has not changed.
    if (!stored || stored.prep === 'prepared' || stored.prep === 'unprepared') return;
    await this.db.outboxPut({ ...stored, prep: 'unprepared' });
  }

  /**
   * Records why a row cannot go yet. The row stays queued and the reason stops being true by itself, so the screen says who
   * it is waiting for rather than calling it a failure - the same fact Android and iOS keep, in the same words.
   */
  private async markWaiting(clientId: string, reason: string): Promise<void> {
    const stored = (await this.db.outboxAll()).find((row) => row.client_id === clientId);
    // The same reason twice is the same row: a waiting message is retried on every pass, and rewriting it each time would
    // touch a record that has not changed.
    if (!stored || stored.waiting === reason) return;
    await this.db.outboxPut({ ...stored, waiting: reason });
    this.emit({ t: 'outbox', chat: stored.chat_id });
  }

  /** Takes a message out of the queue and off the screen. The only thing a person can do with a row that cannot go. */
  async discardSend(clientId: string): Promise<boolean> {
    const o = await this.outboxGet(clientId);
    if (!o) return false;
    await this.db.outboxDel(clientId);
    this.emit({ t: 'outbox', chat: o.chat_id });
    return true;
  }

  /**
   * Seals whatever a build before this one left in the clear and records whether this browser's queue is sealed. The
   * answer is stored rather than worked out on every read, the way the native clients keep it.
   */
  private async openQueue(): Promise<void> {
    const key = this.sealKey;
    if (!key) {
      await this.db.kvDel('queue-sealed');
      return;
    }
    const sealed = await resealQueue(this.db, key);
    if (sealed) await this.db.kvSet('queue-sealed', '1');
    else await this.db.kvDel('queue-sealed');
  }

  /**
   * Whether this browser's queue is sealed at rest. The same test the core runs on its own file: the record written when
   * a scan found nothing in the clear is still there, and a scan taken now still finds nothing in the clear. The record
   * alone would be a claim about a scan that may have looked at no rows at all, and a scan alone could be reading a
   * database the record was never written for.
   */
  async queueSealed(): Promise<boolean> {
    return queueIsSealed(await this.db.kvGet<string>('queue-sealed'), await this.db.outboxAll());
  }

  /** The usernames in a group chat, you included, or null for any other chat. */
  private groupMembers(chat: number): string[] | null {
    const c = this.state?.chats.find((x) => x.id === chat);
    return c?.kind === 'group' ? (c.members ?? []) : null;
  }

  private chatPeer(chat: number): string | null {
    return this.state?.chats.find((c) => c.id === chat)?.peer ?? null;
  }

  private async queue(chat: number, kind: OutRow['kind'], content: string, replyTo: number | null, payload: (clientId: string) => Payload, image?: Img): Promise<string> {
    if (kind !== 'read' && this.groupMembers(chat)) {
      // Hand the group key to any device that lacks it first. It sends nothing when everyone already has it.
      const keyId = `${this.nonce}-${this.counter++}`;
      await this.putOut({ client_id: keyId, chat_id: chat, kind: 'gkey', content: '', reply_to: null, payload: '', prepared: null, created: Date.now() * 1000 + (this.counter % 1000) });
    }
    const clientId = `${this.nonce}-${this.counter++}`;
    await this.putOut({ client_id: clientId, chat_id: chat, kind, content, ...(image ? { image } : {}), reply_to: replyTo, payload: JSON.stringify(payload(clientId)), prepared: null, created: Date.now() * 1000 + (this.counter % 1000), prep: 'queued' });
    // Every kind, not only messages: a queued delete is work waiting to go out, and the status line and the deleted row
    // both read the outbox when this fires. Only emitting for messages is why a queued delete used to change nothing on
    // screen.
    this.emit({ t: 'outbox', chat });
    void this.flush();
    return clientId;
  }

  private checkText(text: string): void {
    if (text.trim() === '') throw new Error('Message is empty.');
    if (new TextEncoder().encode(text).length > MESSAGE_MAX_BYTES) throw new Error(`Message is longer than ${MESSAGE_MAX_BYTES} bytes.`);
  }

  /** With an image, the text is an optional caption. Other clients that only know text see the caption, or "[image]". */
  async send(chat: number, text: string, replyTo: number | null = null, image?: Img): Promise<string> {
    this.needSession();
    if (image) {
      // A plain copy: the UI hands over reactive proxies, which IndexedDB cannot store.
      image = { mime: image.mime, data: image.data, w: image.w, h: image.h };
      if (!isImg(image)) throw new Error('That image is not a supported picture, or it is too large.');
      if (text.trim() === '') text = IMAGE_TEXT;
    }
    this.checkText(text);
    const r = replyTo === null ? undefined : await this.db.getMessage(replyTo);
    const reply = r && r.chat_id === chat ? { author: r.author, id: r.client_id } : undefined;
    return this.queue(chat, 'msg', text, replyTo, (id) => ({ kind: 'msg', id, text, ...(reply ? { reply } : {}), ...(image ? { image } : {}), ts: nowSecs() }), image);
  }

  private async ownMessage(id: number): Promise<Msg> {
    const me = this.needSession();
    const m = await this.db.getMessage(id);
    if (!m) throw new Error('No such message.');
    if (m.author !== me || m.deleted) throw new Error('You can only change your own messages.');
    return m;
  }

  /** Edits your own message here at once and tells the other devices as soon as there is a connection. */
  async edit(id: number, text: string): Promise<void> {
    this.checkText(text);
    const m = await this.ownMessage(id);
    const at = nowSecs();
    await this.db.setContent(id, text, at);
    this.emit({ t: 'messages', chat: m.chat_id });
    await this.queue(m.chat_id, 'edit', '', null, () => ({ kind: 'edit', target: m.client_id, text, ts: at }));
  }

  async delete(id: number): Promise<void> {
    const m = await this.ownMessage(id);
    await this.db.markDeleted(id);
    this.emit({ t: 'messages', chat: m.chat_id });
    await this.queue(m.chat_id, 'delete', '', null, () => ({ kind: 'delete', target: m.client_id }));
  }

  private needSession(): string {
    if (!this.username) throw new Error('Not signed in.');
    return this.username;
  }

  private async deviceTargets(users: string[], own: number, mustHave: string | null): Promise<{ user: string; device: number; identity: string }[]> {
    const me = this.needSession();
    const targets: { user: string; device: number; identity: string }[] = [];
    for (const u of users) {
      let list: DeviceKey[];
      try {
        list = await this.api.deviceKeys(u);
      } catch (e) {
        if (e instanceof ApiError && e.status >= 400 && e.status < 500 && e.status !== 401 && e.status !== 429) throw new Fail(e.message);
        throw new Retry();
      }
      // Nothing has failed: the person has not opened Kokogram on a device yet, so there is nothing to encrypt to and the
      // message waits. The same sentence the other two clients say, and the row keeps the message.
      if (list.length === 0 && u === mustHave) throw new Wait(`this will go when ${u} opens Kokogram on a device`);
      for (const d of list) if (!(u === me && d.device_id === own)) targets.push({ user: u, device: d.device_id, identity: d.identity_key });
    }
    return targets;
  }

  /** Seals `plaintext` pairwise for each target, fetching a bundle first where there is no session yet. */
  private async sealEach(targets: { user: string; device: number; identity: string }[], plaintext: Uint8Array): Promise<OutEnvelope[]> {
    if (!this.identity || !this.key) throw new Retry();
    const out: OutEnvelope[] = [];
    for (const t of targets) {
      let bundle: BundleJson | undefined;
      if (!(await hasSession(this.db.keep, t.user, t.device))) {
        // A device this one has never sent to: it missed every picture and name sent before it existed.
        await this.db.kvSet('resend', '1');
        try {
          bundle = await this.api.bundle(t.user, t.device);
        } catch (e) {
          if (e instanceof ApiError && e.status >= 400 && e.status < 500 && e.status !== 401 && e.status !== 429) throw new Fail(e.message);
          throw new Retry();
        }
      }
      try {
        out.push(await seal(this.db.keep, this.key, this.identity, t.user, t.device, t.identity, bundle, plaintext));
      } catch (e) {
        if (e instanceof E2eError && e.kind === 'key-changed') {
          this.emit({ t: 'key-changed', user: e.user });
          throw new Fail(`${e.user}'s safety number changed. Compare it with them, then accept the new key.`);
        }
        throw new Fail('Could not encrypt the message.');
      }
    }
    return out;
  }

  /** Seals one item for every device that should get it. */
  private async prepare(o: OutRow): Promise<OutEnvelope[]> {
    const me = this.needSession();
    const peer = this.chatPeer(o.chat_id);
    if (peer === null || !this.identity || !this.key) throw new Retry();
    let own: number;
    try {
      own = await this.myDevice();
    } catch {
      throw new Retry();
    }
    const members = o.kind === 'read' || o.kind === 'receipt' ? null : this.groupMembers(o.chat_id);
    if (members) return this.prepareGroup(o, members, own);
    const users = o.kind === 'read' || peer === me ? [me] : o.kind === 'receipt' ? [peer] : [peer, me];
    const targets = await this.deviceTargets(users, own, peer !== me ? peer : null);
    return this.sealEach(targets, new TextEncoder().encode(o.payload));
  }

  /** A group item is either the key hand-out (`gkey`, pairwise, only to devices that lack the key) or a payload
   *  encrypted once with the group's sender key and copied to every member device. */
  private async prepareGroup(o: OutRow, members: string[], own: number): Promise<OutEnvelope[]> {
    if (!this.key) throw new Retry();
    const all = await this.deviceTargets(members, own, null);
    const { sid, skey, missing } = await groupKeysNeeded(this.groups, this.key, o.chat_id, all.map((t) => ({ user: t.user, device: t.device })));
    if (o.kind === 'gkey') {
      const need = all.filter((t) => missing.some((m) => m.user === t.user && m.device === t.device));
      const out = await this.sealEach(need, payloadBytes({ kind: 'group_key', session_id: sid, session_key: skey }));
      await groupKeyGiven(this.groups, o.chat_id, need.map((t) => ({ user: t.user, device: t.device })), sid);
      return out;
    }
    if (missing.length > 0) throw new Fail('Could not share the group key with every member.');
    const body = await groupSeal(this.groups, this.key, o.chat_id, new TextEncoder().encode(o.payload));
    return all.map((t) => ({ device_id: t.device, prekey: false, body }));
  }

  /** Seals and sends everything waiting in the outbox, oldest first. Items already sealed are resent as they are. */
  flush(): Promise<void> {
    if (this.flushing) {
      this.flushAgain = true;
      return this.flushing;
    }
    this.flushing = (async () => {
      let passes = 0;
      do {
        // A pass that keeps asking for another one is a loop, not progress. The bound is far above what a queue of any
        // real size needs (each pass handles every waiting row), and hitting it stops the loop and says so instead of
        // spinning until the tab dies.
        if (++passes > FLUSH_PASS_LIMIT) {
          console.error(`kokogram: the queue asked for ${passes} passes without settling; stopping until something changes`);
          break;
        }
        this.flushAgain = false;
        await this.flushOnce();
      } while (this.flushAgain);
    })().finally(() => (this.flushing = null));
    return this.flushing;
  }

  private retrySoon(): void {
    if (this.retryTimer) return;
    this.retryTimer = setTimeout(() => {
      this.retryTimer = null;
      void this.flush();
    }, 3000);
  }

  private async flushOnce(): Promise<void> {
    for (const o of await this.outboxAll()) {
      if (!this.online || !this.conn) return;
      // A refused row waits for the person, not for the next pass: it is not tried again on its own.
      if (o.failed) continue;
      let envs = o.prepared;
      if (!envs) {
        await this.markTrying(o.client_id);
        try {
          envs = await this.exclusive(() => this.prepare(o));
        } catch (e) {
          if (e instanceof Wait) {
            await this.markWaiting(o.client_id, e.reason);
            continue;
          }
          if (e instanceof Fail) {
            await this.failOut(o.client_id, e.message);
            continue;
          }
          // The server may just have asked us to slow down: look again shortly.
          this.retrySoon();
          return;
        }
        await this.markPrepared(o.client_id, envs);
      }
      if (envs.length === 0) await this.complete(o.client_id);
      else this.conn.send({ t: 'Send', chat_id: o.chat_id, client_id: o.client_id, envelopes: envs });
    }
  }

  private async failOut(clientId: string, message: string): Promise<void> {
    const o = await this.outboxGet(clientId);
    if (!o) return;
    // A message the person wrote is kept and marked, exactly as the core does it: dropping the row was how words a person
    // had typed disappeared from the chat with nothing but a banner where they had been. The control kinds have nothing to
    // show, so they are dropped as before.
    if (o.kind === 'msg') {
      await this.db.outboxPut({ ...o, failed: true });
    } else {
      await this.db.outboxDel(clientId);
    }
    this.emit({ t: 'outbox', chat: o.chat_id });
    if (o.kind !== 'read' && o.kind !== 'receipt' && o.kind !== 'avatar' && o.kind !== 'gkey') this.emit({ t: 'send-failed', client_id: clientId, chat: o.chat_id, message });
  }

  /** Puts a refused message back in the queue. False when there was nothing refused to retry. */
  async retrySend(clientId: string): Promise<boolean> {
    const o = await this.outboxGet(clientId);
    if (!o || !o.failed) return false;
    await this.db.outboxPut({ ...o, failed: false, waiting: undefined });
    this.emit({ t: 'outbox', chat: o.chat_id });
    void this.flush();
    return true;
  }

  private async outboxGet(clientId: string): Promise<OutRow | undefined> {
    return (await this.outboxAll()).find((o) => o.client_id === clientId);
  }

  /** The server took the item, or nobody else needed it: a sent message joins the history now. */
  private async complete(clientId: string): Promise<void> {
    const o = await this.outboxGet(clientId);
    if (!o) return;
    await this.db.outboxDel(clientId);
    if (o.kind === 'avatar') await this.db.kvSet(`avatar-sent:${o.chat_id}`, o.content);
    if (o.kind === 'name') await this.db.kvSet(`name-sent:${o.chat_id}`, o.content);
    if (o.kind === 'msg') {
      if ((await this.db.kvGet<string>('resend')) === '1') {
        await this.db.kvSet('resend', '0');
        for (const c of this.state?.chats ?? []) {
          await this.db.kvSet(`avatar-sent:${c.id}`, '');
          await this.db.kvSet(`name-sent:${c.id}`, '');
        }
        await this.syncAvatar();
        await this.syncName();
      }
      await this.db.putMessage({ chat_id: o.chat_id, author: this.username ?? '', client_id: o.client_id, content: o.content, ...(o.image ? { image: o.image } : {}), reply_to: o.reply_to, created: nowSecs(), edited: null, deleted: false });
      this.emit({ t: 'messages', chat: o.chat_id });
    }
    this.emit({ t: 'outbox', chat: o.chat_id });
  }

  /** How many of this person's own messages are waiting to go out. The status line needs it to say what it is doing. */
  queued(): Promise<number> {
    // A delete waiting in the outbox is work that has not gone out, exactly like a message waiting to send. Counting only
    // messages made the connection line say "offline" while a delete sat there unsent, and the deleted message read as
    // simply gone.
    return this.outboxAll().then((all) => all.filter((o) => o.kind === 'msg' || o.kind === 'delete').length);
  }

  pending(chat: number): Promise<OutRow[]> {
    return this.outboxAll().then((all) => all.filter((o) => o.kind === 'msg' && o.chat_id === chat));
  }

  /** The client ids of messages in this chat whose delete is still waiting to go out, so the row can say so. */
  pendingDeletes(chat: number): Promise<string[]> {
    return this.outboxAll().then((all) =>
      all
        .filter((o) => o.kind === 'delete' && o.chat_id === chat)
        .map((o) => {
          try {
            const p = JSON.parse(o.payload) as { target?: unknown };
            return typeof p?.target === 'string' ? p.target : '';
          } catch {
            return '';
          }
        })
        .filter((t) => t !== ''),
    );
  }

  // ---- receiving ----

  private async handleEnvelope(e: InEnvelope): Promise<void> {
    if (await this.db.isProcessed(e.id)) {
      this.conn?.send({ t: 'Ack', ids: [e.id] });
      return;
    }
    if (!this.identity || !this.key) await this.ensureKeys();
    if (!this.identity || !this.key) return;
    if (e.body.startsWith(GROUP_PREFIX)) {
      try {
        const p = parsePayload(await groupOpen(this.groups, this.key, e.chat_id, e.sender, e.sender_device, e.body));
        if (p) await this.apply(e, p);
        else this.emit({ t: 'decrypt-failed', user: e.sender });
      } catch (err) {
        if (err instanceof E2eError && err.kind === 'no-group-key') {
          if (!this.keyless.some((k) => k.id === e.id)) this.keyless.push(e);
          return;
        }
        this.emit({ t: 'decrypt-failed', user: e.sender });
      }
      await this.db.markProcessed(e.id);
      this.conn?.send({ t: 'Ack', ids: [e.id] });
      return;
    }
    let identityKey: string | undefined;
    let plain: Uint8Array | null = null;
    for (;;) {
      try {
        plain = await open(this.db.keep, this.key, this.identity, e.sender, e.sender_device, identityKey, e.prekey, e.body);
        await this.saveIdentity();
        break;
      } catch (err) {
        if (err instanceof E2eError && err.kind === 'need-identity' && identityKey === undefined) {
          let list: DeviceKey[];
          try {
            list = await this.api.deviceKeys(e.sender);
          } catch {
            // Leave it unacked, so a restart gets it again, and look again shortly (the server may just have said 429).
            setTimeout(() => {
              this.inbox = this.inbox.then(() => this.exclusive(() => this.handleEnvelope(e))).catch(() => {});
            }, 3000);
            return;
          }
          identityKey = list.find((d) => d.device_id === e.sender_device)?.identity_key;
          if (identityKey === undefined) break;
          continue;
        }
        if (err instanceof E2eError && err.kind === 'key-changed') {
          // Held, not dropped: the message is still there to open once the person has compared the number and accepted.
          if (!this.held.some((h) => h.id === e.id)) this.held.push(e);
          this.emit({ t: 'key-changed', user: err.user });
          return;
        } else {
          // Say why, on the console only: the next failure of this kind should be diagnosable
          // without guessing. Never in the chat, where it would read as noise to the person.
          console.warn('kokogram: could not open an envelope', {
            kind: err instanceof E2eError ? err.kind : String(err),
            prekey: e.prekey,
            sender: e.sender,
            device: e.sender_device,
            id: e.id,
          });
          // The session is broken. Drop it so the next send from either side starts a new one.
          await this.db.sessionDrop(e.sender, e.sender_device);
          this.emit({ t: 'decrypt-failed', user: e.sender });
        }
        break;
      }
    }
    if (plain) {
      const p = parsePayload(plain);
      if (p) await this.apply(e, p);
      else this.emit({ t: 'decrypt-failed', user: e.sender });
    }
    await this.db.markProcessed(e.id);
    this.conn?.send({ t: 'Ack', ids: [e.id] });
  }

  private async apply(e: InEnvelope, p: Payload): Promise<void> {
    const me = this.username ?? '';
    const chat = e.chat_id;
    switch (p.kind) {
      case 'msg': {
        const replied = p.reply ? await this.db.findMessage(chat, p.reply.author, p.reply.id) : undefined;
        const created = Math.min(Math.max(p.ts, 0), nowSecs());
        const m = await this.db.putMessage({ chat_id: chat, author: e.sender, client_id: p.id, content: p.text, ...(p.image ? { image: p.image } : {}), reply_to: replied?.id ?? null, created, edited: null, deleted: false });
        if (!m) return;
        this.emit({ t: 'messages', chat });
        if (e.sender === me) return;
        if (this.foreground === chat) await this.markRead(chat);
        else {
          this.emit({ t: 'state' });
          const info = this.state?.chats.find((c) => c.id === chat);
          // A muted chat keeps its count and makes no sound, and the alert is the sound. This engine is the web's own
          // copy of the core's design, so it makes the decision in the same place the core does (core.rs, chat_muted):
          // where the notification is raised, not in the screen that draws it. A chat this engine does not know about
          // is not muted - silence is the thing that needs a reason.
          if (!info?.muted) this.emit({ t: 'notify', chat, message: m, direct: info?.kind !== 'self' });
        }
        return;
      }
      case 'edit': {
        const m = await this.db.findMessage(chat, e.sender, p.target);
        if (m) {
          await this.db.setContent(m.id, p.text, Math.min(Math.max(p.ts, 0), nowSecs()));
          this.emit({ t: 'messages', chat });
        }
        return;
      }
      case 'delete': {
        const m = await this.db.findMessage(chat, e.sender, p.target);
        if (m) {
          await this.db.markDeleted(m.id);
          this.emit({ t: 'messages', chat });
        }
        return;
      }
      case 'group_key':
        if (!this.key) return;
        try {
          await groupAccept(this.groups, this.key, chat, e.sender, e.sender_device, p.session_id, p.session_key);
        } catch {
          this.emit({ t: 'decrypt-failed', user: e.sender });
          return;
        }
        for (const k of this.keyless.filter((w) => w.chat_id === chat && w.sender === e.sender && w.sender_device === e.sender_device)) {
          this.keyless = this.keyless.filter((w) => w.id !== k.id);
          await this.handleEnvelope(k);
        }
        return;
      case 'ignored':
        return;
      case 'avatar': {
        // A picture only ever applies to the person who sent it. Your own devices keep yours in sync this way.
        if (p.image && !(p.image.w === p.image.h && p.image.w <= AVATAR_SIDE && imgBytes(p.image) <= AVATAR_MAX_BYTES)) return;
        // The same picture arrives once per chat, and out of order across chats. Keep the newest.
        const seen = (await this.db.kvGet<Record<string, number>>('avatar-ts')) ?? {};
        if ((seen[e.sender] ?? 0) >= p.ts) return;
        seen[e.sender] = p.ts;
        await this.db.kvSet('avatar-ts', seen);
        if (e.sender === me) await this.db.kvSet('avatar-mine', { image: p.image, ts: p.ts });
        await this.keepAvatar(e.sender, p.image);
        return;
      }
      case 'name': {
        // A name only ever applies to the person who sent it. Your own devices keep yours in sync this way.
        const seen = (await this.db.kvGet<Record<string, number>>('name-ts')) ?? {};
        if ((seen[e.sender] ?? 0) >= p.ts) return;
        seen[e.sender] = p.ts;
        await this.db.kvSet('name-ts', seen);
        if (e.sender === me) await this.db.kvSet('name-mine', { name: p.name, ts: p.ts });
        await this.keepName(e.sender, p.name);
        return;
      }
      case 'receipt': {
        // Only the other person can say they read your message.
        if (e.sender === me || p.upto.author !== me) return;
        const m = await this.db.findMessage(chat, p.upto.author, p.upto.id);
        if (!m) return;
        const key = `peer-read:${chat}`;
        const before = (await this.db.kvGet<number>(key)) ?? 0;
        if (m.id > before) {
          await this.db.kvSet(key, m.id);
          this.emit({ t: 'receipt', chat });
        }
        return;
      }
      case 'read': {
        // Only your own devices may move your read marker.
        if (e.sender !== me) return;
        const m = await this.db.findMessage(chat, p.upto.author, p.upto.id);
        if (m) {
          if (await this.db.setReadUpto(chat, m.id)) this.emit({ t: 'state' });
          this.emit({ t: 'chat-read', chat });
        }
        return;
      }
    }
  }

  // ---- reading ----

  /** Called when the tab comes on screen and when it is hidden. Nothing is marked read while it is hidden. */
  setVisible(visible: boolean): void {
    this.visible = visible;
    // Back on screen with a conversation open: whatever arrived while the tab was hidden has now been seen.
    if (visible && this.foreground !== null) void this.markRead(this.foreground);
  }

  /** The chat on screen. Messages arriving in it are read at once. */
  setForeground(chat: number | null): void {
    this.foreground = chat;
    if (chat !== null) void this.markRead(chat);
  }

  async markRead(chat: number): Promise<void> {
    // A hidden tab has not seen anything: the message may have arrived in the chat that was open when the tab was
    // hidden, and telling the other person it was read is a claim the reader never made.
    if (!this.visible) return;
    const me = this.needSession();
    const newest = (await this.db.history(chat, null, 1))[0];
    const had = (await this.db.unread(chat, me)) > 0;
    if (newest && (await this.db.setReadUpto(chat, newest.id))) {
      await this.queue(chat, 'read', '', null, () => ({ kind: 'read', upto: { author: newest.author, id: newest.client_id } }));
      // Tell the other person, unless this is a note to yourself or a group, which has no single reader.
      // The receipt tells the other person you read it, which is what the account's setting is about. The read marker
      // above still goes to your own devices: that is your own state, not a claim to anyone else.
      if (this.privacy.read_receipts && !this.groupMembers(chat) && this.chatPeer(chat) !== me) {
        await this.queue(chat, 'receipt', '', null, () => ({ kind: 'receipt', upto: { author: newest.author, id: newest.client_id } }));
      }
    }
    if (had) this.emit({ t: 'state' });
    this.emit({ t: 'chat-read', chat });
  }

  /** The newest message of yours the other person has read, as this device numbers them. */
  peerRead = async (chat: number): Promise<number | null> => (await this.db.kvGet<number>(`peer-read:${chat}`)) ?? null;

  history = (chat: number, before: number | null, limit: number) => this.db.history(chat, before, limit);
  unread = (chat: number): Promise<number> => this.db.unread(chat, this.username ?? '');

  /**
   * The account's three privacy settings, as this tab last heard them. They start off and stay off until the account
   * answers: a tab that has not been told may not tell the other person that you are typing or that you read something.
   */
  private privacy = { presence: false, read_receipts: false, typing: false };

  setPrivacy(p: { presence: boolean; read_receipts: boolean; typing: boolean }): void {
    this.privacy = { ...p };
  }

  typing(chat: number): void {
    if (!this.privacy.typing) return;
    this.conn?.send({ t: 'Typing', chat_id: chat });
  }

  async openChat(username: string): Promise<number> {
    const r = await this.api.openChat(username);
    await this.refreshState();
    return r.chat_id;
  }

  /** Makes a group you own with `members` (you are added). Returns the chat id. */
  async createGroup(name: string, members: string[]): Promise<number> {
    const r = await this.api.createGroup(name, members);
    await this.refreshState();
    return r.chat_id;
  }

  /** Owner only. */
  async addGroupMember(chat: number, username: string): Promise<void> {
    await this.api.addGroupMember(chat, username);
    await this.refreshState();
  }

  /** The owner removes `username`, or any member removes themselves to leave. */
  async removeGroupMember(chat: number, username: string): Promise<void> {
    await this.api.removeGroupMember(chat, username);
    await this.refreshState();
  }

  // ---- safety numbers ----

  /** One safety number per pinned device of `user`, to compare out of band. */
  async safetyNumbers(user: string): Promise<{ device: number; number: string }[]> {
    if (!this.identity) return [];
    const mine = this.identity.identityKey();
    const { safetyNumber } = await import('./wasm/kokogram_crypto');
    return (await this.db.pinsOf(user)).map((p) => ({ device: p.device, number: safetyNumber(mine, p.identity) }));
  }

  /** After comparing the new number with them: forget the old pins and sessions so the next send starts clean. */
  async acceptKeyChange(user: string): Promise<void> {
    await this.db.forgetPeer(user);
    // What was waiting for this decision opens now, in the order it arrived.
    const waiting = this.held.filter((h) => h.sender === user);
    this.held = this.held.filter((h) => h.sender !== user);
    for (const e of waiting) await this.handleEnvelope(e);
  }
}
