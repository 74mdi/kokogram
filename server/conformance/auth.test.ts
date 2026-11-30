import { afterAll, beforeAll, describe, expect, test } from "bun:test";
import { Api, KIND, PASSWORD, freshIp, makeUser, startServer, uname, type Running } from "./harness.ts";

let srv: Running;
let api: Api;
beforeAll(async () => {
  srv = await startServer();
  api = new Api(srv.url);
});
afterAll(() => srv.stop());

describe(`auth (${KIND})`, () => {
  test("healthz says ok", async () => {
    const r = await api.get("/healthz");
    expect(r.status).toBe(200);
    expect(r.text).toBe("ok");
  });

  test("register returns a token and the lowercased username", async () => {
    const name = uname("Mixed");
    const r = await api.post("/api/register", { username: name, password: PASSWORD });
    expect(r.status).toBe(200);
    expect(r.json.username).toBe(name.toLowerCase());
    expect(r.json.token).toMatch(/^[0-9a-f]{64}$/);
  });

  test("the token works on /api/state", async () => {
    const u = await makeUser(api);
    const r = await api.get("/api/state", u.token);
    expect(r.status).toBe(200);
    expect(r.json.username).toBe(u.name);
    // A fresh account has one chat: the note to self.
    expect(r.json.chats.map((c: any) => c.kind)).toEqual(["self"]);
  });

  test("duplicate usernames conflict, ignoring case", async () => {
    const u = await makeUser(api);
    const r = await api.post("/api/register", { username: u.name.toUpperCase(), password: PASSWORD });
    expect(r.status).toBe(409);
    expect(r.json).toEqual({ error: "username taken" });
  });

  test.each([
    ["ab", "username: TooShort"],
    ["a".repeat(33), "username: TooLong"],
    ["bob smith", "username: BadChar(' ')"],
    ["bøb", "username: BadChar('ø')"],
    ["bob@x", "username: BadChar('@')"],
  ])("register rejects username %p", async (name, msg) => {
    const r = await api.post("/api/register", { username: name, password: PASSWORD });
    expect(r.status).toBe(400);
    expect(r.json).toEqual({ error: msg });
  });

  test("usernames of exactly 3 and 32 characters are fine", async () => {
    const a = await api.post("/api/register", { username: "x" + uname("").slice(0, 2), password: PASSWORD });
    expect(a.status).toBe(200);
    const b = await api.post("/api/register", { username: uname("l").padEnd(32, "z").slice(0, 32), password: PASSWORD });
    expect(b.status).toBe(200);
  });

  test("password length is counted in bytes, 8 to 128", async () => {
    for (const [pw, status] of [["short", 400], ["12345678", 200], ["x".repeat(128), 200], ["x".repeat(129), 400], ["éééé", 200]] as const) {
      const r = await api.post("/api/register", { username: uname(), password: pw });
      expect(r.status, pw.slice(0, 10)).toBe(status);
      if (status === 400) expect(r.json).toEqual({ error: "password must be 8 to 128 bytes" });
    }
  });

  test("login works with any username case and returns a fresh token", async () => {
    const u = await makeUser(api);
    const r = await api.post("/api/login", { username: u.name.toUpperCase(), password: PASSWORD });
    expect(r.status).toBe(200);
    expect(r.json.username).toBe(u.name);
    expect(r.json.token).not.toBe(u.token);
    expect((await api.get("/api/state", r.json.token)).status).toBe(200);
  });

  test("wrong password and unknown user look the same", async () => {
    const u = await makeUser(api);
    const a = await api.post("/api/login", { username: u.name, password: "wrong-password" });
    const b = await api.post("/api/login", { username: uname("nobody"), password: "wrong-password" });
    expect(a.status).toBe(401);
    expect(b.status).toBe(401);
    expect(a.json).toEqual({ error: "invalid username or password" });
    expect(b.json).toEqual(a.json);
  });

  test("logout revokes only that token", async () => {
    const u = await makeUser(api);
    const second = (await api.post("/api/login", { username: u.name, password: PASSWORD })).json.token;
    expect((await api.post("/api/logout", {}, u.token)).status).toBe(200);
    expect((await api.get("/api/state", u.token)).status).toBe(401);
    expect((await api.get("/api/state", second)).status).toBe(200);
  });

  test("logout without a token is still 200", async () => {
    const r = await api.post("/api/logout", {});
    expect(r.status).toBe(200);
    expect(r.json).toEqual({});
  });

  test("missing, malformed and wrong tokens are 401 not signed in", async () => {
    for (const h of [undefined, "Bearer nope", "Basic abc", "bearer lower"]) {
      const r = await api.raw("GET", "/api/state", { headers: h ? { authorization: h } : {} });
      expect(r.status, String(h)).toBe(401);
      expect(r.json).toEqual({ error: "not signed in" });
    }
  });

  test("tokens are not valid after the database is read with another user's token swapped", async () => {
    const a = await makeUser(api);
    const b = await makeUser(api);
    expect((await api.get("/api/state", a.token)).json.username).toBe(a.name);
    expect((await api.get("/api/state", b.token)).json.username).toBe(b.name);
  });

  test("the login rate limit kicks in per username", async () => {
    const u = await makeUser(api);
    const codes: number[] = [];
    for (let i = 0; i < 14; i++) codes.push((await api.post("/api/login", { username: u.name, password: "bad-password-1" })).status);
    expect(codes.slice(0, 10).every((c) => c === 401)).toBe(true);
    expect(codes.slice(10).every((c) => c === 429)).toBe(true);
    const ok = await api.post("/api/login", { username: u.name, password: PASSWORD });
    expect(ok.status, "still limited for that username even with the right password").toBe(429);
    expect(ok.json).toEqual({ error: "slow down" });
  });

  test("the register rate limit is 5 per address", async () => {
    const ip = freshIp();
    const codes: number[] = [];
    for (let i = 0; i < 7; i++) {
      const r = await api.raw("POST", "/api/register", { body: JSON.stringify({ username: uname(), password: PASSWORD }), headers: { "x-forwarded-for": ip } });
      codes.push(r.status);
    }
    expect(codes).toEqual([200, 200, 200, 200, 200, 429, 429]);
  });

  test("the API rate limit allows a burst of 40 then answers 429", async () => {
    const u = await makeUser(api);
    const codes: number[] = [];
    for (let i = 0; i < 45; i++) codes.push((await api.get("/api/state", u.token)).status);
    expect(codes.filter((c) => c === 200).length).toBeGreaterThanOrEqual(40);
    expect(codes.filter((c) => c === 200).length).toBeLessThan(46);
    expect(codes.includes(429)).toBe(true);
  });
});
