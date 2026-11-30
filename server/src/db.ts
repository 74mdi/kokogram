// SQLite storage (WAL, one file). Chats and note to self only: no servers,
// channels, roles, invites or webhooks. Versioned through the migrations
// table; new schemas append a migration, never edit an old one.
import { Database } from "bun:sqlite";
import { MESSAGE_MAX_BYTES, normalizeUsername, passwordOk, utf8Len } from "./core.ts";
import type { ChatInfo, ChatKind, DeviceInfo, Message, State } from "./protocol.ts";

export type DbErrorKind = "invalid" | "conflict" | "not_found" | "forbidden" | "auth" | "internal";

export class DbError extends Error {
  constructor(public kind: DbErrorKind, message = "") {
    super(message || kind);
  }
}

export const RESUME_LIMIT = 500;
/** Server-side cap on stored one-time prekeys per device. */
export const MAX_OTKS = 200;
export const MAX_PUSH_PER_USER = 10;
export const MAX_DEVICE_NAME = 48;

export interface PushSub {
  user_id: number;
  kind: string;
  endpoint: string;
  p256dh: string | null;
  auth: string | null;
}

export interface Appearance {
  theme: string;
  shape: string;
  accent: string;
  updated: number;
}

export interface UserSettings {
  presence: boolean;
  read_receipts: boolean;
  typing: boolean;
}

/** One entry per schema version. Migrations run in order inside a transaction. */
const MIGRATIONS: string[] = [
  `
  CREATE TABLE users(id INTEGER PRIMARY KEY, username TEXT NOT NULL UNIQUE, pass TEXT NOT NULL, created INTEGER NOT NULL);
  CREATE TABLE devices(id INTEGER PRIMARY KEY, token_hash TEXT NOT NULL UNIQUE, user_id INTEGER NOT NULL REFERENCES users(id), name TEXT NOT NULL, created INTEGER NOT NULL, last_active INTEGER NOT NULL);
  CREATE TABLE chats(id INTEGER PRIMARY KEY, kind TEXT NOT NULL CHECK(kind IN ('self','dm')), a INTEGER NOT NULL REFERENCES users(id), b INTEGER REFERENCES users(id));
  CREATE UNIQUE INDEX chat_pair ON chats(kind,a,b);
  CREATE TABLE messages(id INTEGER PRIMARY KEY AUTOINCREMENT, chat_id INTEGER NOT NULL REFERENCES chats(id), author_id INTEGER NOT NULL REFERENCES users(id), client_id TEXT NOT NULL, content TEXT NOT NULL, reply_to INTEGER, created INTEGER NOT NULL, edited INTEGER, deleted INTEGER NOT NULL DEFAULT 0, UNIQUE(author_id,client_id));
  CREATE INDEX msg_chat ON messages(chat_id,id);
  CREATE TABLE reads(user_id INTEGER NOT NULL, chat_id INTEGER NOT NULL, last_id INTEGER NOT NULL, PRIMARY KEY(user_id,chat_id));
  CREATE TABLE chat_settings(user_id INTEGER NOT NULL, chat_id INTEGER NOT NULL, pinned INTEGER NOT NULL DEFAULT 0, muted INTEGER NOT NULL DEFAULT 0, archived INTEGER NOT NULL DEFAULT 0, PRIMARY KEY(user_id,chat_id));
  CREATE TABLE blocks(user_id INTEGER NOT NULL, blocked_id INTEGER NOT NULL, created INTEGER NOT NULL, PRIMARY KEY(user_id,blocked_id));
  CREATE TABLE user_settings(user_id INTEGER PRIMARY KEY REFERENCES users(id), presence INTEGER NOT NULL DEFAULT 1, read_receipts INTEGER NOT NULL DEFAULT 1, typing INTEGER NOT NULL DEFAULT 1);
  CREATE TABLE push_subs(id INTEGER PRIMARY KEY, user_id INTEGER NOT NULL REFERENCES users(id), kind TEXT NOT NULL, endpoint TEXT NOT NULL UNIQUE, p256dh TEXT, auth TEXT, created INTEGER NOT NULL);
  CREATE INDEX push_user ON push_subs(user_id);
  CREATE TABLE push_vapid(id INTEGER PRIMARY KEY CHECK(id=1), priv BLOB NOT NULL, pub TEXT NOT NULL);
  CREATE TABLE appearance(user_id INTEGER PRIMARY KEY REFERENCES users(id), theme TEXT NOT NULL, shape TEXT NOT NULL, accent TEXT NOT NULL, updated INTEGER NOT NULL);
  `,
  `
  CREATE TABLE bundles(device_id INTEGER PRIMARY KEY REFERENCES devices(id) ON DELETE CASCADE, identity_key TEXT NOT NULL, signing_key TEXT NOT NULL, spk_id INTEGER NOT NULL, spk_key TEXT NOT NULL, spk_sig TEXT NOT NULL, updated INTEGER NOT NULL);
  CREATE TABLE otks(id INTEGER PRIMARY KEY AUTOINCREMENT, device_id INTEGER NOT NULL REFERENCES devices(id) ON DELETE CASCADE, key_id INTEGER NOT NULL, key TEXT NOT NULL);
  CREATE INDEX otk_device ON otks(device_id,id);
  `,
];

