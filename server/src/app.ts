// REST routes for the chat server: accounts, devices, chats, history, settings, push.
import type { Server } from "bun";
import { Cors } from "./cors.ts";
import { Db, DbError } from "./db.ts";
import { ApiError, bad, errorResponse, jsonBody, jsonResponse, optStr, pathInt, reqStr, toApiError } from "./http.ts";
import { Hub } from "./hub.ts";
import { Limiter } from "./limit.ts";
import { afterEnvelopes } from "./push.ts";
import { loadVapid } from "./webpush.ts";
import { encodeServer } from "./protocol.ts";

export interface AppOptions {
  trustProxy?: boolean;
  corsOrigin?: string;
  fetcher?: typeof fetch;
  /** How many accounts one address may make in a row. Five by default; a test server that signs up several accounts sets it higher. */
  regBurst?: number;
  /** How many days undelivered mail is kept. Thirty unless the deployment sets KOKOGRAM_MAILBOX_DAYS. */
  mailboxDays?: number;
}

export class App {
  readonly hub = new Hub();
  readonly limiter = new Limiter();
  /** Accounts one address may make before the bucket runs dry, and how fast it fills: five an hour unless a test server says otherwise. */
  readonly regBurst: number;
  readonly cors: Cors;
  readonly trustProxy: boolean;
  readonly fetcher: typeof fetch | undefined;

  constructor(readonly db: Db, opts: AppOptions = {}) {
    this.trustProxy = opts.trustProxy ?? false;
    this.cors = new Cors(opts.corsOrigin ?? "");
    this.fetcher = opts.fetcher;
    this.regBurst = opts.regBurst ?? 5;
  }

  notify(users: number[]): void {
    this.hub.send(users, encodeServer({ t: "StateChanged" }));
    // Chat membership changed, so who each of them can see changed too: tell them who is online now.
    for (const u of users) this.presenceSnapshot(u);
  }

  /** One Presence frame to `uid` for each peer that has a live socket right now and wants to be seen. */
  presenceSnapshot(uid: number): void {
    for (const p of this.db.peers(uid)) {
      if (this.db.userSettings(p.id).presence && this.hub.isOnline(p.id)) this.hub.send([uid], encodeServer({ t: "Presence", username: p.username, online: true }));
    }
  }

  announce(uid: number, username: string, online: boolean): void {
    // Presence off hides the user from their peers.
    if (!this.db.userSettings(uid).presence) return;
    const peers = this.db.peers(uid);
    this.hub.send(peers.map((p) => p.id), encodeServer({ t: "Presence", username, online }));
  }

  afterEnvelopes(author: number, targets: { uid: number; device_id: number }[], chat: number): void {
    afterEnvelopes({ db: this.db, hub: this.hub, limiter: this.limiter, fetcher: this.fetcher }, author, targets, chat);
  }

  ip(req: Request, server: Server<unknown> | null): string {
    if (this.trustProxy) {
      const v = req.headers.get("x-forwarded-for");
      if (v) return v.split(",")[0]!.trim();
    }
    return server?.requestIP(req)?.address ?? "unknown";
  }

  bearer(req: Request): string | null {
    const h = req.headers.get("authorization");
    return h?.startsWith("Bearer ") ? h.slice(7) : null;
  }

  auth(req: Request): number {
    return this.authDevice(req)[0];
  }

  /** The user id and device id behind the bearer token, or a 401. */
  authDevice(req: Request): [number, number] {
    const t = this.bearer(req);
    const u = t === null ? null : this.db.userForToken(t);
    if (!u) throw new ApiError(401, "not signed in");
    if (!this.limiter.allow(`api:${u.id}`, 40, 10)) throw new ApiError(429, "slow down");
    return [u.id, u.device_id];
  }
}

type Ctx = { app: App; req: Request; url: URL; p: string[]; server: Server<unknown> | null };
type Handler = (c: Ctx) => Promise<unknown> | unknown;

const routes: { method: string; parts: string[]; h: Handler }[] = [];
function route(method: string, pattern: string, h: Handler): void {
  routes.push({ method, parts: pattern.split("/").slice(1), h });
}

const limited = () => new ApiError(429, "slow down");
const dec = (s: string) => {
  try { return decodeURIComponent(s); } catch { throw new ApiError(400, "Invalid URL: bad percent-encoding", true); }
};

