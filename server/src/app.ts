// REST routes, matching kokogram-server/src/rest.rs route for route.
import type { Server } from "bun";
import { Cors } from "./cors.ts";
import { Db, DbError } from "./db.ts";
import { ApiError, bad, errorResponse, jsonBody, jsonResponse, optInt, optStr, pathInt, queryInt, reqStr, toApiError } from "./http.ts";
import { Hub } from "./hub.ts";
import { Limiter } from "./limit.ts";
import { afterMessage } from "./push.ts";
import { encodeServer, type Role, type ServerIcon } from "./protocol.ts";

export interface AppOptions {
  trustProxy?: boolean;
  corsOrigin?: string;
  fetcher?: typeof fetch;
}

export class App {
  readonly hub = new Hub();
  readonly limiter = new Limiter();
  readonly cors: Cors;
  readonly trustProxy: boolean;
  readonly fetcher: typeof fetch | undefined;

  constructor(readonly db: Db, opts: AppOptions = {}) {
    this.trustProxy = opts.trustProxy ?? false;
    this.cors = new Cors(opts.corsOrigin ?? "");
    this.fetcher = opts.fetcher;
  }

  notify(users: number[]): void {
    this.hub.send(users, encodeServer({ t: "StateChanged" }));
    // Membership changed, so who each of them can see changed too: tell them who is online now.
    for (const u of users) this.presenceSnapshot(u);
  }

  /** One Presence frame to `uid` for each peer that has a live socket right now. */
  presenceSnapshot(uid: number): void {
    for (const p of this.db.peers(uid)) {
      if (this.hub.isOnline(p.id)) this.hub.send([uid], encodeServer({ t: "Presence", username: p.username, online: true }));
    }
  }

  announce(uid: number, username: string, online: boolean): void {
    this.hub.send(this.db.peers(uid).map((p) => p.id), encodeServer({ t: "Presence", username, online }));
  }

  afterMessage(author: number, users: number[], channel: number, message: number): void {
    afterMessage({ db: this.db, hub: this.hub, limiter: this.limiter, fetcher: this.fetcher }, author, users, channel, message);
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
    const t = this.bearer(req);
    const u = t === null ? null : this.db.userForToken(t);
    if (!u) throw new ApiError(401, "not signed in");
    if (!this.limiter.allow(`api:${u.id}`, 40, 10)) throw new ApiError(429, "slow down");
    return u.id;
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
  if (!app.limiter.allow(`reg:${app.ip(req, server)}`, 5, 5 / 3600)) throw limited();
  await app.db.register(username, password);
  return { token: app.db.newSession(username), username: username.toLowerCase() };
});

route("POST", "/api/login", async ({ app, req, server }) => {
  const b = await jsonBody(req);
  const username = reqStr(b, "username"), password = reqStr(b, "password");
  if (!app.limiter.allow(`login:${app.ip(req, server)}`, 10, 10 / 60) || !app.limiter.allow(`loginu:${username.toLowerCase()}`, 10, 10 / 300)) throw limited();
  return { token: await app.db.login(username, password), username: username.toLowerCase() };
});

route("POST", "/api/logout", ({ app, req }) => {
  const t = app.bearer(req);
  if (t !== null) app.db.revoke(t);
  return {};
});

route("GET", "/api/state", ({ app, req }) => app.db.state(app.auth(req)));

route("POST", "/api/servers", async ({ app, req }) => {
  const b = await jsonBody(req);
  const name = reqStr(b, "name");
  const uid = app.auth(req);
  const id = app.db.createServer(uid, name);
  app.notify([uid]);
  return { server_id: id };
});

route("POST", "/api/servers/:id/channels", async ({ app, req, p }) => {
  const sid = pathInt(p[0]!);
  const name = reqStr(await jsonBody(req), "name");
  const uid = app.auth(req);
  const id = app.db.createChannel(uid, sid, name);
  app.notify(app.db.serverMembers(sid));
  return { channel_id: id };
});

