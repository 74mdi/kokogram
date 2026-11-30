// SQLite storage (WAL, one file), the same schema as the Rust server, so a database file works with either one.
import { Database } from "bun:sqlite";
import { MESSAGE_MAX_BYTES, normalizeUsername, passwordOk, utf8Len } from "./core.ts";
import type { CategoryInfo, ChannelInfo, Message, Role, ServerIcon, ServerInfo, State } from "./protocol.ts";
import { validateIcon } from "./protocol.ts";

export type DbErrorKind = "invalid" | "conflict" | "not_found" | "forbidden" | "auth" | "internal";

export class DbError extends Error {
  constructor(public kind: DbErrorKind, message = "") {
    super(message || kind);
  }
}

export const RESUME_LIMIT = 500;
export const MAX_NAME = 48;
export const MAX_PUSH_PER_USER = 10;

export interface PushSub {
  user_id: number;
  kind: string;
  endpoint: string;
  p256dh: string | null;
  auth: string | null;
}

export interface MemberInfo {
  user_id: number;
  username: string;
  role: Role;
  account_created: number;
  joined: number;
  messages: number;
}

export interface Appearance {
  theme: string;
  shape: string;
  accent: string;
  updated: number;
}

const SCHEMA = `
CREATE TABLE IF NOT EXISTS users(id INTEGER PRIMARY KEY, username TEXT NOT NULL UNIQUE, pass TEXT NOT NULL, created INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS sessions(token_hash TEXT PRIMARY KEY, user_id INTEGER NOT NULL REFERENCES users(id), created INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS servers(id INTEGER PRIMARY KEY, name TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS members(server_id INTEGER NOT NULL REFERENCES servers(id), user_id INTEGER NOT NULL REFERENCES users(id), role INTEGER NOT NULL, PRIMARY KEY(server_id,user_id));
CREATE TABLE IF NOT EXISTS channels(id INTEGER PRIMARY KEY, server_id INTEGER REFERENCES servers(id), name TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS categories(id INTEGER PRIMARY KEY, server_id INTEGER NOT NULL REFERENCES servers(id), name TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS dm_members(channel_id INTEGER NOT NULL REFERENCES channels(id), user_id INTEGER NOT NULL REFERENCES users(id), PRIMARY KEY(channel_id,user_id));
CREATE TABLE IF NOT EXISTS messages(id INTEGER PRIMARY KEY AUTOINCREMENT, channel_id INTEGER NOT NULL REFERENCES channels(id), author_id INTEGER NOT NULL REFERENCES users(id), client_id TEXT NOT NULL, content TEXT NOT NULL, reply_to INTEGER, created INTEGER NOT NULL, edited INTEGER, deleted INTEGER NOT NULL DEFAULT 0, UNIQUE(author_id,client_id));
CREATE INDEX IF NOT EXISTS msg_chan ON messages(channel_id,id);
CREATE TABLE IF NOT EXISTS invites(code TEXT PRIMARY KEY, server_id INTEGER NOT NULL REFERENCES servers(id), created_by INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS push_subs(id INTEGER PRIMARY KEY, user_id INTEGER NOT NULL REFERENCES users(id), kind TEXT NOT NULL, endpoint TEXT NOT NULL UNIQUE, p256dh TEXT, auth TEXT, created INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS push_user ON push_subs(user_id);
CREATE TABLE IF NOT EXISTS push_vapid(id INTEGER PRIMARY KEY CHECK(id=1), priv BLOB NOT NULL, pub TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS appearance(user_id INTEGER PRIMARY KEY REFERENCES users(id), theme TEXT NOT NULL, shape TEXT NOT NULL, accent TEXT NOT NULL, updated INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS webhooks(id INTEGER PRIMARY KEY, channel_id INTEGER NOT NULL REFERENCES channels(id), user_id INTEGER NOT NULL REFERENCES users(id), token_hash TEXT NOT NULL, created_by INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS reads(user_id INTEGER NOT NULL, channel_id INTEGER NOT NULL, last_id INTEGER NOT NULL, PRIMARY KEY(user_id,channel_id));
`;

const now = () => Date.now();
const ROLE_I: Record<Role, number> = { Owner: 0, Admin: 1, Member: 2 };
const roleFrom = (i: number): Role => (i === 0 ? "Owner" : i === 1 ? "Admin" : "Member");