route("POST", "/api/register", async ({ app, req, server }) => {
  const b = await jsonBody(req);
  const username = reqStr(b, "username"), password = reqStr(b, "password");
  const device = optStr(b, "device");
  if (!app.limiter.allow(`reg:${app.ip(req, server)}`, app.regBurst, app.regBurst / 3600)) throw limited();
  await app.db.register(username, password, optStr(b, "recovery") ?? undefined);
  return { token: app.db.newSession(username, device ?? undefined), username: username.toLowerCase() };
});

route("POST", "/api/login", async ({ app, req, server }) => {
  const b = await jsonBody(req);
  const username = reqStr(b, "username"), password = reqStr(b, "password");
  const device = optStr(b, "device");
  if (!app.limiter.allow(`login:${app.ip(req, server)}`, 10, 10 / 60) || !app.limiter.allow(`loginu:${username.toLowerCase()}`, 10, 10 / 300)) throw limited();
  return { token: await app.db.login(username, password, device ?? undefined), username: username.toLowerCase() };
});

route("POST", "/api/recover", async ({ app, req, server }) => {
  const b = await jsonBody(req);
  const username = reqStr(b, "username"), recovery = reqStr(b, "recovery"), password = reqStr(b, "password");
  const device = optStr(b, "device");
  if (!app.limiter.allow(`login:${app.ip(req, server)}`, 10, 10 / 60) || !app.limiter.allow(`loginu:${username.toLowerCase()}`, 10, 10 / 300)) throw limited();
  const token = await app.db.recover(username, recovery, password, device ?? undefined);
  // The new device has not connected yet, so every open socket of this user belongs to a device that was just signed out.
  // Device ids are reused once the table is empty, so they cannot tell old sockets from new ones.
  app.hub.closeDevices(app.db.uidOf(username)!, () => false);
  return { token, username: username.toLowerCase() };
});

route("POST", "/api/logout", ({ app, req }) => {
  const t = app.bearer(req);
  if (t !== null) app.db.revoke(t);
  return {};
});

route("GET", "/api/state", ({ app, req }) => app.db.state(app.auth(req)));

// ---- chats ----
route("POST", "/api/chats", async ({ app, req }) => {
  const username = reqStr(await jsonBody(req), "username");
  const uid = app.auth(req);
  const [cid, other] = app.db.openChat(uid, username);
  app.notify([uid, other]);
  return { chat_id: cid };
});

route("POST", "/api/groups", async ({ app, req }) => {
  const b = await jsonBody(req);
  const uid = app.auth(req);
  const members = b.members;
  if (!Array.isArray(members) || !members.every((m) => typeof m === "string")) throw bad("invalid field `members`");
  const g = app.db.createGroup(uid, reqStr(b, "name"), members);
  app.notify(g.users);
  return { chat_id: g.id };
});

route("POST", "/api/groups/:id/members", async ({ app, req, p }) => {
  const uid = app.auth(req);
  app.notify(app.db.addGroupMember(uid, pathInt(p[0]!), reqStr(await jsonBody(req), "username")));
  return {};
});

route("DELETE", "/api/groups/:id/members/:username", ({ app, req, p }) => {
  const uid = app.auth(req);
  app.notify(app.db.removeGroupMember(uid, pathInt(p[0]!), dec(p[1]!)));
  return {};
});

route("POST", "/api/chats/:id/settings", async ({ app, req, p }) => {
  const cid = pathInt(p[0]!);
  const b = await jsonBody(req);
  const uid = app.auth(req);
  for (const flag of ["pinned", "muted", "archived"] as const) {
    if (flag in b) {
      if (typeof b[flag] !== "boolean") throw bad(`invalid field \`${flag}\``);
      app.db.setChatFlag(uid, cid, flag, b[flag]);
    }
  }
  app.notify([uid]);
  return {};
});

route("GET", "/api/users", ({ app, req, url }) => {
  app.auth(req);
  return app.db.searchUsers(url.searchParams.get("q") ?? "", 8);
});

// ---- key bundles ----
const B64 = /^[A-Za-z0-9+/]+={0,2}$/;
/** A base64 public key or signature of exactly `bytes` decoded bytes. */
function keyStr(v: unknown, field: string, bytes: number): string {
  if (typeof v !== "string" || !B64.test(v) || Buffer.from(v, "base64").length !== bytes) throw bad(`invalid field \`${field}\``);
  return v;
}

