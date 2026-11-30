import { afterAll, beforeAll, describe, expect, test } from "bun:test";
import { Api, KIND, connect, invite, makeServer, makeUser, startServer, uname, type Running } from "./harness.ts";

let srv: Running;
let api: Api;
let cors: Running;
let capi: Api;
beforeAll(async () => {
  srv = await startServer();
  api = new Api(srv.url);
  cors = await startServer({ KOKOGRAM_CORS_ORIGIN: "https://a.example/, https://b.example" });
  capi = new Api(cors.url);
});
afterAll(async () => {
  await srv.stop();
  await cors.stop();
});

describe(`appearance (${KIND})`, () => {
  test("none until saved, then last write wins and accent is lowercased", async () => {
    const u = await makeUser(api);
    expect((await api.get("/api/appearance", u.token)).json).toEqual({ appearance: null });
    const r = await api.put("/api/appearance", { theme: "amoled", shape: "sharp", accent: "#AABBCC" }, u.token);
    expect(r.status).toBe(200);
    expect(r.json.appearance).toMatchObject({ theme: "amoled", shape: "sharp", accent: "#aabbcc" });
    expect(typeof r.json.appearance.updated).toBe("number");
    await api.put("/api/appearance", { theme: "light", shape: "pill" }, u.token);
    const g = (await api.get("/api/appearance", u.token)).json.appearance;
    expect(g).toMatchObject({ theme: "light", shape: "pill", accent: "" });
  });

  test.each([
    [{ theme: "neon", shape: "sharp" }, "unknown theme"],
    [{ theme: "dark", shape: "blob" }, "unknown shape"],
    [{ theme: "dark", shape: "sharp", accent: "red" }, "accent must be empty or #rrggbb"],
    [{ theme: "dark", shape: "sharp", accent: "#12345g" }, "accent must be empty or #rrggbb"],
  ])("invalid appearance %p", async (body, msg) => {
    const u = await makeUser(api);
    const r = await api.put("/api/appearance", body, u.token);
    expect(r.status).toBe(400);
    expect(r.json).toEqual({ error: msg });
  });

  test("a save tells the account's other connections to refresh", async () => {
    const u = await makeUser(api);
    const c = await connect(srv, u.token);
    await api.put("/api/appearance", { theme: "dark", shape: "sharp", accent: "" }, u.token);
    await c.s.nextOf("StateChanged");
    c.s.close();
  });
});

describe(`push registration (${KIND})`, () => {
  test("register, replace and remove an endpoint", async () => {
    const u = await makeUser(api);
    const ep = "https://push.example/up/abc";
    expect((await api.post("/api/push", { kind: "unifiedpush", endpoint: ep }, u.token)).json).toEqual({});
    expect((await api.post("/api/push", { kind: "unifiedpush", endpoint: ep }, u.token)).status).toBe(200);
    expect((await api.post("/api/push/remove", { endpoint: ep }, u.token)).json).toEqual({});
    expect((await api.post("/api/push/remove", { endpoint: ep }, u.token)).status).toBe(200);
  });

  test.each([
    [{ kind: "carrier-pigeon", endpoint: "https://x.example/a" }, "kind must be unifiedpush or webpush"],
    [{ kind: "unifiedpush", endpoint: "ftp://x.example/a" }, "endpoint must be an http or https URL under 2048 bytes"],
    [{ kind: "unifiedpush", endpoint: "https://x.example/" + "a".repeat(2048) }, "endpoint must be an http or https URL under 2048 bytes"],
    [{ kind: "webpush", endpoint: "https://x.example/a" }, "webpush needs p256dh and auth"],
  ])("invalid push %#", async (body, msg) => {
    const u = await makeUser(api);
    const r = await api.post("/api/push", body, u.token);
    expect(r.status).toBe(400);
    expect(r.json).toEqual({ error: msg });
  });

  test("a user has a limited number of endpoints", async () => {
    const u = await makeUser(api);
    let last = 200;
    let n = 0;
    while (last === 200 && n < 30) {
      n++;
      last = (await api.post("/api/push", { kind: "unifiedpush", endpoint: `https://x.example/${u.name}/${n}` }, u.token)).status;
    }
    expect(last).toBe(409);
    expect(n).toBeGreaterThan(1);
    expect(n).toBeLessThan(30);
    // The count is part of the contract, so pin it to what Rust does.
    expect(n - 1).toBe(PUSH_LIMIT);
  });

  test("there is no Web Push key on a default build", async () => {
    const u = await makeUser(api);
    const r = await api.get("/api/push/key", u.token);
    expect(r.status).toBe(404);
  });

  test("push routes need a login", async () => {
    expect((await api.post("/api/push", { kind: "unifiedpush", endpoint: "https://x.example/a" })).status).toBe(401);
  });
});
const PUSH_LIMIT = 10;

