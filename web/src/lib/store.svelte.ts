// The reactive face of the engine: Svelte state that follows its events. All the real work is in engine.ts.
import { PUBLIC_SERVER_URL } from '$env/static/public';
import { ui, adopt, setPusher, isDefault } from './ui.svelte';
import { ApiError, serverBase } from './api';
import type { LinkState } from './connection';
import { Engine, MESSAGES_NOT_LOADING, type EngineEvent } from './engine';
import { sendError } from './senderror';

import { askRefusal, deviceOnly, PRIVACY_OFF, reverted, saveRefusal, type Privacy } from './privacy';
import { initCrypto, type Img } from './e2e';
import { openStore, type Msg, type OutRow } from './idb';
import { NOTIFY_KEY, loadNotify, noteSupported, noteWanted, notifyText, saveNotify, showNote, type NotifyPrefs } from './notify';
import { decryptNotice } from './notice';
import { countedChats, totalUnread } from './unread';
import { Latest } from './latest';
import { DEVICE_NOTICE, QUEUE_SEAL_NOTICE, deviceNoticeKey, deviceNoticeWanted, otherDevices, queueNoticeKey, queueNoticeWanted } from './devices';
import type { ChatInfo } from './protocol';
import { IMAGE_TEXT, chatOrder } from './rules';

/** How long a delete waits so it can be taken back. */
const DELETE_HOLD_MS = 5000;

/** How long the encryption module gets to arrive before the person is told it did not, rather than left on a splash. */
const CRYPTO_LOAD_LIMIT_MS = 20_000;
const SERVER_KEY = 'kokogram.server';
const PAGE = 50;

/** "Web (Firefox)" and the like. Shown in the device list, so it only needs to be recognisable. */
function deviceName(): string {
  const ua = navigator.userAgent;
  const browser = /Edg\//.test(ua) ? 'Edge' : /Firefox\//.test(ua) ? 'Firefox' : /Chrome\//.test(ua) ? 'Chrome' : /Safari\//.test(ua) ? 'Safari' : 'browser';
  return `Web (${browser})`;
}

class Store {
  base = $state('');
  ready = $state(false);
  /** Another tab of this browser owns the keys and the socket. This tab waits for it to close. */
  otherTab = $state(false);
  signedIn = $state(false);
  me = $state('');
  link = $state<LinkState>('offline');
  chats = $state<ChatInfo[]>([]);
  unread = $state<Record<number, number>>({});
  /** Newest message text per chat, for the list. Never leaves this device. */
  preview = $state<Record<number, string>>({});
  /** A data URL of the newest message's picture, per chat, so the row can show it instead of the word for it. */
  previewPic = $state<Record<number, string>>({});
  archived = $state<ChatInfo[]>([]);
  /** Profile pictures people sent you (and yours), by username. */
  avatars = $state<Record<string, Img>>({});
  /** Display names by username. Empty for anyone who has not set one. */
  names = $state<Record<string, string>>({});
  chatId = $state<number | null>(null);
  messages = $state<Record<number, Msg[]>>({});
  /** Per chat: the newest message of yours the other person has read. */
  peerRead = $state<Record<number, number>>({});
  pending = $state<OutRow[]>([]);
  /** Client ids of messages in this chat whose delete has not reached the server yet. A pending, not a failure. */
  pendingDeletes = $state<string[]>([]);
  /** Messages of the person's own that are still in the outbox. The connection line says "sending later" only for these. */
  queued = $state(0);
  hasMore = $state<Record<number, boolean>>({});
  typing = $state<Record<number, Record<string, number>>>({});
  /** Bumped when presence changes, so `isOnline` readers re-run. */
  private presenceTick = $state(0);
  /** Whose safety number changed and has not been accepted yet. */
  keyChanged = $state<string | null>(null);
  /** People you have blocked. The server refuses their messages either way; this is the UI's copy. */
  blocked = $state<string[]>([]);
  /** Why the blocked list is not known, when asking failed. Null once an answer has arrived. */
  blockedError = $state<string | null>(null);
  /** The account's three privacy settings, as the last answer had them. Off until the account says otherwise. */
  privacy = $state<Privacy>({ ...PRIVACY_OFF });
  /** Whether the switches came from the account, and why they did not. */
  privacyKnown = $state(false);
  privacyError = $state<string | null>(null);
  /** An appearance change the account did not take. The line under those controls promises the other devices follow. */
  appearanceError = $state<string | null>(null);
  /** Alerts from a background tab: on or off, and whether they carry the sender and the message. */
  notifyPrefs = $state<NotifyPrefs>(loadNotify(typeof localStorage === 'undefined' ? null : localStorage.getItem(NOTIFY_KEY)));
  /** A new account has not yet said it saved its recovery phrase, so the app shows it first. */
  recoveryPending = $state(false);
  error = $state('');
  notice = $state('');
  /** The chat a decryption notice belongs to, so it can be shown once and dropped when that chat is opened. */
  noticeChat = $state<number | null>(null);
  /** Shown once on a device that is not the only one on the account: see devices.ts. */
  deviceNotice = $state('');
  /** Said once per account when this browser cannot confirm its queue of unsent messages is sealed. */
  queueNotice = $state('');
  private engine: Engine | null = null;
  private shown: Record<number, number> = {};