route("POST", "/api/channels/:id/rename", async ({ app, req, p }) => {
  const cid = pathInt(p[0]!);
  const name = reqStr(await jsonBody(req), "name");
  const uid = app.auth(req);
  const sid = app.db.renameChannel(uid, cid, name);
  app.notify(app.db.serverMembers(sid));
  return {};
});

route("POST", "/api/channels/:id/delete", ({ app, req, p }) => {
  const cid = pathInt(p[0]!);
  const uid = app.auth(req);
  const sid = app.db.deleteChannel(uid, cid);
  app.notify(app.db.serverMembers(sid));
  return {};
});

route("POST", "/api/servers/:id/categories", async ({ app, req, p }) => {
  const sid = pathInt(p[0]!);
  const name = reqStr(await jsonBody(req), "name");
  const uid = app.auth(req);
  const id = app.db.createCategory(uid, sid, name);
  app.notify(app.db.serverMembers(sid));
  return { category_id: id };
});

route("POST", "/api/categories/:id/rename", async ({ app, req, p }) => {
  const cat = pathInt(p[0]!);
  const name = reqStr(await jsonBody(req), "name");
  const uid = app.auth(req);
  const sid = app.db.renameCategory(uid, cat, name);
  app.notify(app.db.serverMembers(sid));
  return {};
});

route("POST", "/api/categories/:id/delete", ({ app, req, p }) => {
  const cat = pathInt(p[0]!);
  const uid = app.auth(req);
  const sid = app.db.deleteCategory(uid, cat);
  app.notify(app.db.serverMembers(sid));
  return {};
});

route("POST", "/api/channels/:id/category", async ({ app, req, p }) => {
  const cid = pathInt(p[0]!);
  const category = optInt(await jsonBody(req), "category");
  const uid = app.auth(req);
  const sid = app.db.setChannelCategory(uid, cid, category);
  app.notify(app.db.serverMembers(sid));
  return {};
});

route("POST", "/api/servers/:id/settings", async ({ app, req, p }) => {
  const sid = pathInt(p[0]!);
  const b = await jsonBody(req);
  const name = optStr(b, "name");
  // Absent: leave alone. null: clear. object: set.
  let icon: ServerIcon | null | undefined;
  if (!("icon" in b)) icon = undefined;
  else if (b.icon === null) icon = null;
  else if (typeof b.icon === "object" && !Array.isArray(b.icon)) {
    const o = b.icon as Record<string, unknown>;
    icon = { letter: reqStr(o, "letter"), font: reqStr(o, "font"), fg: reqStr(o, "fg"), bg: reqStr(o, "bg") };
  } else throw bad("invalid field `icon`");
  const uid = app.auth(req);
  app.db.updateServer(uid, sid, name ?? undefined, icon);
  app.notify(app.db.serverMembers(sid));
  return {};
});

route("POST", "/api/servers/:id/invites", ({ app, req, p }) => {
  const sid = pathInt(p[0]!);
  return { code: app.db.createInvite(app.auth(req), sid) };
});

route("POST", "/api/join", async ({ app, req }) => {
  const code = reqStr(await jsonBody(req), "code");
  const uid = app.auth(req);
  const sid = app.db.join(uid, code.trim());
  app.notify(app.db.serverMembers(sid));
  return { server_id: sid };
});

route("POST", "/api/servers/:id/leave", ({ app, req, p }) => {
  const sid = pathInt(p[0]!);
  const uid = app.auth(req);
  app.db.leave(uid, sid);
  app.notify([...app.db.serverMembers(sid), uid]);
  return {};
});

route("POST", "/api/servers/:id/delete", async ({ app, req, p }) => {
  const sid = pathInt(p[0]!);
  const name = reqStr(await jsonBody(req), "name");
  const uid = app.auth(req);
  app.notify(app.db.deleteServer(uid, sid, name));
  return {};
});

route("POST", "/api/servers/:id/members/:name/role", async ({ app, req, p }) => {
  const sid = pathInt(p[0]!);
  const name = dec(p[1]!);
  const role = reqStr(await jsonBody(req), "role");
  const uid = app.auth(req);
  let r: Role;
  if (role === "admin") r = "Admin";
  else if (role === "member") r = "Member";
  else throw new ApiError(400, "role must be admin or member");
  app.db.setRole(uid, sid, name, r);
  app.notify(app.db.serverMembers(sid));
  return {};
});