function toHex(b: Uint8Array): string {
  return Array.from(b, (x) => x.toString(16).padStart(2, "0")).join("");
}
function randomHex(n: number): string {
  return toHex(crypto.getRandomValues(new Uint8Array(n)));
}
export function hashToken(t: string): string {
  return new Bun.CryptoHasher("sha256").update(t).digest("hex");
}

/** Same bounds as the Rust server: 1 to 48 characters after trimming, no control characters. */
function cleanName(n: string): string {
  const t = n.trim();
  if (t === "" || Array.from(t).length > MAX_NAME || /\p{Cc}/u.test(t)) throw new DbError("invalid", `name must be 1 to ${MAX_NAME} characters`);
  return t;
}

const MSG_COLS = "m.id,m.channel_id,u.username,m.client_id,m.content,m.reply_to,m.created,m.edited,m.deleted";

type MsgRow = { id: number; channel_id: number; username: string; client_id: string; content: string; reply_to: number | null; created: number; edited: number | null; deleted: number };

function rowMsg(r: MsgRow): Message {
  return { id: r.id, channel_id: r.channel_id, author: r.username, client_id: r.client_id, content: r.deleted !== 0 ? "" : r.content, reply_to: r.reply_to, created: r.created, edited: r.edited, deleted: r.deleted !== 0 };
}

// Argon2id with the Rust crate's default cost, so hashes made by either server verify on the other.
const ARGON = { algorithm: "argon2id", memoryCost: 19456, timeCost: 2 } as const;

export class Db {
  private c: Database;

