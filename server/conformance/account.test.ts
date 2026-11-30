import { afterAll, beforeAll, describe, expect, test } from "bun:test";
import { Api, KIND, PASSWORD, connect, makeUser, startServer, uname, type Running } from "./harness.ts";

let srv: Running;
let api: Api;
beforeAll(async () => {
  srv = await startServer();
  api = new Api(srv.url);
});
afterAll(() => srv.stop());

describe(`account routes (${KIND})`, () => {
  test("change password: wrong current is 401, then the new password signs in", async () => {
    const u = await makeUser(api);
    const wrong = await api.post("/api/account/password", { current: "nope-nope", next: "new-password-1" }, u.token);
    expect(wrong.status).toBe(401);
    const short = await api.post("/api/account/password", { current: PASSWORD, next: "short" }, u.token);
    expect(short.status).toBe(400);
    const ok = await api.post("/api/account/password", { current: PASSWORD, next: "new-password-1" }, u.token);
    expect(ok.status).toBe(200);
    expect((await api.post("/api/login", { username: u.name, password: PASSWORD })).status).toBe(401);
    expect((await api.post("/api/login", { username: u.name, password: "new-password-1" })).status).toBe(200);
  });

  test("devices: register names one, list shows current, revoke drops it", async () => {
    const r = await api.post("/api/register", { username: uname(), password: PASSWORD, device: "phone" });
    const token = r.json.token;
    const second = await api.post("/api/login", { username: r.json.username, password: PASSWORD, device: "laptop" });
    const list = (await api.get("/api/devices", token)).json;
    expect(list.map((d: any) => d.name)).toEqual(["phone", "laptop"]);
    expect(list[0].current).toBe(true);
    expect(list[1].current).toBe(false);
    // Revoke the laptop: its token dies, the phone's stays.
    expect((await api.post("/api/devices/revoke", { id: list[1].id }, token)).status).toBe(200);
    expect((await api.get("/api/state", second.json.token)).status).toBe(401);
    expect((await api.get("/api/state", token)).status).toBe(200);
    // Revoking someone else's device is a 404.
    const other = await makeUser(api);
    const mine = (await api.get("/api/devices", token)).json;
    expect((await api.post("/api/devices/revoke", { id: mine[0].id }, other.token)).status).toBe(404);
  });

  test("revoke-others keeps the current device and drops the rest", async () => {
    const u = await makeUser(api);
    const t2 = (await api.post("/api/login", { username: u.name, password: PASSWORD, device: "two" })).json.token;
    const t3 = (await api.post("/api/login", { username: u.name, password: PASSWORD, device: "three" })).json.token;
    const r = await api.post("/api/devices/revoke-others", {}, t2);
    expect(r.json.revoked).toBe(2);
    expect((await api.get("/api/state", u.token)).status).toBe(401);
    expect((await api.get("/api/state", t2)).status).toBe(200);
    expect((await api.get("/api/state", t3)).status).toBe(401);
  });

  test("delete account needs the typed username and then everything is gone", async () => {
    const u = await makeUser(api);
    const friend = await makeUser(api);
    await api.post("/api/chats", { username: friend.name }, u.token);
    const wrong = await api.raw("DELETE", "/api/account", { body: JSON.stringify({ username: "not-me" }), token: u.token });
    expect(wrong.status).toBe(400);
    const ok = await api.raw("DELETE", "/api/account", { body: JSON.stringify({ username: u.name.toUpperCase() }), token: u.token });
    expect(ok.status).toBe(200);
    expect((await api.get("/api/state", u.token)).status).toBe(401);
    expect((await api.post("/api/login", { username: u.name, password: PASSWORD })).status).toBe(401);
    // The name can be registered again.
    expect((await api.post("/api/register", { username: u.name, password: PASSWORD })).status).toBe(200);
  });

  test("settings round trip and validate", async () => {
    const u = await makeUser(api);
    expect((await api.get("/api/settings", u.token)).json).toEqual({ presence: true, read_receipts: true, typing: true });
    expect((await api.put("/api/settings", { presence: false, read_receipts: true, typing: false }, u.token)).status).toBe(200);
    expect((await api.get("/api/settings", u.token)).json).toEqual({ presence: false, read_receipts: true, typing: false });
    expect((await api.put("/api/settings", { presence: "no" }, u.token)).status).toBe(422);
  });

  test("presence off hides the user from peers", async () => {
    const a = await makeUser(api);
    const b = await makeUser(api);
    await api.post("/api/chats", { username: b.name }, a.token);
    await api.put("/api/settings", { presence: false, read_receipts: true, typing: true }, b.token);
    const ca = await connect(srv, a.token);
    // b connects but has presence off: a hears nothing.
    const cb = await connect(srv, b.token);
    await ca.s.none((x) => x.t === "Presence" && x.username === b.name);
    ca.s.close();
    cb.s.close();
  });
});