  get client() {
    return this.engine!.api;
  }

  isOnline(name: string): boolean {
    void this.presenceTick;
    return name === this.me ? this.link === 'online' : !!this.engine?.userOnline(name);
  }

  unreadTotal(): number {
    return totalUnread(this.unread);
  }

  /**
   * What a person is told when the encryption module did not load. The engine only exists once it has, and every screen
   * that signs in, recovers an account or reads a message needs it: without this the form showed a TypeError in the box
   * where the password goes, which says nothing to anyone.
   */
  static readonly NO_CRYPTO =
    'Kokogram could not load the part of itself that encrypts your messages, so it cannot sign you in yet. Reload the page; if it keeps happening, check your connection.';

  async init(): Promise<void> {
    this.base = serverBase(localStorage.getItem(SERVER_KEY), PUBLIC_SERVER_URL ?? '', location.origin);
    // Dev: the vite proxy serves /api and /ws on this origin, so never go cross-origin to the backend.
    if (import.meta.env.DEV && /^https?:\/\/(127\.0\.0\.1|localhost):8080$/.test(this.base)) this.base = location.origin;
    try {
      // Bounded, because a request that never settles is not a load that finishes late: with a stalled connection the
      // splash stayed up for as long as the tab was open, with nothing said and no way out but a manual reload. The
      // module is a few hundred kilobytes, so this is generous for it and short enough to say something when it stalls.
      await Promise.race([
        initCrypto(),
        new Promise((_, reject) => setTimeout(() => reject(new Error('the encryption module did not load in time')), CRYPTO_LOAD_LIMIT_MS)),
      ]);
      await this.takeLock();
      this.engine = new Engine(this.base, deviceName(), openStore());
      this.engine.on((e) => void this.onEvent(e));
      // A hidden tab must not report messages as read, so the engine is told the tab's visibility from the start and
      // whenever it changes.
      this.watchVisibility();
      this.signedIn = await this.engine.restore();
      if (this.signedIn) await this.afterSignIn();
      this.recoveryPending = this.signedIn && (await this.engine.recoveryUnconfirmed());
    } catch (e) {
      // A failed module load is the common case here and it has its own sentence; anything else keeps its own message.
      this.error = this.engine ? (e instanceof Error ? e.message : 'Could not start.') : Store.NO_CRYPTO;
    }
    this.ready = true;
  }

  /** Two tabs must not both advance the same ratchets, so one tab at a time owns the engine. */
  private async takeLock(): Promise<void> {
    if (!('locks' in navigator)) return;
    /** Holds the lock for the life of the tab and reports whether it was free right now. */
    const grab = (ifAvailable: boolean) =>
      new Promise<boolean>((resolve) => {
        void navigator.locks.request('kokogram-engine', { ifAvailable }, (l) => {
          resolve(l !== null);
          return l ? new Promise<never>(() => {}) : null;
        });
      });
    if (await grab(true)) return;
    this.otherTab = true;
    await grab(false);
    this.otherTab = false;
  }

  setServer(url: string): void {
    const b = serverBase(url, '', '');
    if (!b) throw new Error('Enter an http or https address.');
    localStorage.setItem(SERVER_KEY, b);
    location.reload();
  }

  async auth(mode: 'login' | 'register', username: string, password: string): Promise<void> {
    this.error = '';
    if (!this.engine) {
      this.error = Store.NO_CRYPTO;
      return;
    }
    try {
      await this.engine!.signIn(username, password, mode === 'register');
      await this.finishAuth();
    } catch (e) {
      this.error = e instanceof ApiError ? e.message : e instanceof Error ? e.message : 'Something went wrong. Try again.';
    }
  }