function reqId(o: Record<string, unknown>, field: string): number {
  const v = o[field];
  if (typeof v !== "number" || !Number.isSafeInteger(v) || v < 0) throw bad(`missing or invalid field \`${field}\``);
  return v;
}

const OTK_BATCH_MAX = 100;

function parseOtks(v: unknown): { id: number; key: string }[] {
  if (!Array.isArray(v) || v.length > OTK_BATCH_MAX) throw bad("invalid field `one_time_prekeys`");
  return v.map((k) => {
    if (typeof k !== "object" || k === null) throw bad("invalid field `one_time_prekeys`");
    const o = k as Record<string, unknown>;
    return { id: reqId(o, "id"), key: keyStr(o.key, "key", 32) };
  });
}

route("PUT", "/api/keys/bundle", async ({ app, req }) => {
  const b = await jsonBody(req);
  const [uid, deviceId] = app.authDevice(req);
  const spk = b.signed_prekey;
  if (typeof spk !== "object" || spk === null) throw bad("missing or invalid field `signed_prekey`");
  app.db.putBundle(deviceId, {
    identityKey: keyStr(b.identity_key, "identity_key", 32),
    signingKey: keyStr(b.signing_key, "signing_key", 32),
    spkId: reqId(spk as Record<string, unknown>, "id"),
    spkKey: keyStr((spk as Record<string, unknown>).key, "signed_prekey.key", 32),
    spkSig: keyStr((spk as Record<string, unknown>).signature, "signed_prekey.signature", 64),
    otks: parseOtks(b.one_time_prekeys),
  });
  // A device publishing its keys is the event a waiting row promises: "this will go when <name> opens Kokogram on a
  // device". Without this frame the people who share a chat with this user never hear that the device exists, and the
  // queued message waits for something unrelated to move - which is what the emulator found when the second account
  // signed in on a device of its own and the row sat there for sixty seconds. Nothing is disclosed here: the frame says
  // only that something changed, and the client fetches what it is allowed to see.
  app.notify([uid, ...app.db.peers(uid).map((p) => p.id)]);
  return {};
});

route("POST", "/api/keys/otks", async ({ app, req }) => {
  const b = await jsonBody(req);
  const [, deviceId] = app.authDevice(req);
  app.db.addOtks(deviceId, parseOtks(b.one_time_prekeys));
  return {};
});

route("GET", "/api/keys/count", ({ app, req }) => {
  const [, deviceId] = app.authDevice(req);
  return { count: app.db.otkCount(deviceId) };
});

route("GET", "/api/keys/:name/devices", ({ app, req, p }) => {
  const [uid] = app.authDevice(req);
  return { devices: app.db.deviceKeysFor(uid, dec(p[0]!)) };
});

route("GET", "/api/keys/:name", ({ app, req, p, url }) => {
  const [uid] = app.authDevice(req);
  const only = url.searchParams.get("device");
  const id = only === null ? undefined : Number(only);
  if (id !== undefined && !Number.isSafeInteger(id)) throw bad("invalid field `device`");
  return { devices: app.db.bundlesFor(uid, dec(p[0]!), id) };
});

// ---- blocking ----
route("POST", "/api/users/:name/block", ({ app, req, p }) => {
  const uid = app.auth(req);
  const name = dec(p[0]!);
  app.db.block(uid, name);
  app.notify([uid]);
  return {};
});

route("POST", "/api/users/:name/unblock", ({ app, req, p }) => {
  const uid = app.auth(req);
  const name = dec(p[0]!);
  app.db.unblock(uid, name);
  app.notify([uid]);
  return {};
});

route("GET", "/api/blocks", ({ app, req }) => app.db.blockedNames(app.auth(req)));

// ---- account ----
route("POST", "/api/account/password", async ({ app, req }) => {
  const b = await jsonBody(req);
  const current = reqStr(b, "current"), next = reqStr(b, "next");
  await app.db.changePassword(app.auth(req), current, next);
  return {};
});

route("GET", "/api/account/recovery", ({ app, req }) => ({ set: app.db.hasRecovery(app.auth(req)) }));

route("PUT", "/api/account/recovery", async ({ app, req }) => {
  const b = await jsonBody(req);
  await app.db.setRecovery(app.auth(req), reqStr(b, "password"), reqStr(b, "recovery"));
  return {};
});

route("GET", "/api/devices", ({ app, req }) => {
  const t = app.bearer(req);
  const uid = app.auth(req);
  return app.db.devices(uid, t as string);
});