describe(`webhooks (${KIND})`, () => {
  async function hook() {
    const o = await makeUser(api);
    const m = await makeUser(api);
    const { sid, general } = await makeServer(api, o);
    await invite(api, o, sid, m);
    const h = await api.post(`/api/channels/${general}/webhooks`, { name: uname("bot") }, o.token);
    return { o, m, sid, general, h };
  }

  test("create returns an id, a secret and the path, only admins may", async () => {
    const { o, m, general, h } = await hook();
    expect(h.status).toBe(200);
    expect(h.json.path).toBe(`/hook/${h.json.id}/${h.json.secret}`);
    expect(h.json.secret).toMatch(/^[0-9a-f]{48}$/);
    expect((await api.post(`/api/channels/${general}/webhooks`, { name: uname("bot") }, m.token)).status).toBe(403);
    expect((await api.post(`/api/channels/${general}/webhooks`, { name: "ci bot" }, o.token)).status).toBe(400);
  });

  test("posting delivers a message from the bot to everyone in the channel", async () => {
    const { m, general, h } = await hook();
    const c = await connect(srv, m.token);
    const r = await api.post(h.json.path, { content: "build passed" });
    expect(r.status).toBe(200);
    expect(typeof r.json.id).toBe("number");
    const n = await c.s.nextOf("New");
    expect(n.message).toMatchObject({ channel_id: general, content: "build passed", id: r.json.id });
    expect(n.message.author.length).toBeGreaterThan(0);
    const hist = (await api.get(`/api/channels/${general}/messages`, m.token)).json;
    expect(hist.at(-1).id).toBe(r.json.id);
    c.s.close();
  });

  test("a wrong secret, a wrong id and bad content", async () => {
    const { h } = await hook();
    expect((await api.post(`/hook/${h.json.id}/${"0".repeat(48)}`, { content: "x" })).status).toBe(404);
    expect((await api.post(`/hook/999999/${h.json.secret}`, { content: "x" })).status).toBe(404);
    const bad = await api.post(h.json.path, { content: "   " });
    expect(bad.status).toBe(400);
    expect((await api.post(h.json.path, {})).status).toBe(422);
  });

  test("deleting the webhook stops it, and only an admin may", async () => {
    const { o, m, h } = await hook();
    expect((await api.post(`/api/webhooks/${h.json.id}/delete`, {}, m.token)).status).toBe(403);
    expect((await api.post(`/api/webhooks/${h.json.id}/delete`, {}, o.token)).status).toBe(200);
    expect((await api.post(h.json.path, { content: "x" })).status).toBe(404);
  });

  test("a webhook is rate limited per hook", async () => {
    // A fresh server: hook ids restart there, and an id reused from a deleted hook would carry its limiter state.
    const fresh = await startServer();
    const fapi = new Api(fresh.url);
    const o = await makeUser(fapi);
    const { general } = await makeServer(fapi, o);
    const h = await fapi.post(`/api/channels/${general}/webhooks`, { name: uname("bot") }, o.token);
    const codes: number[] = [];
    for (let i = 0; i < 14; i++) codes.push((await fapi.post(h.json.path, { content: `n${i}` })).status);
    await fresh.stop();
    expect(codes.slice(0, 10).every((c) => c === 200)).toBe(true);
    expect(codes.slice(10)).toContain(429);
  });
});