  /** Signs in with the recovery phrase and a new password. */
  async recover(username: string, phrase: string, password: string): Promise<void> {
    this.error = '';
    if (!this.engine) {
      this.error = Store.NO_CRYPTO;
      return;
    }
    try {
      await this.engine!.recoverAccount(username, phrase, password);
      await this.finishAuth();
    } catch (e) {
      this.error = e instanceof ApiError ? e.message : e instanceof Error ? e.message : 'Something went wrong. Try again.';
    }
  }

  private async finishAuth(): Promise<void> {
    this.signedIn = true;
    this.recoveryPending = await this.engine!.recoveryUnconfirmed();
    await this.afterSignIn();
  }

  recoveryPhrase = () => this.engine!.recoveryPhrase();
  recoveryIsSet = () => this.engine!.api.recoveryIsSet();
  newRecoveryPhrase = (password: string) => this.engine!.newRecoveryPhrase(password);
  async confirmRecoverySaved(): Promise<void> {
    await this.engine!.confirmRecoverySaved();
    this.recoveryPending = false;
  }

  private async afterSignIn(): Promise<void> {
    const e = this.engine!;
    this.me = e.username ?? '';
    this.link = e.link;
    this.syncState();
    await this.refreshUnread();
    await this.refreshQueued();
    await this.refreshBlocked();
    await this.refreshPrivacy();
    await this.checkOtherDevices();
    await this.checkQueueSeal();
    // The answer is kept: the line under those controls says the change is saved on the account, so a push that did not
    // land has to say it stayed here.
    setPusher((u) =>
      void e.api
        .appearancePut(u)
        .then(() => { this.appearanceError = null; })
        .catch((err) => { this.appearanceError = deviceOnly(err); }),
    );
    try {
      const r = (await e.api.appearanceGet()).appearance;
      if (r) adopt(r);
      else if (!isDefault(ui)) void e.api.appearancePut({ ...ui }).then(() => { this.appearanceError = null; }).catch((err) => { this.appearanceError = deviceOnly(err); });
    } catch {
      /* offline: the local look stays */
    }
    if (this.chatId === null && this.chats[0]) await this.select(this.chats[0].id);
  }

  private syncState(): void {
    const s = this.engine!.state;
    if (s) {
      this.me = s.username;
      // Pinned chats first, then the server's order.
      this.chats = s.chats.filter((c) => !c.archived).sort(chatOrder);
      this.archived = s.chats.filter((c) => c.archived);
    }
  }

  /** Only the newest refresh may be applied: an older one can finish later, and its counts are older. */
  private unreadLatest = new Latest<void>();

  private async refreshUnread(): Promise<void> {
    await this.unreadLatest.run(() => this.readUnread());
  }

  private async readUnread(): Promise<void> {
    const next: Record<number, number> = {};
    const prev: Record<number, string> = {};
    const pics: Record<number, string> = {};
    // Archived chats are counted too: the title is the sum, and out of the way is not a promise that nothing arrived.
    for (const c of countedChats(this.chats, this.archived)) {
      next[c.id] = await this.engine!.unread(c.id);
      const last = (await this.engine!.history(c.id, null, 1))[0];
      if (last && last.deleted) {
        // The list and the row have to say the same thing. This used to say nothing at all for a deleted message while
        // the other clients said "message deleted", and a delete still in the outbox has not reached the other devices,
        // so the preview says that too.
        const pending = (await this.engine!.pendingDeletes(c.id)).includes(last.client_id);
        prev[c.id] = pending ? 'message deleted, still going out' : 'message deleted';
      } else if (last) {
        if (last.image) pics[c.id] = `data:${last.image.mime};base64,${last.image.data}`;
        // The picture is right there; the word for it adds nothing. A caption still shows.
        const text = last.image && last.content === '[image]' ? '' : last.content.replace(/\s+/g, ' ').slice(0, 80);
        if (text) prev[c.id] = (last.author === this.me ? 'You: ' : '') + text;
      }
    }
    this.unread = next;
    this.preview = prev;
    this.previewPic = pics;
  }

  private async load(chat: number): Promise<void> {
    const want = Math.max(this.shown[chat] ?? PAGE, PAGE);
    const rows = await this.engine!.history(chat, null, want);
    this.messages[chat] = rows;
    this.hasMore[chat] = rows.length >= want;
    this.shown[chat] = want;
  }