const now = () => Date.now();

function toHex(b: Uint8Array): string {
  return Array.from(b, (x) => x.toString(16).padStart(2, "0")).join("");
}
function randomHex(n: number): string {
  return toHex(crypto.getRandomValues(new Uint8Array(n)));
}
export function hashToken(t: string): string {
  return new Bun.CryptoHasher("sha256").update(t).digest("hex");
}

const MSG_COLS = "m.id,m.chat_id,u.username,m.client_id,m.content,m.reply_to,m.created,m.edited,m.deleted";

type MsgRow = { id: number; chat_id: number; username: string; client_id: string; content: string; reply_to: number | null; created: number; edited: number | null; deleted: number };

function rowMsg(r: MsgRow): Message {
  return { id: r.id, chat_id: r.chat_id, author: r.username, client_id: r.client_id, content: r.deleted !== 0 ? "" : r.content, reply_to: r.reply_to, created: r.created, edited: r.edited, deleted: r.deleted !== 0 };
}

const ARGON = { algorithm: "argon2id", memoryCost: 19456, timeCost: 2 } as const;

export class Db {
  private c: Database;

  constructor(path: string) {
    this.c = new Database(path);
    this.c.exec("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON; PRAGMA cache_size=-2000;");
    this.c.exec("CREATE TABLE IF NOT EXISTS migrations(id INTEGER PRIMARY KEY, applied INTEGER NOT NULL)");
    const have = (this.c.query("SELECT COALESCE(max(id),0) AS v FROM migrations").get() as { v: number }).v;
    for (let i = have; i < MIGRATIONS.length; i++) {
      const sql = MIGRATIONS[i] as string;
      this.c.transaction(() => {
        this.c.exec(sql);
        this.c.query("INSERT INTO migrations(id,applied) VALUES(?,?)").run(i + 1, now());
      })();
    }
  }

  close(): void {
    this.c.close();
  }

  private get<T>(sql: string, ...p: (string | number | null)[]): T | null {
    return (this.c.query(sql).get(...p) as T | null) ?? null;
  }
  private all<T>(sql: string, ...p: (string | number | null)[]): T[] {
    return this.c.query(sql).all(...p) as T[];
  }
  private run(sql: string, ...p: (string | number | null | Uint8Array)[]): { changes: number; lastInsertRowid: number } {
    const r = this.c.query(sql).run(...p);
    return { changes: r.changes, lastInsertRowid: Number(r.lastInsertRowid) };
  }
  private tx<T>(f: () => T): T {
    return this.c.transaction(f)();
  }

