// SQLite storage (WAL, one file). Chats and note to self only: no servers,
// channels, roles, invites or webhooks. Versioned through the migrations
// table; new schemas append a migration, never edit an old one.
import { Database } from "bun:sqlite";
import { normalizeUsername, passwordOk, utf8Len } from "./core.ts";
import { MAX_ENVELOPE_BYTES } from "./protocol.ts";
import type { ChatInfo, ChatKind, DeviceInfo, State } from "./protocol.ts";

export type DbErrorKind = "invalid" | "conflict" | "not_found" | "forbidden" | "auth" | "internal";

export class DbError extends Error {
  constructor(public kind: DbErrorKind, message = "") {
    super(message || kind);
  }
}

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
  `
  CREATE TABLE mailbox(id INTEGER PRIMARY KEY AUTOINCREMENT, device_id INTEGER NOT NULL REFERENCES devices(id) ON DELETE CASCADE, chat_id INTEGER NOT NULL REFERENCES chats(id), sender_id INTEGER NOT NULL REFERENCES users(id), sender_device INTEGER NOT NULL, client_id TEXT NOT NULL, prekey INTEGER NOT NULL DEFAULT 0, body TEXT NOT NULL, created INTEGER NOT NULL, UNIQUE(device_id,sender_id,client_id));
  CREATE INDEX mbox_device ON mailbox(device_id,id);
  DROP TABLE messages;
  DROP TABLE reads;
  `,
  `
  CREATE TABLE chats_new(id INTEGER PRIMARY KEY, kind TEXT NOT NULL CHECK(kind IN ('self','dm','group')), a INTEGER NOT NULL REFERENCES users(id), b INTEGER REFERENCES users(id), name TEXT);
  INSERT INTO chats_new(id,kind,a,b) SELECT id,kind,a,b FROM chats;
  DROP TABLE chats;
  ALTER TABLE chats_new RENAME TO chats;
  CREATE UNIQUE INDEX chat_pair ON chats(kind,a,b) WHERE kind<>'group';
  CREATE TABLE group_members(chat_id INTEGER NOT NULL REFERENCES chats(id) ON DELETE CASCADE, user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, PRIMARY KEY(chat_id,user_id));
  CREATE INDEX group_user ON group_members(user_id);
  `,
  `
  CREATE TABLE recovery(user_id INTEGER PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE, verifier TEXT NOT NULL, created INTEGER NOT NULL);
  `,
  `
  ALTER TABLE chats ADD COLUMN last_activity INTEGER NOT NULL DEFAULT 0;
  `,
  // A revoked device keeps its row: the row is the only place a reason can live, and the person on that device
  // deserves to be told which of "recovered elsewhere" and "signed out from another device" happened to them.
  `
  ALTER TABLE devices ADD COLUMN revoked TEXT;
  `,
];

/** Small groups only: each message is sealed once per member device, so size is the cost. */
export const MAX_GROUP_MEMBERS = 8;
const MAX_GROUP_NAME = 40;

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

const ARGON = { algorithm: "argon2id", memoryCost: 19456, timeCost: 2 } as const;

export class Db {
  private c: Database;