  private async onEvent(e: EngineEvent): Promise<void> {
    switch (e.t) {
      case 'link':
        this.link = e.state;
        await this.refreshQueued();
        if (e.state === 'online') this.error = '';
        this.presenceTick++;
        break;
      case 'state-failed':
        this.error = e.message;
        break;
      case 'state':
        // A state that arrives clears the line about one that did not, and nothing else.
        if (this.error === MESSAGES_NOT_LOADING) this.error = '';
        this.syncState();
        await this.refreshUnread();
        this.avatars = await this.engine!.avatars();
        this.names = await this.engine!.names();
        break;
      case 'avatars':
        this.avatars = await this.engine!.avatars();
        break;
      case 'names':
        this.names = await this.engine!.names();
        this.names = await this.engine!.names();
        break;
      case 'messages':
        if (this.messages[e.chat] || this.chatId === e.chat) await this.load(e.chat);
        await this.refreshUnread();
        if (this.chatId === e.chat) await this.refreshPending();
        break;
      case 'outbox':
        await this.refreshPending();
        await this.refreshQueued();
        break;
      case 'chat-read':
        await this.refreshUnread();
        break;
      case 'receipt':
        await this.refreshPeerRead(e.chat);
        break;
      case 'presence':
        this.presenceTick++;
        break;
      case 'typing':
        (this.typing[e.chat] ??= {})[e.user] = Date.now() + 5000;
        break;
      case 'key-changed':
        this.keyChanged = e.user;
        break;
      case 'decrypt-failed': {
        const n = decryptNotice(e.user, this.chats);
        this.notice = n.text;
        this.noticeChat = n.chat;
        break;
      }
      case 'send-failed':
        this.error = e.message;
        break;
      case 'signed-out':
        this.signedIn = false;
        this.recoveryPending = false;
        this.chats = [];
        this.avatars = {};
        this.previewPic = {};
        this.messages = {};
        this.unread = {};
        this.chatId = null;
        this.error = e.reason === 'Signed out' ? '' : e.reason;
        break;
      case 'notify':
        this.alert(e.chat, e.message, e.direct);
        break;
    }
  }

  private async refreshPeerRead(chat: number): Promise<void> {
    const id = await this.engine!.peerRead(chat);
    if (id !== null) this.peerRead[chat] = id;
  }

  /** Tells a new device, once, that the account has another one which may be holding messages for it. */
  /**
   * Says so, once, when the engine cannot confirm this browser's queue is sealed at rest. The answer comes from the file
   * itself, not from an assumption about the build, and a sealed queue says nothing at all.
   */
  private async checkQueueSeal(): Promise<void> {
    const me = this.me;
    if (!me) return;
    let told = false;
    try {
      told = localStorage.getItem(queueNoticeKey(me)) !== null;
    } catch {
      /* private mode: the line shows again next time, which is the harmless way to be wrong */
    }
    let sealed = true;
    try {
      sealed = await this.engine!.queueSealed();
    } catch {
      // A queue the engine cannot answer for is not one to vouch for.
      sealed = false;
    }
    this.queueNotice = queueNoticeWanted(sealed, told) ? QUEUE_SEAL_NOTICE : '';
  }

  dismissQueueNotice(): void {
    this.queueNotice = '';
    try {
      localStorage.setItem(queueNoticeKey(this.me), '1');
    } catch {
      /* private mode */
    }
  }

  private async checkOtherDevices(): Promise<void> {
    const me = this.me;
    if (!me) return;
    try {
      const others = otherDevices(await this.engine!.api.devices());
      let told = false;
      try {
        told = localStorage.getItem(deviceNoticeKey(me)) !== null;
      } catch {
        /* private mode: the notice shows again next time, which is the harmless way to be wrong */
      }
      this.deviceNotice = deviceNoticeWanted(others, told) ? DEVICE_NOTICE : '';
    } catch {
      // Offline, or the server would not say: saying nothing is better than saying something unverified.
      this.deviceNotice = '';
    }
  }

  dismissDeviceNotice(): void {
    this.deviceNotice = '';
    try {
      localStorage.setItem(deviceNoticeKey(this.me), '1');
    } catch {
      /* private mode */
    }
  }

  private async refreshQueued(): Promise<void> {
    this.queued = await this.engine!.queued();
  }