  // ---- accounts and devices ----
  /** Registers the user and their note-to-self chat. */
  async register(username: string, password: string): Promise<void> {
    const n = normalizeUsername(username);
    if ("err" in n) throw new DbError("invalid", `username: ${n.err}`);
    if (!passwordOk(password)) throw new DbError("invalid", "password must be 8 to 128 bytes");
    const hash = await Bun.password.hash(password, ARGON);
    try {
      this.tx(() => {
        const uid = this.run("INSERT INTO users(username,pass,created) VALUES(?,?,?)", n.ok, hash, now()).lastInsertRowid;
        this.run("INSERT INTO chats(kind,a,b) VALUES('self',?,NULL)", uid);
      });
    } catch (e) {
      if (String(e).includes("UNIQUE")) throw new DbError("conflict", "username taken");
      throw e;
    }
  }

  /** Creates a device session for a user that just registered, without hashing the password a second time. */
  newSession(username: string, device?: string): string {
    const row = this.get<{ id: number }>("SELECT id FROM users WHERE username=?", username.toLowerCase());
    if (!row) throw new DbError("auth");
    return this.session(row.id, device);
  }

  private cleanDeviceName(name: string | undefined): string {
    const t = (name ?? "").trim();
    if (t === "") return "unknown device";
    if (Array.from(t).length > MAX_DEVICE_NAME || /\p{Cc}/u.test(t)) throw new DbError("invalid", `device name must be 1 to ${MAX_DEVICE_NAME} characters`);
    return t;
  }

  private session(uid: number, device?: string): string {
    const name = this.cleanDeviceName(device);
    const token = randomHex(32);
    this.run("INSERT INTO devices(token_hash,user_id,name,created,last_active) VALUES(?,?,?,?,?)", hashToken(token), uid, name, now(), now());
    return token;
  }

  async login(username: string, password: string, device?: string): Promise<string> {
    const row = this.get<{ id: number; pass: string }>("SELECT id,pass FROM users WHERE username=?", username.toLowerCase());
    if (!row) {
      // Burn a hash so unknown users and wrong passwords cost the same.
      await Bun.password.hash(password, ARGON);
      throw new DbError("auth");
    }
    const ok = await Bun.password.verify(password, row.pass).catch(() => false);
    if (!ok) throw new DbError("auth");
    return this.session(row.id, device);
  }

  userForToken(token: string): { id: number; username: string; device_id: number } | null {
    const u = this.get<{ id: number; username: string; device_id: number }>("SELECT u.id,u.username,d.id AS device_id FROM devices d JOIN users u ON u.id=d.user_id WHERE d.token_hash=?", hashToken(token));
    if (u) this.run("UPDATE devices SET last_active=? WHERE token_hash=?", now(), hashToken(token));
    return u;
  }

  deviceForToken(token: string): { id: number; user_id: number } | null {
    return this.get("SELECT id,user_id FROM devices WHERE token_hash=?", hashToken(token));
  }

  revoke(token: string): void {
    this.run("DELETE FROM devices WHERE token_hash=?", hashToken(token));
  }

  devices(uid: number, currentToken: string): DeviceInfo[] {
    const cur = hashToken(currentToken);
    return this.all<{ id: number; name: string; created: number; last_active: number; token_hash: string }>(
      "SELECT id,name,created,last_active,token_hash FROM devices WHERE user_id=? ORDER BY created,id", uid,
    ).map((d) => ({ id: d.id, name: d.name, created: d.created, last_active: d.last_active, current: d.token_hash === cur }));
  }

  /** Revokes one of the user's devices by id. */
  revokeDevice(uid: number, id: number): void {
    if (this.run("DELETE FROM devices WHERE id=? AND user_id=?", id, uid).changes === 0) throw new DbError("not_found");
  }

  /** Revokes every device except the current one. Returns how many. */
  revokeOtherDevices(uid: number, currentToken: string): number {
    return this.run("DELETE FROM devices WHERE user_id=? AND token_hash<>?", uid, hashToken(currentToken)).changes;
  }

  changePassword(uid: number, current: string, next: string): Promise<void> | void {
    if (!passwordOk(next)) throw new DbError("invalid", "password must be 8 to 128 bytes");
    const row = this.get<{ pass: string }>("SELECT pass FROM users WHERE id=?", uid)!;
    return (async () => {
      const ok = await Bun.password.verify(current, row.pass).catch(() => false);
      if (!ok) throw new DbError("auth", "current password is wrong");
      const hash = await Bun.password.hash(next, ARGON);
      this.run("UPDATE users SET pass=? WHERE id=?", hash, uid);
    })();
  }