route("DELETE", "/api/servers/:id/members/:name", ({ app, req, p }) => {
  const sid = pathInt(p[0]!);
  const name = dec(p[1]!);
  const uid = app.auth(req);
  const target = app.db.uidOf(name);
  app.db.kick(uid, sid, name);
  const users = app.db.serverMembers(sid);
  if (target !== null) users.push(target);
  app.notify(users);
  return {};
});

route("GET", "/api/servers/:id/members/:name", ({ app, req, p }) => {
  const sid = pathInt(p[0]!);
  const name = dec(p[1]!);
  const m = app.db.memberInfo(app.auth(req), sid, name);
  return { username: m.username, role: m.role.toLowerCase(), joined: m.joined, account_created: m.account_created, messages: m.messages, online: app.hub.isOnline(m.user_id) };
});

route("POST", "/api/dms", async ({ app, req }) => {
  const username = reqStr(await jsonBody(req), "username");
  const uid = app.auth(req);
  const [cid, other] = app.db.openDm(uid, username);
  app.notify([uid, other]);
  return { channel_id: cid };
});

route("GET", "/api/users", ({ app, req, url }) => {
  app.auth(req);
  return app.db.searchUsers(url.searchParams.get("q") ?? "", 8);
});

route("GET", "/api/channels/:id/messages", ({ app, req, p, url }) => {
  const cid = pathInt(p[0]!);
  const before = queryInt(url, "before", false);
  const limit = queryInt(url, "limit", true);
  return app.db.history(app.auth(req), cid, before, limit ?? 50);
});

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

route("POST", "/api/push", async ({ app, req }) => {
  const b = await jsonBody(req);
  const kind = reqStr(b, "kind"), endpoint = reqStr(b, "endpoint");
  const p256dh = optStr(b, "p256dh"), auth = optStr(b, "auth");
  app.db.addPush(app.auth(req), kind, endpoint, p256dh, auth);
  return {};
});

route("POST", "/api/push/remove", async ({ app, req }) => {
  const endpoint = reqStr(await jsonBody(req), "endpoint");
  app.db.removePush(app.auth(req), endpoint);
  return {};
});

// Same as a Rust build without the `push` feature: no Web Push key.
route("GET", "/api/push/key", () => {
  throw new ApiError(404, "this server was built without push support");
});

route("POST", "/api/channels/:id/webhooks", async ({ app, req, p }) => {
  const cid = pathInt(p[0]!);
  const name = reqStr(await jsonBody(req), "name");
  const uid = app.auth(req);
  const [id, secret] = app.db.createWebhook(uid, cid, name);
  const sid = app.db.channelServer(cid);
  if (sid !== null) app.notify(app.db.serverMembers(sid));
  return { id, secret, path: `/hook/${id}/${secret}` };
});

route("POST", "/api/webhooks/:id/delete", ({ app, req, p }) => {
  const id = pathInt(p[0]!);
  app.db.deleteWebhook(app.auth(req), id);
  return {};
});

let hookSeq = 0;
route("POST", "/hook/:id/:secret", async ({ app, req, p }) => {
  const id = pathInt(p[0]!);
  const secret = dec(p[1]!);
  const content = reqStr(await jsonBody(req), "content");
  if (!app.limiter.allow(`hook:${id}`, 10, 1)) throw limited();
  const [bot, cid] = app.db.webhookTarget(id, secret);
  const clientId = `hook-${id}-${(BigInt(Date.now()) * 1_000_000n + BigInt(hookSeq++)).toString(16)}`;
  const [m, isNew] = app.db.insertMessage(bot, cid, clientId, content, null);
  if (isNew) {
    const users = app.db.channelUsers(cid);
    app.hub.send(users, encodeServer({ t: "New", message: m }));
    app.afterMessage(bot, users, cid, m.id);
  }
  return { id: m.id };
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