describe(`http edges (${KIND})`, () => {
  test("healthz", async () => {
    const r = await api.get("/healthz");
    expect(r.status).toBe(200);
  });

  test("unknown paths are 404 and known paths with the wrong method are 405", async () => {
    expect((await api.get("/nope")).status).toBe(404);
    expect((await api.get("/api/nope")).status).toBe(404);
    expect((await api.get("/api/register")).status).toBe(405);
    expect((await api.post("/api/state", {})).status).toBe(405);
    expect((await api.get("/api/state/")).status).toBe(404);
  });

  test("bodies: wrong content type, bad JSON, wrong shape, too big", async () => {
    const t = (await makeUser(api)).token;
    const url = "/api/servers";
    expect((await api.raw("POST", url, { body: JSON.stringify({ name: "x" }), token: t, headers: { "content-type": "text/plain" } })).status).toBe(415);
    expect((await api.raw("POST", url, { body: "{nope", token: t })).status).toBe(400);
    expect((await api.raw("POST", url, { body: JSON.stringify({ nom: "x" }), token: t })).status).toBe(422);
    expect((await api.raw("POST", url, { body: JSON.stringify({ name: 5 }), token: t })).status).toBe(422);
    expect((await api.raw("POST", url, { body: JSON.stringify({ name: "x".repeat(20000) }), token: t })).status).toBe(413);
  });

  test("path numbers must be integers", async () => {
    const t = (await makeUser(api)).token;
    expect((await api.post("/api/servers/abc/invites", {}, t)).status).toBe(400);
    expect((await api.get("/api/channels/1.5/messages", t)).status).toBe(400);
    expect((await api.get("/api/channels/99999999999999999999/messages", t)).status).toBe(400);
  });

  test("auth: missing, malformed and unknown tokens are 401", async () => {
    expect((await api.get("/api/state")).status).toBe(401);
    expect((await api.raw("GET", "/api/state", { headers: { authorization: "Basic abc" } })).status).toBe(401);
    expect((await api.get("/api/state", "not-a-token")).status).toBe(401);
    const bad = await api.get("/api/state", "nope");
    expect(bad.json).toEqual({ error: "not signed in" });
  });

  test("errors are JSON with an error field", async () => {
    const r = await api.post("/api/login", { username: "ghost-user", password: "whatever-pass" });
    expect(Object.keys(r.json)).toEqual(["error"]);
  });
});

describe(`cors (${KIND})`, () => {
  test("off by default", async () => {
    const r = await api.raw("GET", "/healthz", { headers: { origin: "https://a.example" } });
    expect(r.headers.get("access-control-allow-origin")).toBeNull();
    const p = await api.raw("OPTIONS", "/api/state", { headers: { origin: "https://a.example", "access-control-request-method": "GET" } });
    expect(p.headers.get("access-control-allow-origin")).toBeNull();
  });

  test("an allowed origin gets headers, trailing slashes in the setting are ignored", async () => {
    for (const o of ["https://a.example", "https://b.example"]) {
      const r = await capi.raw("GET", "/healthz", { headers: { origin: o } });
      expect(r.status).toBe(200);
      expect(r.headers.get("access-control-allow-origin")).toBe(o);
      expect(r.headers.get("vary")).toContain("Origin");
    }
    const no = await capi.raw("GET", "/healthz", { headers: { origin: "https://evil.example" } });
    expect(no.headers.get("access-control-allow-origin")).toBeNull();
  });

  test("preflight answers 204 with methods, headers and max age", async () => {
    const p = await capi.raw("OPTIONS", "/api/servers", { headers: { origin: "https://a.example", "access-control-request-method": "POST" } });
    expect(p.status).toBe(204);
    expect(p.headers.get("access-control-allow-origin")).toBe("https://a.example");
    expect(p.headers.get("access-control-allow-methods")).toBe("GET, POST, PUT, DELETE, OPTIONS");
    expect(p.headers.get("access-control-allow-headers")).toBe("authorization, content-type");
    expect(p.headers.get("access-control-max-age")).toBe("600");
  });

  test("errors carry the headers too", async () => {
    const r = await capi.raw("GET", "/api/state", { headers: { origin: "https://a.example" } });
    expect(r.status).toBe(401);
    expect(r.headers.get("access-control-allow-origin")).toBe("https://a.example");
  });

  test("a star allows any origin", async () => {
    const s = await startServer({ KOKOGRAM_CORS_ORIGIN: "*" });
    const r = await new Api(s.url).raw("GET", "/healthz", { headers: { origin: "https://whatever.example" } });
    expect(r.headers.get("access-control-allow-origin")).toBe("*");
    await s.stop();
  });
});