  /** Puts a refused message back in the queue. */
  async retryPending(clientId: string): Promise<void> {
    if (!this.engine) return;
    await this.engine.retrySend(clientId);
    await this.refreshPending();
  }

  /** Takes a queued message off the screen and out of the store. The only thing a person can do with a row that cannot go. */
  async discardPending(clientId: string): Promise<void> {
    if (!this.engine) return;
    await this.engine.discardSend(clientId);
    await this.refreshPending();
  }

  private async refreshPending(): Promise<void> {
    this.pending = this.chatId === null ? [] : await this.engine!.pending(this.chatId);
    this.pendingDeletes = this.chatId === null ? [] : await this.engine!.pendingDeletes(this.chatId);
  }

  /** The name a chat goes by in the list, the header and an alert. */
  private chatName(c: ChatInfo): string {
    return c.kind === 'self' ? 'Note to self' : (this.names[c.peer] ?? c.peer);
  }

  /** One alert for a message in a chat that is not open, when this browser may notify and the tab is behind. */
  private alert(chat: number, m: Msg, direct: boolean): void {
    const c = this.chats.find((x) => x.id === chat);
    const permission = noteSupported() ? Notification.permission : 'denied';
    if (!c || !noteWanted(this.notifyPrefs, { direct, permission, visibility: document.visibilityState })) return;
    const text = m.image && m.content === IMAGE_TEXT ? 'Picture' : m.content;
    const { title, body } = notifyText(this.chatName(c), text, this.notifyPrefs.hide);
    showNote({ title, body, tag: `kokogram-chat-${chat}`, onclick: () => void this.select(chat) });
  }

  setNotify(p: NotifyPrefs): void {
    this.notifyPrefs = p;
    saveNotify(p);
  }

  async select(chat: number): Promise<void> {
    this.chatId = chat;
    this.error = '';
    // They are looking at the chat the notice was about: it has done its job.
    if (this.noticeChat === chat) {
      this.notice = '';
      this.noticeChat = null;
    }
    await this.load(chat);
    await this.refreshPending();
    await this.refreshPeerRead(chat);
    this.engine!.setForeground(chat);
  }

  /**
   * The tab's visibility, told to the engine: a hidden tab must not report messages as read. Registered once when the
   * engine starts, and immediately for the state it starts in.
   */
  watchVisibility(): void {
    if (typeof document === 'undefined' || typeof document.addEventListener !== 'function') return;
    const apply = () => this.engine?.setVisible(document.visibilityState === 'visible');
    apply();
    document.addEventListener('visibilitychange', apply);
  }

  async loadOlder(chat: number): Promise<void> {
    this.shown[chat] = (this.shown[chat] ?? PAGE) + PAGE;
    await this.load(chat);
  }

  async openChat(username: string): Promise<void> {
    const id = await this.engine!.openChat(username);
    this.syncState();
    await this.refreshUnread();
    await this.select(id);
  }

  async createGroup(name: string, members: string[]): Promise<void> {
    const id = await this.engine!.createGroup(name, members);
    this.syncState();
    await this.refreshUnread();
    await this.select(id);
  }

  addGroupMember = async (chat: number, username: string) => {
    await this.engine!.addGroupMember(chat, username);
    this.syncState();
  };

  removeGroupMember = async (chat: number, username: string) => {
    await this.engine!.removeGroupMember(chat, username);
    this.syncState();
  };

  searchUsers = (q: string) => this.engine!.api.searchUsers(q);
  setChat = (chat: number, b: { pinned?: boolean; muted?: boolean; archived?: boolean }) => this.engine!.api.chatSettings(chat, b).then(() => this.engine!.refreshState());
  setAvatar = (image: Img | null) => this.engine!.setAvatar(image);
  setName = (name: string | null) => this.engine!.setName(name);
  devices = () => this.engine!.api.devices();
  pushKey = () => this.engine!.api.pushKey();
  pushAdd = (b: { kind: string; endpoint: string; p256dh?: string; auth?: string }) => this.engine!.api.pushAdd(b);
  pushRemove = (endpoint: string) => this.engine!.api.pushRemove(endpoint);
  // True when the message is in the outbox. False means it is nowhere: the composer keeps the words and the line says
  // why, because a message that was never queued must not look like one that is on its way.
  send = (chat: number, text: string, replyTo: number | null, image?: Img) =>
    this.engine!.send(chat, text, replyTo, image).then(
      () => true,
      (e) => {
        this.error = sendError(e);
        return false;
      },
    );
  edit = (id: number, text: string) => this.engine!.edit(id, text).catch((e) => void (this.error = e instanceof Error ? e.message : 'Could not edit.'));
  /** A delete that is holding for its undo window. Only one at a time: a new delete settles the last one first. */
  pendingDelete = $state<{ id: number } | null>(null);
  private deleteTimer: ReturnType<typeof setTimeout> | null = null;