route("POST", "/api/devices/revoke", async ({ app, req }) => {
  const id = (await jsonBody(req)).id;
  if (typeof id !== "number" || !Number.isSafeInteger(id)) throw bad("invalid field `id`");
  const uid = app.auth(req);
  app.db.revokeDevice(uid, id);
  app.hub.closeDevices(uid, (d) => d !== id);
  return {};
});

route("POST", "/api/devices/revoke-others", ({ app, req }) => {
  const t = app.bearer(req);
  const uid = app.auth(req);
  const revoked = app.db.revokeOtherDevices(uid, t as string);
  const here = app.db.deviceForToken(t as string)!.id;
  app.hub.closeDevices(uid, (d) => d === here);
  return { revoked };
});

route("DELETE", "/api/account", async ({ app, req }) => {
  const username = reqStr(await jsonBody(req), "username");
  const uid = app.auth(req);
  app.db.deleteAccount(uid, username);
  return {};
});

// ---- settings synced across devices ----
route("GET", "/api/settings", ({ app, req }) => app.db.userSettings(app.auth(req)));

route("PUT", "/api/settings", async ({ app, req }) => {
  const b = await jsonBody(req);
  for (const k of ["presence", "read_receipts", "typing"]) {
    if (!(k in b) || typeof b[k] !== "boolean") throw bad(`missing or invalid field \`${k}\``);
  }
  const uid = app.auth(req);
  app.db.setUserSettings(uid, { presence: b.presence as boolean, read_receipts: b.read_receipts as boolean, typing: b.typing as boolean });
  app.notify([uid]);
  return {};
});

// ---- appearance ----
const appearanceJson = (a: { theme: string; shape: string; accent: string; updated: number }) => ({ theme: a.theme, shape: a.shape, accent: a.accent, updated: a.updated });

route("GET", "/api/appearance", ({ app, req }) => {
  const a = app.db.appearance(app.auth(req));
  return { appearance: a ? appearanceJson(a) : null };
});

route("PUT", "/api/appearance", async ({ app, req }) => {
  const b = await jsonBody(req);
  const theme = reqStr(b, "theme"), shape = reqStr(b, "shape");
  const accent = b.accent === undefined ? "" : reqStr(b, "accent");
  const uid = app.auth(req);
  const a = app.db.setAppearance(uid, theme, shape, accent);
  app.notify([uid]);
  return { appearance: appearanceJson(a) };
});

// ---- push ----
route("POST", "/api/push", async ({ app, req }) => {
  const b = await jsonBody(req);
  const kind = reqStr(b, "kind"), endpoint = reqStr(b, "endpoint");
  const p256dh = optStr(b, "p256dh"), auth = optStr(b, "auth");
  app.db.addPush(app.auth(req), kind, endpoint, p256dh, auth);
  return {};
});

route("GET", "/api/push/vapid", async ({ app, req }) => {
  app.auth(req);
  return { key: (await loadVapid(app.db)).publicB64 };
});

route("POST", "/api/push/remove", async ({ app, req }) => {
  const endpoint = reqStr(await jsonBody(req), "endpoint");
  app.db.removePush(app.auth(req), endpoint);
  return {};
});

function match(parts: string[], path: string[]): string[] | null {
  if (parts.length !== path.length) return null;
  const params: string[] = [];
  for (let i = 0; i < parts.length; i++) {
    const want = parts[i]!;
    if (want.startsWith(":")) {
      if (path[i] === "") return null;
      params.push(path[i]!);
    } else if (want !== path[i]) return null;
  }
  return params;
}

/** The REST side. Returns null for paths with no route so the caller can answer 404. */
export async function handleRest(app: App, req: Request, server: Server<unknown> | null): Promise<Response> {
  const url = new URL(req.url);
  const path = url.pathname.split("/").slice(1);
  let pathMatched = false;
  for (const r of routes) {
    const params = match(r.parts, path);
    if (params === null) continue;
    pathMatched = true;
    if (r.method !== req.method) continue;
    try {
      const out = await r.h({ app, req, url, p: params, server });
      return jsonResponse(out);
    } catch (e) {
      if (e instanceof DbError || e instanceof ApiError) return errorResponse(toApiError(e));
      return errorResponse(toApiError(e));
    }
  }
  return new Response(null, { status: pathMatched ? 405 : 404 });
}