  /** Deletes the account, its devices, chats, messages and settings. The typed username must match. */
  deleteAccount(uid: number, username: string): void {
    const actual = this.get<{ username: string }>("SELECT username FROM users WHERE id=?", uid)!.username;
    if (actual !== username.toLowerCase()) throw new DbError("invalid", "the username does not match");
    this.tx(() => {
      const chats = this.all<{ id: number }>("SELECT id FROM chats WHERE a=? OR b=?", uid, uid).map((r) => r.id);
      // DMs shared with someone: the other side keeps the chat but it no longer resolves to this user.
      // Messages authored by the user go with the account.
      this.run("DELETE FROM messages WHERE author_id=?", uid);
      for (const c of chats) {
        this.run("DELETE FROM reads WHERE chat_id=?", c);
        this.run("DELETE FROM chat_settings WHERE chat_id=?", c);
        this.run("DELETE FROM messages WHERE chat_id=?", c);
        this.run("DELETE FROM chats WHERE id=?", c);
      }
      this.run("DELETE FROM reads WHERE user_id=?", uid);
      this.run("DELETE FROM chat_settings WHERE user_id=?", uid);
      this.run("DELETE FROM blocks WHERE user_id=? OR blocked_id=?", uid, uid);
      this.run("DELETE FROM push_subs WHERE user_id=?", uid);
      this.run("DELETE FROM appearance WHERE user_id=?", uid);
      this.run("DELETE FROM user_settings WHERE user_id=?", uid);
      this.run("DELETE FROM devices WHERE user_id=?", uid);
      this.run("DELETE FROM users WHERE id=?", uid);
    });
  }