  constructor(path: string) {
    this.c = new Database(path);
    this.c.exec("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON; PRAGMA cache_size=-2000;");
    this.c.exec(SCHEMA);
    const has = (table: string, col: string) => this.c.query(`SELECT 1 FROM pragma_table_info('${table}') WHERE name=?`).get(col) !== null;
    if (!has("members", "joined")) this.c.exec("ALTER TABLE members ADD COLUMN joined INTEGER");
    for (const col of ["icon_letter", "icon_font", "icon_fg", "icon_bg"]) if (!has("servers", col)) this.c.exec(`ALTER TABLE servers ADD COLUMN ${col} TEXT`);
    if (!has("channels", "category_id")) this.c.exec("ALTER TABLE channels ADD COLUMN category_id INTEGER");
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

  // ---- accounts ----
  async register(username: string, password: string): Promise<void> {
    const n = normalizeUsername(username);
    if ("err" in n) throw new DbError("invalid", `username: ${n.err}`);
    if (!passwordOk(password)) throw new DbError("invalid", "password must be 8 to 128 bytes");
    const hash = await Bun.password.hash(password, ARGON);
    try {
      this.run("INSERT INTO users(username,pass,created) VALUES(?,?,?)", n.ok, hash, now());
    } catch (e) {
      if (String(e).includes("UNIQUE")) throw new DbError("conflict", "username taken");
      throw e;
    }
  }

  /** Creates a session for a user that just registered, without hashing the password a second time. */
  newSession(username: string): string {
    const row = this.get<{ id: number }>("SELECT id FROM users WHERE username=?", username.toLowerCase());
    if (!row) throw new DbError("auth");
    return this.session(row.id);
  }

  private session(uid: number): string {
    const token = randomHex(32);
    this.run("INSERT INTO sessions(token_hash,user_id,created) VALUES(?,?,?)", hashToken(token), uid, now());
    return token;
  }

  async login(username: string, password: string): Promise<string> {
    const row = this.get<{ id: number; pass: string }>("SELECT id,pass FROM users WHERE username=?", username.toLowerCase());
    if (!row) {
      // Burn a hash so unknown users and wrong passwords cost the same.
      await Bun.password.hash(password, ARGON);
      throw new DbError("auth");
    }
    let ok = false;
    try {
      // Webhook bot accounts store a marker that is not a hash, so verify throws and nobody can sign in as them.
      ok = await Bun.password.verify(password, row.pass);
    } catch {
      ok = false;
    }
    if (!ok) throw new DbError("auth");
    return this.session(row.id);
  }

  userForToken(token: string): { id: number; username: string } | null {
    return this.get("SELECT u.id,u.username FROM sessions s JOIN users u ON u.id=s.user_id WHERE s.token_hash=?", hashToken(token));
  }

  revoke(token: string): void {
    this.run("DELETE FROM sessions WHERE token_hash=?", hashToken(token));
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
  memberInfo(caller: number, sid: number, name: string): MemberInfo {
    this.roleOf(caller, sid);
    const row = this.get<{ id: number; role: number; created: number; joined: number | null }>(
      "SELECT u.id, m.role, u.created, m.joined FROM users u JOIN members m ON m.user_id=u.id AND m.server_id=? WHERE u.username=?",
      sid, name.toLowerCase(),
    );
    if (!row) throw new DbError("not_found");
    const messages = this.get<{ n: number }>("SELECT count(*) AS n FROM messages m JOIN channels ch ON ch.id=m.channel_id WHERE ch.server_id=? AND m.author_id=? AND m.deleted=0", sid, row.id)!.n;
    return { user_id: row.id, username: name.toLowerCase(), role: roleFrom(row.role), account_created: row.created, joined: row.joined ?? row.created, messages };
  }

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

  // ---- servers, channels, roles ----
  private roleOf(uid: number, sid: number): Role {
    const r = this.get<{ role: number }>("SELECT role FROM members WHERE server_id=? AND user_id=?", sid, uid);
    if (!r) throw new DbError("forbidden");
    return roleFrom(r.role);
  }

  private tx<T>(f: () => T): T {
    return this.c.transaction(f)();
  }

  createServer(uid: number, name: string): number {
    const n = cleanName(name);
    return this.tx(() => {
      const sid = this.run("INSERT INTO servers(name) VALUES(?)", n).lastInsertRowid;
      this.run("INSERT INTO members(server_id,user_id,role,joined) VALUES(?,?,0,?)", sid, uid, now());
      this.run("INSERT INTO channels(server_id,name) VALUES(?,'general')", sid);
      return sid;
    });
  }

  createChannel(uid: number, sid: number, name: string): number {
    const n = cleanName(name).toLowerCase().replaceAll(" ", "-");
    if (this.roleOf(uid, sid) === "Member") throw new DbError("forbidden");
    const count = this.get<{ n: number }>("SELECT count(*) AS n FROM channels WHERE server_id=?", sid)!.n;
    if (count >= 50) throw new DbError("invalid", "channel limit reached (50)");
    return this.run("INSERT INTO channels(server_id,name) VALUES(?,?)", sid, n).lastInsertRowid;
  }

  /** Rename a server and/or set its icon (`null` clears it, `undefined` leaves it). Admins and owners only. */
  updateServer(uid: number, sid: number, name: string | undefined, icon: ServerIcon | null | undefined): void {
    const n = name === undefined ? undefined : cleanName(name);
    if (icon) {
      const e = validateIcon(icon);
      if (e) throw new DbError("invalid", e);
    }
    if (this.roleOf(uid, sid) === "Member") throw new DbError("forbidden");
    if (n !== undefined) this.run("UPDATE servers SET name=? WHERE id=?", n, sid);
    if (icon) this.run("UPDATE servers SET icon_letter=?,icon_font=?,icon_fg=?,icon_bg=? WHERE id=?", icon.letter, icon.font, icon.fg, icon.bg, sid);
    else if (icon === null) this.run("UPDATE servers SET icon_letter=NULL,icon_font=NULL,icon_fg=NULL,icon_bg=NULL WHERE id=?", sid);
  }

  createInvite(uid: number, sid: number): string {
    this.roleOf(uid, sid);
    const code = randomHex(6);
    this.run("INSERT INTO invites VALUES(?,?,?)", code, sid, uid);
    return code;
  }

  join(uid: number, code: string): number {
    const r = this.get<{ server_id: number }>("SELECT server_id FROM invites WHERE code=?", code);
    if (!r) throw new DbError("not_found");
    this.run("INSERT OR IGNORE INTO members(server_id,user_id,role,joined) VALUES(?,?,2,?)", r.server_id, uid, now());
    return r.server_id;
  }

  leave(uid: number, sid: number): void {
    if (this.roleOf(uid, sid) === "Owner") throw new DbError("invalid", "the owner cannot leave");
    this.run("DELETE FROM members WHERE server_id=? AND user_id=?", sid, uid);
  }

  /** Owner only, and `name` must match the server's name. Returns the former members. */
  deleteServer(uid: number, sid: number, name: string): number[] {
    if (this.roleOf(uid, sid) !== "Owner") throw new DbError("forbidden");
    const actual = this.get<{ name: string }>("SELECT name FROM servers WHERE id=?", sid)!.name;
    if (actual !== name) throw new DbError("invalid", "the name does not match");
    const members = this.serverMembers(sid);
    this.tx(() => {
      const chans = "SELECT id FROM channels WHERE server_id=?";
      this.run(`DELETE FROM reads WHERE channel_id IN (${chans})`, sid);
      this.run(`DELETE FROM webhooks WHERE channel_id IN (${chans})`, sid);
      this.run(`DELETE FROM messages WHERE channel_id IN (${chans})`, sid);
      for (const t of ["channels", "categories", "invites", "members"]) this.run(`DELETE FROM ${t} WHERE server_id=?`, sid);
      this.run("DELETE FROM servers WHERE id=?", sid);
    });
    return members;
  }

  /** Only the owner sets admin or member. */
  setRole(uid: number, sid: number, target: string, role: Role): void {
    if (this.roleOf(uid, sid) !== "Owner" || role === "Owner") throw new DbError("forbidden");
    const t = this.uidOf(target);
    if (t === null) throw new DbError("not_found");
    const n = this.run("UPDATE members SET role=? WHERE server_id=? AND user_id=? AND role<>0", ROLE_I[role], sid, t).changes;
    if (n === 0) throw new DbError("not_found");
  }

  kick(uid: number, sid: number, target: string): void {
    const mine = this.roleOf(uid, sid);
    const t = this.uidOf(target);
    if (t === null) throw new DbError("not_found");
    let theirs: Role;
    try {
      theirs = this.roleOf(t, sid);
    } catch {
      throw new DbError("not_found");
    }
    if (mine === "Member" || ROLE_I[theirs] <= ROLE_I[mine]) throw new DbError("forbidden");
    this.run("DELETE FROM members WHERE server_id=? AND user_id=?", sid, t);
  }

  serverMembers(sid: number): number[] {
    return this.all<{ user_id: number }>("SELECT user_id FROM members WHERE server_id=?", sid).map((r) => r.user_id);
  }

  /** Returns [channel id, the other user's id]. A DM with yourself is a notes-to-self channel. */
  openDm(uid: number, other: string): [number, number] {
    const o = this.uidOf(other);
    if (o === null) throw new DbError("not_found");
    const existing =
      o === uid
        ? this.get<{ channel_id: number }>("SELECT a.channel_id FROM dm_members a WHERE a.user_id=?1 AND (SELECT COUNT(*) FROM dm_members z WHERE z.channel_id=a.channel_id)=1", uid)
        : this.get<{ channel_id: number }>("SELECT a.channel_id FROM dm_members a JOIN dm_members b ON a.channel_id=b.channel_id WHERE a.user_id=? AND b.user_id=?", uid, o);
    if (existing) return [existing.channel_id, o];
    return this.tx(() => {
      const id = this.run("INSERT INTO channels(server_id,name) VALUES(NULL,'dm')").lastInsertRowid;
      this.run("INSERT INTO dm_members VALUES(?,?)", id, uid);
      if (o !== uid) this.run("INSERT INTO dm_members VALUES(?,?)", id, o);
      return [id, o] as [number, number];
    });
  }

  /** Users who can see a channel. */
  channelUsers(cid: number): number[] {
    const ch = this.get<{ server_id: number | null }>("SELECT server_id FROM channels WHERE id=?", cid);
    if (!ch) return [];
    const rows = ch.server_id !== null
      ? this.all<{ user_id: number }>("SELECT user_id FROM members WHERE server_id=?", ch.server_id)
      : this.all<{ user_id: number }>("SELECT user_id FROM dm_members WHERE channel_id=?", cid);
    return rows.map((r) => r.user_id);
  }

  /** Everyone who shares a server or a DM with `uid`. They are the audience for presence. */
  peers(uid: number): { id: number; username: string }[] {
    return this.all<{ id: number; username: string }>(
      "SELECT u.id, u.username FROM users u WHERE u.id<>?1 AND (EXISTS(SELECT 1 FROM members a JOIN members b ON a.server_id=b.server_id WHERE a.user_id=?1 AND b.user_id=u.id) OR EXISTS(SELECT 1 FROM dm_members a JOIN dm_members b ON a.channel_id=b.channel_id WHERE a.user_id=?1 AND b.user_id=u.id))",
      uid,
    );
  }

  canAccess(uid: number, cid: number): boolean {
    return this.get(
      "SELECT 1 AS x FROM channels ch WHERE ch.id=?1 AND ((ch.server_id IS NOT NULL AND EXISTS(SELECT 1 FROM members m WHERE m.server_id=ch.server_id AND m.user_id=?2)) OR (ch.server_id IS NULL AND EXISTS(SELECT 1 FROM dm_members d WHERE d.channel_id=ch.id AND d.user_id=?2)))",
      cid, uid,
    ) !== null;
  }

  state(uid: number): State {
    const username = this.get<{ username: string }>("SELECT username FROM users WHERE id=?", uid)?.username;
    if (username === undefined) throw new DbError("internal", "no such user");
    const base = "SELECT ch.id AS id,ch.server_id AS server_id,ch.name AS name,(SELECT count(*) FROM messages m WHERE m.channel_id=ch.id AND m.deleted=0 AND m.author_id<>?2 AND m.id>COALESCE((SELECT last_id FROM reads r WHERE r.user_id=?2 AND r.channel_id=ch.id),0)) AS unread,COALESCE((SELECT max(id) FROM messages m WHERE m.channel_id=ch.id),0) AS last_id,ch.category_id AS category FROM channels ch";
    const chan = (q: string, key: number): ChannelInfo[] => this.all<ChannelInfo>(q, key, uid);
    const servers: ServerInfo[] = [];
    const rows = this.all<{ id: number; name: string; role: number }>("SELECT s.id AS id,s.name AS name,m.role AS role FROM servers s JOIN members m ON m.server_id=s.id WHERE m.user_id=? ORDER BY s.id", uid);
    for (const { id: sid, name, role } of rows) {
      const channels = chan(`${base} WHERE ch.server_id=?1 ORDER BY ch.id`, sid);
      const members = this.all<{ username: string; role: number }>("SELECT u.username AS username,m.role AS role FROM members m JOIN users u ON u.id=m.user_id WHERE m.server_id=? ORDER BY m.role,u.username", sid).map((r): [string, Role] => [r.username, roleFrom(r.role)]);
      const ic = this.get<{ icon_letter: string | null; icon_font: string | null; icon_fg: string | null; icon_bg: string | null }>("SELECT icon_letter,icon_font,icon_fg,icon_bg FROM servers WHERE id=?", sid)!;
      const icon = ic.icon_letter !== null && ic.icon_font !== null && ic.icon_fg !== null && ic.icon_bg !== null ? { letter: ic.icon_letter, font: ic.icon_font, fg: ic.icon_fg, bg: ic.icon_bg } : null;
      const categories = this.all<CategoryInfo>("SELECT id,name FROM categories WHERE server_id=? ORDER BY id", sid);
      servers.push({ id: sid, name, role: roleFrom(role), channels, members, icon, categories });
    }
    const dms = chan(`${base} JOIN dm_members d ON d.channel_id=ch.id AND d.user_id=?1 WHERE ?2=?2 ORDER BY ch.id`, uid);
    for (const d of dms) d.name = this.get<{ username: string }>("SELECT u.username AS username FROM dm_members x JOIN users u ON u.id=x.user_id WHERE x.channel_id=? AND x.user_id<>?", d.id, uid)?.username ?? username;
    return { username, servers, dms };
  }

  // ---- webhooks ----
  /** Returns [id, secret]. The bot joins the server as a plain member. */
  createWebhook(uid: number, cid: number, name: string): [number, string] {
    const bot = normalizeUsername(name);
    if ("err" in bot) throw new DbError("invalid", `webhook name: ${bot.err}`);
    const sid = this.channelAdmin(uid, cid);
    const secret = randomHex(24);
    return this.tx(() => {
      let botId: number;
      try {
        botId = this.run("INSERT INTO users(username,pass,created) VALUES(?,'!',?)", bot.ok, now()).lastInsertRowid;
      } catch (e) {
        if (String(e).includes("UNIQUE")) throw new DbError("conflict", "name taken");
        throw e;
      }
      this.run("INSERT INTO members(server_id,user_id,role,joined) VALUES(?,?,2,?)", sid, botId, now());
      const id = this.run("INSERT INTO webhooks(channel_id,user_id,token_hash,created_by) VALUES(?,?,?,?)", cid, botId, hashToken(secret), uid).lastInsertRowid;
      return [id, secret] as [number, string];
    });
  }

  /** [bot user, channel], or not_found when the id or secret is wrong. */
  webhookTarget(id: number, secret: string): [number, number] {
    const r = this.get<{ user_id: number; channel_id: number; token_hash: string }>("SELECT user_id,channel_id,token_hash FROM webhooks WHERE id=?", id);
    if (!r || r.token_hash !== hashToken(secret)) throw new DbError("not_found");
    return [r.user_id, r.channel_id];
  }

  deleteWebhook(uid: number, id: number): void {
    const r = this.get<{ channel_id: number }>("SELECT channel_id FROM webhooks WHERE id=?", id);
    if (!r) throw new DbError("not_found");
    this.channelAdmin(uid, r.channel_id);
    this.run("DELETE FROM webhooks WHERE id=?", id);
  }

  // ---- messages ----
  /** Idempotent on (author, client_id): a retry returns the stored message with `false`. */
  insertMessage(uid: number, cid: number, clientId: string, content: string, replyTo: number | null): [Message, boolean] {
    if (content.trim() === "" || utf8Len(content) > MESSAGE_MAX_BYTES) throw new DbError("invalid", `message must be 1 to ${MESSAGE_MAX_BYTES} bytes`);
    if (clientId === "" || utf8Len(clientId) > 64) throw new DbError("invalid", "bad client_id");
    if (!this.canAccess(uid, cid)) throw new DbError("forbidden");
    if (replyTo !== null && this.get("SELECT 1 AS x FROM messages WHERE id=? AND channel_id=?", replyTo, cid) === null) throw new DbError("invalid", "reply target not in this channel");
    const n = this.run("INSERT OR IGNORE INTO messages(channel_id,author_id,client_id,content,reply_to,created) VALUES(?,?,?,?,?,?)", cid, uid, clientId, content, replyTo, now()).changes;
    const m = rowMsg(this.get<MsgRow>(`SELECT ${MSG_COLS} FROM messages m JOIN users u ON u.id=m.author_id WHERE m.author_id=? AND m.client_id=?`, uid, clientId)!);
    if (m.channel_id !== cid) throw new DbError("conflict", "client_id already used for another channel");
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

  /** Authors delete their own; server owners and admins delete any message in their server. Returns the channel id. */
  deleteMessage(uid: number, id: number): number {
    const r = this.get<{ author_id: number; channel_id: number }>("SELECT author_id,channel_id FROM messages WHERE id=?", id);
    if (!r) throw new DbError("not_found");
    if (r.author_id !== uid) {
      const sid = this.get<{ server_id: number | null }>("SELECT server_id FROM channels WHERE id=?", r.channel_id)!.server_id;
      let ok = false;
      if (sid !== null) {
        try {
          ok = this.roleOf(uid, sid) !== "Member";
        } catch {
          ok = false;
        }
      }
      if (!ok) throw new DbError("forbidden");
    }
    this.run("UPDATE messages SET deleted=1 WHERE id=?", id);
    return r.channel_id;
  }

  history(uid: number, cid: number, before: number | null, limit: number): Message[] {
    if (!this.canAccess(uid, cid)) throw new DbError("forbidden");
    const lim = Math.min(Math.max(limit, 1), 100);
    const rows = this.all<MsgRow>(`SELECT ${MSG_COLS} FROM messages m JOIN users u ON u.id=m.author_id WHERE m.channel_id=? AND m.id<? ORDER BY m.id DESC LIMIT ?`, cid, before ?? Number.MAX_SAFE_INTEGER, lim);
    return rows.map(rowMsg).reverse();
  }

  /** Messages with id > lastSeen in channels the user can see. `gap` when truncated. */
  since(uid: number, lastSeen: number): [Message[], boolean] {
    const rows = this.all<MsgRow>(
      `SELECT ${MSG_COLS} FROM messages m JOIN users u ON u.id=m.author_id JOIN channels ch ON ch.id=m.channel_id WHERE m.id>?1 AND ((ch.server_id IS NOT NULL AND EXISTS(SELECT 1 FROM members mb WHERE mb.server_id=ch.server_id AND mb.user_id=?2)) OR (ch.server_id IS NULL AND EXISTS(SELECT 1 FROM dm_members d WHERE d.channel_id=ch.id AND d.user_id=?2))) ORDER BY m.id LIMIT ?3`,
      lastSeen, uid, RESUME_LIMIT + 1,
    );
    const gap = rows.length > RESUME_LIMIT;
    return [rows.slice(0, RESUME_LIMIT).map(rowMsg), gap];
  }

  markRead(uid: number, cid: number, upto: number): void {
    if (!this.canAccess(uid, cid)) throw new DbError("forbidden");
    this.run("INSERT INTO reads VALUES(?1,?2,?3) ON CONFLICT(user_id,channel_id) DO UPDATE SET last_id=max(last_id,?3)", uid, cid, upto);
  }

  private channelAdmin(uid: number, cid: number): number {
    const ch = this.get<{ server_id: number | null }>("SELECT server_id FROM channels WHERE id=?", cid);
    if (!ch || ch.server_id === null) throw new DbError("not_found");
    if (this.roleOf(uid, ch.server_id) === "Member") throw new DbError("forbidden");
    return ch.server_id;
  }

  renameChannel(uid: number, cid: number, name: string): number {
    const n = cleanName(name).toLowerCase().replaceAll(" ", "-");
    const sid = this.channelAdmin(uid, cid);
    this.run("UPDATE channels SET name=? WHERE id=?", n, cid);
    return sid;
  }

  /** A server keeps at least one channel. */
  deleteChannel(uid: number, cid: number): number {
    const sid = this.channelAdmin(uid, cid);
    const n = this.get<{ n: number }>("SELECT count(*) AS n FROM channels WHERE server_id=?", sid)!.n;
    if (n <= 1) throw new DbError("invalid", "a server needs at least one channel");
    this.tx(() => {
      this.run("DELETE FROM reads WHERE channel_id=?", cid);
      this.run("DELETE FROM messages WHERE channel_id=?", cid);
      this.run("DELETE FROM channels WHERE id=?", cid);
    });
    return sid;
  }

  // ---- categories ----
  private categoryAdmin(uid: number, cat: number): number {
    const r = this.get<{ server_id: number }>("SELECT server_id FROM categories WHERE id=?", cat);
    if (!r) throw new DbError("not_found");
    if (this.roleOf(uid, r.server_id) === "Member") throw new DbError("forbidden");
    return r.server_id;
  }

  createCategory(uid: number, sid: number, name: string): number {
    const n = cleanName(name);
    if (this.roleOf(uid, sid) === "Member") throw new DbError("forbidden");
    const count = this.get<{ n: number }>("SELECT count(*) AS n FROM categories WHERE server_id=?", sid)!.n;
    if (count >= 20) throw new DbError("invalid", "category limit reached (20)");
    return this.run("INSERT INTO categories(server_id,name) VALUES(?,?)", sid, n).lastInsertRowid;
  }

  renameCategory(uid: number, cat: number, name: string): number {
    const n = cleanName(name);
    const sid = this.categoryAdmin(uid, cat);
    this.run("UPDATE categories SET name=? WHERE id=?", n, cat);
    return sid;
  }

  /** Deleting a category keeps its channels; they move to the top level. */
  deleteCategory(uid: number, cat: number): number {
    const sid = this.categoryAdmin(uid, cat);
    this.tx(() => {
      this.run("UPDATE channels SET category_id=NULL WHERE category_id=?", cat);
      this.run("DELETE FROM categories WHERE id=?", cat);
    });
    return sid;
  }

  setChannelCategory(uid: number, cid: number, cat: number | null): number {
    const sid = this.channelAdmin(uid, cid);
    if (cat !== null && this.get("SELECT 1 AS x FROM categories WHERE id=? AND server_id=?", cat, sid) === null) throw new DbError("invalid", "category is not in this server");
    this.run("UPDATE channels SET category_id=? WHERE id=?", cat, cid);
    return sid;
  }

  channelServer(cid: number): number | null {
    return this.get<{ server_id: number | null }>("SELECT server_id FROM channels WHERE id=?", cid)?.server_id ?? null;
  }
}