  /** Holds the delete for a moment so a mistap can be taken back. Nothing leaves the device until the hold ends. */
  remove = (id: number) => {
    this.commitDelete();
    this.pendingDelete = { id };
    this.deleteTimer = setTimeout(() => this.commitDelete(), DELETE_HOLD_MS);
  };

  /** Sends the held delete now. */
  commitDelete = () => {
    if (this.deleteTimer) { clearTimeout(this.deleteTimer); this.deleteTimer = null; }
    const held = this.pendingDelete;
    this.pendingDelete = null;
    if (held) this.engine!.delete(held.id).catch((e) => void (this.error = e instanceof Error ? e.message : 'Could not delete.'));
  };

  /** Takes the delete back. The message stays, here and on the other person's device. */
  undoDelete = () => {
    if (this.deleteTimer) { clearTimeout(this.deleteTimer); this.deleteTimer = null; }
    this.pendingDelete = null;
  };
  sendTyping = (chat: number) => this.engine?.typing(chat);
  getDraft = (chat: number) => this.engine!.db.kvGet<string>('draft:' + chat);
  setDraft = (chat: number, text: string) => (text ? this.engine!.db.kvSet('draft:' + chat, text) : this.engine!.db.kvDel('draft:' + chat));
  safetyNumbers = (user: string) => this.engine!.safetyNumbers(user);
  /** Every stored message whose text matches, newest first, across every conversation this browser holds. */
  search = (query: string): Promise<Msg[]> => (query.trim() ? this.engine!.db.searchMessages(query) : Promise.resolve([]));

  isBlocked(name: string): boolean {
    return this.blocked.includes(name);
  }

  /** Asks the account which settings it has. A failed ask says so; it never draws this tab's values as the account's. */
  async refreshPrivacy(): Promise<void> {
    this.privacyError = null;
    this.privacyKnown = false;
    try {
      const p = await this.client.settings();
      this.privacy = { presence: !!p.presence, read_receipts: !!p.read_receipts, typing: !!p.typing };
      this.engine?.setPrivacy(this.privacy);
      this.privacyKnown = true;
    } catch (e) {
      this.privacyError = askRefusal(e);
    }
  }

  /** Turns one switch: it moves at once, goes back if the account did not take it, and says why. */
  async setPrivacy(which: 'presence' | 'read_receipts' | 'typing', on: boolean): Promise<void> {
    const before = { ...this.privacy };
    const next = { ...before, [which]: on };
    this.privacy = next;
    this.privacyError = null;
    this.engine?.setPrivacy(next);
    try {
      await this.client.saveSettings(next);
    } catch (e) {
      this.privacy = reverted(before);
      this.engine?.setPrivacy(this.privacy);
      this.privacyError = saveRefusal(e);
    }
  }

  async refreshBlocked(): Promise<void> {
    try {
      this.blocked = await this.client.blocked();
      this.blockedError = null;
    } catch (e) {
      // Keep what we had, and say that it is old: an empty list would claim nobody is blocked, which is a fact about
      // the account that a failed ask never established.
      this.blockedError = 'could not ask the server who is blocked: ' + (e instanceof ApiError ? e.message : e instanceof Error ? e.message : 'the server could not be reached');
    }
  }

  /** Block or unblock someone, then take the server's own list as the truth. */
  async setBlocked(name: string, on: boolean): Promise<void> {
    try {
      if (on) await this.client.block(name);
      else await this.client.unblock(name);
      await this.refreshBlocked();
    } catch (e) {
      this.error = e instanceof Error ? e.message : 'Could not change that.';
    }
  }

  async acceptKeyChange(user: string): Promise<void> {
    await this.engine!.acceptKeyChange(user);
    this.keyChanged = null;
    this.error = '';
  }

  async signOut(): Promise<void> {
    await this.engine!.signOut();
    await this.engine!.db.wipe();
  }
}

export const store = new Store();
export const KEEP = 300;