  // ---- appearance ----
  setAppearance(uid: number, theme: string, shape: string, accent: string): Appearance {
    if (!["system", "light", "dark", "amoled", "contrast"].includes(theme)) throw new DbError("invalid", "unknown theme");
    if (!["rounded", "sharp", "pill"].includes(shape)) throw new DbError("invalid", "unknown shape");
    if (!(accent === "" || /^#[0-9a-fA-F]{6}$/.test(accent))) throw new DbError("invalid", "accent must be empty or #rrggbb");
    const a = accent.toLowerCase();
    const updated = now();
    this.run(
      "INSERT INTO appearance(user_id,theme,shape,accent,updated) VALUES(?,?,?,?,?) ON CONFLICT(user_id) DO UPDATE SET theme=excluded.theme, shape=excluded.shape, accent=excluded.accent, updated=excluded.updated",
      uid, theme, shape, a, updated,
    );
    return { theme, shape, accent: a, updated };
  }

  appearance(uid: number): Appearance | null {
    return this.get("SELECT theme,shape,accent,updated FROM appearance WHERE user_id=?", uid);
  }

  // ---- user settings (synced across devices) ----
  userSettings(uid: number): UserSettings {
    const r = this.get<{ presence: number; read_receipts: number; typing: number }>("SELECT presence,read_receipts,typing FROM user_settings WHERE user_id=?", uid);
    return r ? { presence: r.presence !== 0, read_receipts: r.read_receipts !== 0, typing: r.typing !== 0 } : { presence: true, read_receipts: true, typing: true };
  }

  setUserSettings(uid: number, s: UserSettings): void {
    this.run(
      "INSERT INTO user_settings(user_id,presence,read_receipts,typing) VALUES(?,?,?,?) ON CONFLICT(user_id) DO UPDATE SET presence=excluded.presence, read_receipts=excluded.read_receipts, typing=excluded.typing",
      uid, s.presence ? 1 : 0, s.read_receipts ? 1 : 0, s.typing ? 1 : 0,
    );
  }

  // ---- blocking ----
  // ---- key bundles ----
  /** Stores a device's key bundle. A fresh upload rotates the identity and replaces all one-time prekeys. */
  putBundle(deviceId: number, b: { identityKey: string; signingKey: string; spkId: number; spkKey: string; spkSig: string; otks: { id: number; key: string }[] }): void {
    this.tx(() => {
      this.run(
        "INSERT INTO bundles(device_id,identity_key,signing_key,spk_id,spk_key,spk_sig,updated) VALUES(?,?,?,?,?,?,?) " +
          "ON CONFLICT(device_id) DO UPDATE SET identity_key=excluded.identity_key,signing_key=excluded.signing_key,spk_id=excluded.spk_id,spk_key=excluded.spk_key,spk_sig=excluded.spk_sig,updated=excluded.updated",
        deviceId, b.identityKey, b.signingKey, b.spkId, b.spkKey, b.spkSig, now(),
      );
      this.run("DELETE FROM otks WHERE device_id=?", deviceId);
      for (const k of b.otks) this.run("INSERT INTO otks(device_id,key_id,key) VALUES(?,?,?)", deviceId, k.id, k.key);
    });
  }

  /** Adds more one-time prekeys to a device, up to the stored cap. */
  addOtks(deviceId: number, keys: { id: number; key: string }[]): void {
    if (this.otkCount(deviceId) + keys.length > MAX_OTKS) throw new DbError("invalid", `too many one-time prekeys, the cap is ${MAX_OTKS}`);
    this.tx(() => {
      for (const k of keys) this.run("INSERT INTO otks(device_id,key_id,key) VALUES(?,?,?)", deviceId, k.id, k.key);
    });
  }

  /** One-time prekeys still sitting on the server for this device. */
  otkCount(deviceId: number): number {
    return this.get<{ n: number }>("SELECT count(*) AS n FROM otks WHERE device_id=?", deviceId)?.n ?? 0;
  }

  /** The public bundle of every device of `name` that published one. Claims and consumes one one-time prekey per device. */
  bundlesFor(requester: number, name: string): { device_id: number; device: string; identity_key: string; signing_key: string; signed_prekey: { id: number; key: string; signature: string }; one_time_prekey: { id: number; key: string } | null }[] {
    const o = this.uidOf(name);
    if (o === null) throw new DbError("not_found");
    if (o !== requester && this.blockedBetween(requester, o)) throw new DbError("forbidden", "blocked");
    return this.tx(() => {
      const rows = this.all<{ device_id: number; device: string; identity_key: string; signing_key: string; spk_id: number; spk_key: string; spk_sig: string }>(
        "SELECT d.id AS device_id, d.name AS device, b.identity_key, b.signing_key, b.spk_id, b.spk_key, b.spk_sig FROM bundles b JOIN devices d ON d.id=b.device_id WHERE d.user_id=? ORDER BY d.id", o);
      return rows.map((r) => {
        const otk = this.get<{ row: number; key_id: number; key: string }>("SELECT id AS row, key_id, key FROM otks WHERE device_id=? ORDER BY id LIMIT 1", r.device_id);
        if (otk) this.run("DELETE FROM otks WHERE id=?", otk.row);
        return {
          device_id: r.device_id,
          device: r.device,
          identity_key: r.identity_key,
          signing_key: r.signing_key,
          signed_prekey: { id: r.spk_id, key: r.spk_key, signature: r.spk_sig },
          one_time_prekey: otk ? { id: otk.key_id, key: otk.key } : null,
        };
      });
    });
  }

  block(uid: number, name: string): void {
    const t = this.uidOf(name);
    if (t === null) throw new DbError("not_found");
    if (t === uid) throw new DbError("invalid", "you cannot block yourself");
    this.run("INSERT OR IGNORE INTO blocks(user_id,blocked_id,created) VALUES(?,?,?)", uid, t, now());
  }

  unblock(uid: number, name: string): void {
    const t = this.uidOf(name);
    if (t === null) throw new DbError("not_found");
    this.run("DELETE FROM blocks WHERE user_id=? AND blocked_id=?", uid, t);
  }

  blockedNames(uid: number): string[] {
    return this.all<{ username: string }>("SELECT u.username FROM blocks b JOIN users u ON u.id=b.blocked_id WHERE b.user_id=? ORDER BY u.username", uid).map((r) => r.username);
  }

  /** True when `a` blocks `b` or the other way round. */
  blockedBetween(a: number, b: number): boolean {
    return this.get("SELECT 1 AS x FROM blocks WHERE (user_id=? AND blocked_id=?) OR (user_id=? AND blocked_id=?)", a, b, b, a) !== null;
  }

  // ---- push subscriptions ----
  addPush(uid: number, kind: string, endpoint: string, p256dh: string | null, auth: string | null): void {
    if (kind !== "unifiedpush" && kind !== "webpush") throw new DbError("invalid", "kind must be unifiedpush or webpush");
    if (utf8Len(endpoint) > 2048 || !(endpoint.startsWith("https://") || endpoint.startsWith("http://"))) throw new DbError("invalid", "endpoint must be an http or https URL under 2048 bytes");
    if (kind === "webpush" && (!p256dh || utf8Len(p256dh) > 256 || !auth || utf8Len(auth) > 128)) throw new DbError("invalid", "webpush needs p256dh and auth");
    const n = this.get<{ n: number }>("SELECT COUNT(*) AS n FROM push_subs WHERE user_id=? AND endpoint<>?", uid, endpoint)!.n;
    if (n >= MAX_PUSH_PER_USER) throw new DbError("conflict", "too many push endpoints");
    this.run(
      "INSERT INTO push_subs(user_id,kind,endpoint,p256dh,auth,created) VALUES(?,?,?,?,?,?) ON CONFLICT(endpoint) DO UPDATE SET user_id=excluded.user_id, kind=excluded.kind, p256dh=excluded.p256dh, auth=excluded.auth",
      uid, kind, endpoint, p256dh, auth, now(),
    );
  }

  removePush(uid: number, endpoint: string): void {
    this.run("DELETE FROM push_subs WHERE user_id=? AND endpoint=?", uid, endpoint);
  }

  pushTargets(uids: number[]): PushSub[] {
    return uids.flatMap((u) => this.all<PushSub>("SELECT user_id,kind,endpoint,p256dh,auth FROM push_subs WHERE user_id=?", u));
  }

  forgetPush(endpoint: string): void {
    this.run("DELETE FROM push_subs WHERE endpoint=?", endpoint);
  }

  // ---- people ----
  /** Usernames starting with `prefix` (case-insensitive), at most `limit`. Literal match, no wildcards. */
  searchUsers(prefix: string, limit: number): string[] {
    const p = prefix.trim().replace(/^@+/, "").toLowerCase();
    return this.all<{ username: string }>("SELECT username FROM users WHERE instr(username, ?1)=1 ORDER BY username LIMIT ?2", p, limit).map((r) => r.username);
  }

  uidOf(username: string): number | null {
    return this.get<{ id: number }>("SELECT id FROM users WHERE username=?", username.toLowerCase())?.id ?? null;
  }

  usernameOf(uid: number): string | null {
    return this.get<{ username: string }>("SELECT username FROM users WHERE id=?", uid)?.username ?? null;
  }

  // ---- chats ----
  /** Opens (or finds) the dm with `other`; pass your own name for the note to self. Returns [chat id, other user id]. */
  openChat(uid: number, other: string): [number, number] {
    const o = this.uidOf(other);
    if (o === null) throw new DbError("not_found");
    if (o !== uid && this.blockedBetween(uid, o)) throw new DbError("forbidden", "blocked");
    const a = Math.min(uid, o);
    const b = o === uid ? null : Math.max(uid, o);
    const existing = b === null
      ? this.get<{ id: number }>("SELECT id FROM chats WHERE kind='self' AND a=? AND b IS NULL", uid)
      : this.get<{ id: number }>("SELECT id FROM chats WHERE kind='dm' AND a=? AND b=?", a, b);
    if (existing) return [existing.id, o];
    return this.tx(() => {
      const id = b === null
        ? this.run("INSERT INTO chats(kind,a,b) VALUES('self',?,NULL)", uid).lastInsertRowid
        : this.run("INSERT INTO chats(kind,a,b) VALUES('dm',?,?)", a, b).lastInsertRowid;
      return [id, o] as [number, number];
    });
  }

  /** Both members of a chat (one for the note to self). */
  chatUsers(cid: number): number[] {
    const r = this.get<{ a: number; b: number | null }>("SELECT a,b FROM chats WHERE id=?", cid);
    if (!r) return [];
    return r.b === null ? [r.a] : [r.a, r.b];
  }

  canAccess(uid: number, cid: number): boolean {
    return this.get("SELECT 1 AS x FROM chats WHERE id=? AND (a=? OR b=?)", cid, uid, uid) !== null;
  }

  /** Everyone who shares a chat with `uid`. They are the audience for presence. */
  peers(uid: number): { id: number; username: string }[] {
    return this.all<{ id: number; username: string }>(
      "SELECT u.id,u.username FROM users u WHERE u.id<>?1 AND EXISTS(SELECT 1 FROM chats c WHERE (c.a=?1 AND c.b=u.id) OR (c.b=?1 AND c.a=u.id))",
      uid,
    );
  }

  state(uid: number): State {
    const username = this.usernameOf(uid);
    if (username === null) throw new DbError("internal", "no such user");
    const rows = this.all<{ id: number; kind: ChatKind; a: number; b: number | null; unread: number; last_id: number; pinned: number; muted: number; archived: number }>(
      `SELECT c.id AS id,c.kind AS kind,c.a AS a,c.b AS b,
        (SELECT count(*) FROM messages m WHERE m.chat_id=c.id AND m.deleted=0 AND m.author_id<>?1 AND m.id>COALESCE((SELECT last_id FROM reads r WHERE r.user_id=?1 AND r.chat_id=c.id),0)) AS unread,
        COALESCE((SELECT max(id) FROM messages m WHERE m.chat_id=c.id),0) AS last_id,
        COALESCE((SELECT pinned FROM chat_settings s WHERE s.user_id=?1 AND s.chat_id=c.id),0) AS pinned,
        COALESCE((SELECT muted FROM chat_settings s WHERE s.user_id=?1 AND s.chat_id=c.id),0) AS muted,
        COALESCE((SELECT archived FROM chat_settings s WHERE s.user_id=?1 AND s.chat_id=c.id),0) AS archived
      FROM chats c WHERE c.a=?1 OR c.b=?1 ORDER BY c.id`,
      uid,
    );
    const chats: ChatInfo[] = rows.map((r) => ({
      id: r.id,
      kind: r.kind,
      peer: r.kind === "self" ? username : (this.usernameOf(r.a === uid ? (r.b as number) : r.a) ?? "?"),
      unread: r.unread,
      last_id: r.last_id,
      pinned: r.pinned !== 0,
      muted: r.muted !== 0,
      archived: r.archived !== 0,
    }));
    // Note to self first, then pinned, then the rest.
    chats.sort((x, y) => Number(y.kind === "self") - Number(x.kind === "self") || Number(y.pinned) - Number(x.pinned) || y.last_id - x.last_id);
    return { username, chats };
  }

  /** Sets pin, mute or archive flags for one of the user's chats. */
  setChatFlag(uid: number, cid: number, flag: "pinned" | "muted" | "archived", on: boolean): void {
    if (!this.canAccess(uid, cid)) throw new DbError("forbidden");
    this.run(
      `INSERT INTO chat_settings(user_id,chat_id,${flag}) VALUES(?,?,?) ON CONFLICT(user_id,chat_id) DO UPDATE SET ${flag}=excluded.${flag}`,
      uid, cid, on ? 1 : 0,
    );
  }

  // ---- messages ----
  /** Idempotent on (author, client_id): a retry returns the stored message with `false`. */
  insertMessage(uid: number, cid: number, clientId: string, content: string, replyTo: number | null): [Message, boolean] {
    if (content.trim() === "" || utf8Len(content) > MESSAGE_MAX_BYTES) throw new DbError("invalid", `message must be 1 to ${MESSAGE_MAX_BYTES} bytes`);
    if (clientId === "" || utf8Len(clientId) > 64) throw new DbError("invalid", "bad client_id");
    if (!this.canAccess(uid, cid)) throw new DbError("forbidden");
    const others = this.chatUsers(cid).filter((u) => u !== uid);
    if (others.some((o) => this.blockedBetween(uid, o))) throw new DbError("forbidden", "blocked");
    if (replyTo !== null && this.get("SELECT 1 AS x FROM messages WHERE id=? AND chat_id=?", replyTo, cid) === null) throw new DbError("invalid", "reply target not in this chat");
    const n = this.run("INSERT OR IGNORE INTO messages(chat_id,author_id,client_id,content,reply_to,created) VALUES(?,?,?,?,?,?)", cid, uid, clientId, content, replyTo, now()).changes;
    const m = rowMsg(this.get<MsgRow>(`SELECT ${MSG_COLS} FROM messages m JOIN users u ON u.id=m.author_id WHERE m.author_id=? AND m.client_id=?`, uid, clientId)!);
    if (m.chat_id !== cid) throw new DbError("conflict", "client_id already used for another chat");
    return [m, n === 1];
  }

  private message(id: number): Message {
    const r = this.get<MsgRow>(`SELECT ${MSG_COLS} FROM messages m JOIN users u ON u.id=m.author_id WHERE m.id=?`, id);
    if (!r) throw new DbError("not_found");
    return rowMsg(r);
  }

  editMessage(uid: number, id: number, content: string): Message {
    if (content.trim() === "" || utf8Len(content) > MESSAGE_MAX_BYTES) throw new DbError("invalid", "bad message size");
    const m = this.message(id);
    const author = this.get<{ author_id: number }>("SELECT author_id FROM messages WHERE id=?", id)!.author_id;
    if (author !== uid || m.deleted) throw new DbError("forbidden");
    this.run("UPDATE messages SET content=?,edited=? WHERE id=?", content, now(), id);
    return this.message(id);
  }

  /** Authors delete their own messages. Returns the chat id. */
  deleteMessage(uid: number, id: number): number {
    const r = this.get<{ author_id: number; chat_id: number }>("SELECT author_id,chat_id FROM messages WHERE id=?", id);
    if (!r) throw new DbError("not_found");
    if (r.author_id !== uid) throw new DbError("forbidden");
    this.run("UPDATE messages SET deleted=1 WHERE id=?", id);
    return r.chat_id;
  }

  history(uid: number, cid: number, before: number | null, limit: number): Message[] {
    if (!this.canAccess(uid, cid)) throw new DbError("forbidden");
    const lim = Math.min(Math.max(limit, 1), 100);
    const rows = this.all<MsgRow>(`SELECT ${MSG_COLS} FROM messages m JOIN users u ON u.id=m.author_id WHERE m.chat_id=? AND m.id<? ORDER BY m.id DESC LIMIT ?`, cid, before ?? Number.MAX_SAFE_INTEGER, lim);
    return rows.map(rowMsg).reverse();
  }

  /** Messages with id > lastSeen in chats the user can see. `gap` when truncated. */
  since(uid: number, lastSeen: number): [Message[], boolean] {
    const rows = this.all<MsgRow>(
      `SELECT ${MSG_COLS} FROM messages m JOIN users u ON u.id=m.author_id JOIN chats c ON c.id=m.chat_id WHERE m.id>?1 AND (c.a=?2 OR c.b=?2) ORDER BY m.id LIMIT ?3`,
      lastSeen, uid, RESUME_LIMIT + 1,
    );
    const gap = rows.length > RESUME_LIMIT;
    return [rows.slice(0, RESUME_LIMIT).map(rowMsg), gap];
  }

  markRead(uid: number, cid: number, upto: number): void {
    if (!this.canAccess(uid, cid)) throw new DbError("forbidden");
    this.run("INSERT INTO reads VALUES(?1,?2,?3) ON CONFLICT(user_id,chat_id) DO UPDATE SET last_id=max(last_id,?3)", uid, cid, upto);
  }
}