  constructor(path: string) {
    this.c = new Database(path);
    this.c.exec("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON; PRAGMA cache_size=-2000;");
    this.c.exec("CREATE TABLE IF NOT EXISTS migrations(id INTEGER PRIMARY KEY, applied INTEGER NOT NULL)");
    const have = (this.c.query("SELECT COALESCE(max(id),0) AS v FROM migrations").get() as { v: number }).v;
    // SQLite cannot rebuild a table other tables point at while foreign keys are on, and the pragma is ignored inside a transaction.
    this.c.exec("PRAGMA foreign_keys=OFF");
    for (let i = have; i < MIGRATIONS.length; i++) {
      const sql = MIGRATIONS[i] as string;
      this.c.transaction(() => {
        this.c.exec(sql);
        this.c.query("INSERT INTO migrations(id,applied) VALUES(?,?)").run(i + 1, now());
      })();
    }
    this.c.exec("PRAGMA foreign_keys=ON");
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
  async register(username: string, password: string, recovery?: string): Promise<void> {
    const n = normalizeUsername(username);
    if ("err" in n) throw new DbError("invalid", `username: ${n.err}`);
    if (!passwordOk(password)) throw new DbError("invalid", "password must be 8 to 128 bytes");
    const rec = recovery === undefined ? null : await this.hashVerifier(recovery);
    const hash = await Bun.password.hash(password, ARGON);
    try {
      this.tx(() => {
        const uid = this.run("INSERT INTO users(username,pass,created) VALUES(?,?,?)", n.ok, hash, now()).lastInsertRowid;
        this.run("INSERT INTO chats(kind,a,b) VALUES('self',?,NULL)", uid);
        if (rec !== null) this.run("INSERT INTO recovery(user_id,verifier,created) VALUES(?,?,?)", uid, rec, now());
      });
    } catch (e) {
      if (String(e).includes("UNIQUE")) throw new DbError("conflict", "username taken");
      throw e;
    }
  }

  private async hashVerifier(v: string): Promise<string> {
    if (!/^[0-9a-f]{64}$/.test(v)) throw new DbError("invalid", "the recovery verifier must be 64 hex characters");
    return Bun.password.hash(v, ARGON);
  }

  /** True when the account has a recovery phrase on file. */
  hasRecovery(uid: number): boolean {
    return this.get("SELECT 1 AS x FROM recovery WHERE user_id=?", uid) !== null;
  }

  /** Sets or replaces the recovery verifier. The password must be right, so a stolen session cannot swap it. */
  async setRecovery(uid: number, password: string, verifier: string): Promise<void> {
    const row = this.get<{ pass: string }>("SELECT pass FROM users WHERE id=?", uid)!;
    const hash = await this.hashVerifier(verifier);
    if (!(await Bun.password.verify(password, row.pass).catch(() => false))) throw new DbError("auth", "current password is wrong");
    this.run("INSERT INTO recovery(user_id,verifier,created) VALUES(?,?,?) ON CONFLICT(user_id) DO UPDATE SET verifier=excluded.verifier, created=excluded.created", uid, hash, now());
  }

  /** Sets a new password for whoever holds the phrase and signs every other device out. Returns the new device's token. */
  async recover(username: string, verifier: string, password: string, device?: string): Promise<string> {
    if (!passwordOk(password)) throw new DbError("invalid", "password must be 8 to 128 bytes");
    // Recovery verifiers are SHA-256 hex strings. Reject malformed input before
    // handing attacker-controlled data to the expensive password verifier.
    if (!/^[0-9a-f]{64}$/.test(verifier)) throw new DbError("auth");
    const row = this.get<{ id: number; verifier: string | null }>("SELECT u.id, r.verifier FROM users u LEFT JOIN recovery r ON r.user_id=u.id WHERE u.username=?", username.toLowerCase());
    if (!row || row.verifier === null) {
      // Unknown users and accounts with no phrase cost the same as a wrong phrase.
      await Bun.password.hash(verifier, ARGON);
      throw new DbError("auth");
    }
    if (!(await Bun.password.verify(verifier, row.verifier).catch(() => false))) throw new DbError("auth");
    const hash = await Bun.password.hash(password, ARGON);
    const name = this.cleanDeviceName(device);
    return this.tx(() => {
      this.run("UPDATE users SET pass=? WHERE id=?", hash, row.id);
      this.run("UPDATE devices SET revoked='this device was signed out because the account was recovered on another device' WHERE user_id=? AND revoked IS NULL", row.id);
      return this.session(row.id, name);
    });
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
    // Keep the password hash work bounded even when the username does not
    // exist. The public login contract treats malformed passwords as auth
    // failures, so this does not disclose account state.
    if (!passwordOk(password)) throw new DbError("auth");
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
    const u = this.get<{ id: number; username: string; device_id: number }>("SELECT u.id,u.username,d.id AS device_id FROM devices d JOIN users u ON u.id=d.user_id WHERE d.token_hash=? AND d.revoked IS NULL", hashToken(token));
    if (u) this.run("UPDATE devices SET last_active=? WHERE token_hash=?", now(), hashToken(token));
    return u;
  }

  deviceForToken(token: string): { id: number; user_id: number } | null {
    return this.get("SELECT id,user_id FROM devices WHERE token_hash=? AND revoked IS NULL", hashToken(token));
  }

  /** Ends a session and keeps the row, so the device can be told why the next time it connects. */
  revoke(token: string, reason: string = "signed out on this device"): void {
    this.run("UPDATE devices SET revoked=? WHERE token_hash=? AND revoked IS NULL", reason, hashToken(token));
  }

  /** Why this token stopped working, for the refusal that names a cause. Null when there is nothing to say. */
  revokedReason(token: string): string | null {
    const row = this.get<{ revoked: string | null }>("SELECT revoked FROM devices WHERE token_hash=?", hashToken(token));
    return row?.revoked ?? null;
  }

  devices(uid: number, currentToken: string): DeviceInfo[] {
    const cur = hashToken(currentToken);
    return this.all<{ id: number; name: string; created: number; last_active: number; token_hash: string }>(
      "SELECT id,name,created,last_active,token_hash FROM devices WHERE user_id=? AND revoked IS NULL ORDER BY created,id", uid,
    ).map((d) => ({ id: d.id, name: d.name, created: d.created, last_active: d.last_active, current: d.token_hash === cur }));
  }

  /** Revokes one of the user's devices by id. */
  revokeDevice(uid: number, id: number): void {
    if (this.run("UPDATE devices SET revoked='this device was signed out from another device' WHERE id=? AND user_id=? AND revoked IS NULL", id, uid).changes === 0) throw new DbError("not_found");
  }

  /** Revokes every device except the current one. Returns how many. */
  revokeOtherDevices(uid: number, currentToken: string): number {
    return this.run("UPDATE devices SET revoked='this device was signed out from another device' WHERE user_id=? AND token_hash<>? AND revoked IS NULL", uid, hashToken(currentToken)).changes;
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
      // Groups the user owns go with the account; in other groups they just leave.
      const chats = this.all<{ id: number }>("SELECT id FROM chats WHERE a=? OR b=?", uid, uid).map((r) => r.id);
      this.run("DELETE FROM mailbox WHERE chat_id IN (SELECT id FROM chats WHERE a=?1 OR b=?1)", uid);
      this.run("DELETE FROM group_members WHERE user_id=?", uid);
      // Mail addressed to the user's devices and sent by them goes with the account; the devices row cascades the rest.
      this.run("DELETE FROM mailbox WHERE sender_id=?", uid);
      for (const c of chats) {
        this.run("DELETE FROM chat_settings WHERE chat_id=?", c);
        this.run("DELETE FROM chats WHERE id=?", c);
      }
      this.run("DELETE FROM chat_settings WHERE user_id=?", uid);
      this.run("DELETE FROM blocks WHERE user_id=? OR blocked_id=?", uid, uid);
      this.run("DELETE FROM push_subs WHERE user_id=?", uid);
      this.run("DELETE FROM appearance WHERE user_id=?", uid);
      this.run("DELETE FROM user_settings WHERE user_id=?", uid);
      this.run("DELETE FROM recovery WHERE user_id=?", uid);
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
  bundlesFor(requester: number, name: string, onlyDevice?: number): { device_id: number; device: string; identity_key: string; signing_key: string; signed_prekey: { id: number; key: string; signature: string }; one_time_prekey: { id: number; key: string } | null }[] {
    const o = this.uidOf(name);
    if (o === null) throw new DbError("not_found");
    if (o !== requester && this.blockedBetween(requester, o)) throw new DbError("forbidden", "blocked");
    return this.tx(() => {
      const rows = this.all<{ device_id: number; device: string; identity_key: string; signing_key: string; spk_id: number; spk_key: string; spk_sig: string }>(
        "SELECT d.id AS device_id, d.name AS device, b.identity_key, b.signing_key, b.spk_id, b.spk_key, b.spk_sig FROM bundles b JOIN devices d ON d.id=b.device_id WHERE d.user_id=? AND d.revoked IS NULL AND (? IS NULL OR d.id=?) ORDER BY d.id", o, onlyDevice ?? null, onlyDevice ?? null);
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

  /** Who a peer's devices are and which identity each holds, without claiming any one-time prekey. */
  deviceKeysFor(requester: number, name: string): { device_id: number; device: string; identity_key: string; signing_key: string }[] {
    const o = this.uidOf(name);
    if (o === null) throw new DbError("not_found");
    if (o !== requester && this.blockedBetween(requester, o)) throw new DbError("forbidden", "blocked");
    return this.all("SELECT d.id AS device_id, d.name AS device, b.identity_key, b.signing_key FROM bundles b JOIN devices d ON d.id=b.device_id WHERE d.user_id=? AND d.revoked IS NULL ORDER BY d.id", o);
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

  getVapid(): { priv: Uint8Array; pub: string } | null {
    return this.get<{ priv: Uint8Array; pub: string }>("SELECT priv, pub FROM push_vapid WHERE id=1");
  }

  setVapid(priv: Uint8Array, pub: string): void {
    this.run("INSERT OR IGNORE INTO push_vapid(id,priv,pub) VALUES(1,?,?)", priv, pub);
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
    const r = this.get<{ kind: ChatKind; a: number; b: number | null }>("SELECT kind,a,b FROM chats WHERE id=?", cid);
    if (!r) return [];
    if (r.kind === "group") return this.all<{ user_id: number }>("SELECT user_id FROM group_members WHERE chat_id=? ORDER BY user_id", cid).map((m) => m.user_id);
    return r.b === null ? [r.a] : [r.a, r.b];
  }

  canAccess(uid: number, cid: number): boolean {
    return this.get("SELECT 1 AS x FROM chats WHERE id=?1 AND (a=?2 OR b=?2 OR EXISTS(SELECT 1 FROM group_members g WHERE g.chat_id=?1 AND g.user_id=?2))", cid, uid) !== null;
  }

  /** Everyone who shares a chat with `uid`. They are the audience for presence. */
  peers(uid: number): { id: number; username: string }[] {
    return this.all<{ id: number; username: string }>(
      `SELECT u.id,u.username FROM users u WHERE u.id<>?1 AND (
        EXISTS(SELECT 1 FROM chats c WHERE (c.a=?1 AND c.b=u.id) OR (c.b=?1 AND c.a=u.id))
        OR EXISTS(SELECT 1 FROM group_members m JOIN group_members n ON n.chat_id=m.chat_id WHERE m.user_id=?1 AND n.user_id=u.id))`,
      uid,
    );
  }

  state(uid: number): State {
    const username = this.usernameOf(uid);
    if (username === null) throw new DbError("internal", "no such user");
    const rows = this.all<{ id: number; kind: ChatKind; a: number; b: number | null; name: string | null; pinned: number; muted: number; archived: number; last_activity: number }>(
      `SELECT c.id AS id,c.kind AS kind,c.a AS a,c.b AS b,c.name AS name,
        c.last_activity AS last_activity,
        COALESCE((SELECT pinned FROM chat_settings s WHERE s.user_id=?1 AND s.chat_id=c.id),0) AS pinned,
        COALESCE((SELECT muted FROM chat_settings s WHERE s.user_id=?1 AND s.chat_id=c.id),0) AS muted,
        COALESCE((SELECT archived FROM chat_settings s WHERE s.user_id=?1 AND s.chat_id=c.id),0) AS archived
      FROM chats c WHERE c.a=?1 OR c.b=?1 OR EXISTS(SELECT 1 FROM group_members g WHERE g.chat_id=c.id AND g.user_id=?1) ORDER BY c.id`,
      uid,
    );
    const chats: ChatInfo[] = rows.map((r) => {
      const info: ChatInfo = {
        id: r.id,
        kind: r.kind,
        peer: r.kind === "group" ? (r.name ?? "") : r.kind === "self" ? username : (this.usernameOf(r.a === uid ? (r.b as number) : r.a) ?? "?"),
        pinned: r.pinned !== 0,
        muted: r.muted !== 0,
        archived: r.archived !== 0,
      };
      if (r.last_activity) info.last_activity = r.last_activity;
      if (r.kind === "group") {
        info.owner = this.usernameOf(r.a) ?? "?";
        info.members = this.chatUsers(r.id).map((m) => this.usernameOf(m) ?? "?");
      }
      return info;
    });
    // Note to self first, then pinned, then the rest, newest chat first.
    chats.sort((x, y) => Number(y.kind === "self") - Number(x.kind === "self") || Number(y.pinned) - Number(x.pinned) || y.id - x.id);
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

  // ---- groups: the server knows who is in a group, never what is said ----
  /** Creates a group owned by `uid` with the named members (the owner is added). Returns the chat id and every member's user id. */
  createGroup(uid: number, name: string, members: string[]): { id: number; users: number[] } {
    const title = name.trim();
    if (title === "" || [...title].length > MAX_GROUP_NAME) throw new DbError("invalid", "bad group name");
    const users = new Set<number>([uid]);
    for (const m of members) users.add(this.groupCandidate(uid, m));
    if (users.size < 2) throw new DbError("invalid", "a group needs at least one other member");
    if (users.size > MAX_GROUP_MEMBERS) throw new DbError("invalid", `at most ${MAX_GROUP_MEMBERS} members`);
    return this.tx(() => {
      const id = this.run("INSERT INTO chats(kind,a,b,name) VALUES('group',?,NULL,?)", uid, title).lastInsertRowid;
      for (const u of users) this.run("INSERT INTO group_members(chat_id,user_id) VALUES(?,?)", id, u);
      return { id, users: [...users] };
    });
  }

  private groupCandidate(owner: number, name: string): number {
    const u = this.uidOf(name);
    if (u === null) throw new DbError("not_found", "no such user");
    if (u !== owner && this.blockedBetween(owner, u)) throw new DbError("forbidden", "blocked:" + name);
    return u;
  }

  private ownedGroup(uid: number, cid: number): void {
    const g = this.get<{ a: number }>("SELECT a FROM chats WHERE id=? AND kind='group'", cid);
    if (!g || !this.canAccess(uid, cid)) throw new DbError("not_found");
    if (g.a !== uid) throw new DbError("forbidden", "only the group owner can do that");
  }

  /** The owner adds a member. Returns every member's user id afterwards. */
  addGroupMember(uid: number, cid: number, username: string): number[] {
    this.ownedGroup(uid, cid);
    const u = this.groupCandidate(uid, username);
    const have = this.chatUsers(cid);
    if (have.includes(u)) throw new DbError("conflict", "already a member");
    if (have.length >= MAX_GROUP_MEMBERS) throw new DbError("invalid", `at most ${MAX_GROUP_MEMBERS} members`);
    this.run("INSERT INTO group_members(chat_id,user_id) VALUES(?,?)", cid, u);
    return [...have, u];
  }

  /** The owner removes a member, or a member leaves. Mail still waiting for the leaver in this group is dropped. Returns the users to tell, leaver included. */
  removeGroupMember(uid: number, cid: number, username: string): number[] {
    const target = this.uidOf(username);
    if (target === null || !this.canAccess(uid, cid)) throw new DbError("not_found");
    const g = this.get<{ a: number }>("SELECT a FROM chats WHERE id=? AND kind='group'", cid);
    if (!g) throw new DbError("not_found");
    if (target !== uid) this.ownedGroup(uid, cid);
    else if (g.a === uid) throw new DbError("forbidden", "the owner cannot leave; delete the account or remove the others first");
    const before = this.chatUsers(cid);
    if (!before.includes(target)) throw new DbError("not_found");
    this.tx(() => {
      this.run("DELETE FROM group_members WHERE chat_id=? AND user_id=?", cid, target);
      this.run("DELETE FROM mailbox WHERE chat_id=? AND device_id IN (SELECT id FROM devices WHERE user_id=?)", cid, target);
    });
    return before;
  }

  // ---- the mailbox: opaque ciphertext per device ----
  /** Stores one envelope per target device. Idempotent on (sender, client_id): a retry returns the stored ids with `fresh` false. */
  insertEnvelopes(uid: number, senderDevice: number, cid: number, clientId: string, envs: { device_id: number; prekey: boolean; body: string }[]): { id: number; device_id: number; uid: number; fresh: boolean }[] {
    if (clientId === "" || utf8Len(clientId) > 64) throw new DbError("invalid", "bad client_id");
    if (envs.length === 0) throw new DbError("invalid", "no envelopes");
    for (const e of envs) if (utf8Len(e.body) > MAX_ENVELOPE_BYTES) throw new DbError("invalid", "envelope too large");
    if (!this.canAccess(uid, cid)) throw new DbError("forbidden");
    const members = this.chatUsers(cid);
    // A dm is refused when blocked. In a group the blocked pair simply share it; nobody is cut off by one member's block.
    const isGroup = this.get("SELECT 1 AS x FROM chats WHERE id=? AND kind='group'", cid) !== null;
    if (!isGroup && members.some((o) => o !== uid && this.blockedBetween(uid, o))) throw new DbError("forbidden", "blocked");
    const seen = new Set<number>();
    const targets: { device_id: number; uid: number }[] = [];
    for (const e of envs) {
      if (seen.has(e.device_id)) throw new DbError("invalid", "duplicate device in one send");
      seen.add(e.device_id);
      const owner = this.get<{ user_id: number }>("SELECT user_id FROM devices WHERE id=? AND revoked IS NULL", e.device_id);
      if (!owner || !members.includes(owner.user_id)) throw new DbError("invalid", "device is not in this chat");
      targets.push({ device_id: e.device_id, uid: owner.user_id });
    }
    const at = now();
    return this.tx(() => {
      const existing = this.all<{ id: number; device_id: number }>("SELECT id,device_id FROM mailbox WHERE sender_id=? AND client_id=?", uid, clientId);
      if (existing.length > 0) {
        const same = existing.length === envs.length && existing.every((r) => seen.has(r.device_id));
        if (!same) throw new DbError("conflict", "client_id already used for a different set of devices");
        const owners = new Map(targets.map((t) => [t.device_id, t.uid]));
        return existing.map((r) => ({ id: r.id, device_id: r.device_id, uid: owners.get(r.device_id) ?? uid, fresh: false }));
      }
      const out = envs.map((e, i) => ({
        id: this.run(
          "INSERT INTO mailbox(device_id,chat_id,sender_id,sender_device,client_id,prekey,body,created) VALUES(?,?,?,?,?,?,?,?)",
          e.device_id, cid, uid, senderDevice, clientId, e.prekey ? 1 : 0, e.body, at,
        ).lastInsertRowid,
        device_id: e.device_id,
        uid: targets[i]!.uid,
        fresh: true,
      }));
      // The mailbox rows are deleted once a device has them, so the chat keeps its own copy of when it last moved.
      this.run("UPDATE chats SET last_activity=? WHERE id=?", at, cid);
      return out;
    });
  }

  /** One stored envelope by id, shaped for the wire. */
  envelope(id: number): { id: number; chat_id: number; sender: string; sender_device: number; client_id: string; prekey: boolean; body: string } | null {
    const r = this.get<{ id: number; chat_id: number; sender: string; sender_device: number; client_id: string; prekey: number; body: string }>(
      "SELECT m.id,m.chat_id,u.username AS sender,m.sender_device,m.client_id,m.prekey,m.body FROM mailbox m JOIN users u ON u.id=m.sender_id WHERE m.id=?", id);
    return r ? { id: r.id, chat_id: r.chat_id, sender: r.sender, sender_device: r.sender_device, client_id: r.client_id, prekey: r.prekey !== 0, body: r.body } : null;
  }

  /** Every envelope waiting for one device, oldest first. */
  mailboxFor(deviceId: number): { id: number; chat_id: number; sender: string; sender_device: number; client_id: string; prekey: boolean; body: string }[] {
    return this.all<{ id: number; chat_id: number; sender: string; sender_device: number; client_id: string; prekey: number; body: string }>(
      `SELECT m.id,m.chat_id,u.username AS sender,m.sender_device,m.client_id,m.prekey,m.body
       FROM mailbox m JOIN users u ON u.id=m.sender_id JOIN devices d ON d.id=m.device_id WHERE m.device_id=? AND d.revoked IS NULL ORDER BY m.id`, deviceId,
    ).map((r) => ({ id: r.id, chat_id: r.chat_id, sender: r.sender, sender_device: r.sender_device, client_id: r.client_id, prekey: r.prekey !== 0, body: r.body }));
  }

  /** Acknowledge delivered envelopes. A device can only ack its own mail. */
  ackMailbox(deviceId: number, ids: number[]): void {
    this.tx(() => {
      for (const id of ids) this.run("DELETE FROM mailbox WHERE id=? AND device_id=?", id, deviceId);
    });
  }

  /** Drop undelivered mail older than the TTL. Returns how many. */
  sweepMailbox(ttlMs: number): number {
    return this.run("DELETE FROM mailbox WHERE created<?", now() - ttlMs).changes;
  }
}
