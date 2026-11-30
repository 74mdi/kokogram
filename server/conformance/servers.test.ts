import { afterAll, beforeAll, describe, expect, test } from "bun:test";
import { Api, KIND, invite, makeServer, makeUser, startServer, uname, type Running } from "./harness.ts";

let srv: Running;
let api: Api;
beforeAll(async () => {
  srv = await startServer();
  api = new Api(srv.url);
});
afterAll(() => srv.stop());

describe(`servers and channels (${KIND})`, () => {
  test("a new server has #general and its creator as owner", async () => {
    const o = await makeUser(api);
    const { sid } = await makeServer(api, o, "  Home Base  ");
    const st = (await api.get("/api/state", o.token)).json;
    expect(st.servers).toHaveLength(1);
    const s = st.servers[0];
    expect(s.id).toBe(sid);
    expect(s.name).toBe("Home Base");
    expect(s.role).toBe("Owner");
    expect(s.members).toEqual([[o.name, "Owner"]]);
    expect(s.icon).toBeNull();
    expect(s.categories).toEqual([]);
    expect(s.channels).toHaveLength(1);
    expect(s.channels[0]).toMatchObject({ server_id: sid, name: "general", unread: 0, last_id: 0, category: null });
  });

  test.each([[""], ["   "], ["x".repeat(49)], ["bad\u0007name"]])("server name %p is rejected", async (name) => {
    const o = await makeUser(api);
    const r = await api.post("/api/servers", { name }, o.token);
    expect(r.status).toBe(400);
    expect(r.json).toEqual({ error: "name must be 1 to 48 characters" });
  });

  test("a 48 character name is fine, counted in characters", async () => {
    const o = await makeUser(api);
    expect((await api.post("/api/servers", { name: "é".repeat(48) }, o.token)).status).toBe(200);
  });

  test("invite codes are 12 hex digits and join adds a plain member", async () => {
    const o = await makeUser(api);
    const m = await makeUser(api);
    const { sid } = await makeServer(api, o);
    const c = await api.post(`/api/servers/${sid}/invites`, {}, o.token);
    expect(c.json.code).toMatch(/^[0-9a-f]{12}$/);
    const j = await api.post("/api/join", { code: `  ${c.json.code}  ` }, m.token);
    expect(j.status).toBe(200);
    expect(j.json).toEqual({ server_id: sid });
    const st = (await api.get("/api/state", m.token)).json.servers[0];
    expect(st.role).toBe("Member");
    expect(st.members.map((x: any) => x[0]).sort()).toEqual([o.name, m.name].sort());
    // Owner listed first (ordered by role, then name).
    expect(st.members[0]).toEqual([o.name, "Owner"]);
  });

  test("joining twice is harmless and an unknown code is 404", async () => {
    const o = await makeUser(api);
    const m = await makeUser(api);
    const { sid } = await makeServer(api, o);
    const code = (await api.post(`/api/servers/${sid}/invites`, {}, o.token)).json.code;
    expect((await api.post("/api/join", { code }, m.token)).status).toBe(200);
    expect((await api.post("/api/join", { code }, m.token)).status).toBe(200);
    expect((await api.post("/api/join", { code: "ffffffffffff" }, m.token)).status).toBe(404);
  });

  test("only members can make invites", async () => {
    const o = await makeUser(api);
    const x = await makeUser(api);
    const { sid } = await makeServer(api, o);
    expect((await api.post(`/api/servers/${sid}/invites`, {}, x.token)).status).toBe(403);
    expect((await api.post(`/api/servers/999999/invites`, {}, x.token)).status).toBe(403);
  });

  test("members leave, the owner cannot", async () => {
    const o = await makeUser(api);
    const m = await makeUser(api);
    const { sid } = await makeServer(api, o);
    await invite(api, o, sid, m);
    const bad = await api.post(`/api/servers/${sid}/leave`, {}, o.token);
    expect(bad.status).toBe(400);
    expect(bad.json).toEqual({ error: "the owner cannot leave" });
    expect((await api.post(`/api/servers/${sid}/leave`, {}, m.token)).status).toBe(200);
    expect((await api.get("/api/state", m.token)).json.servers).toEqual([]);
    expect((await api.post(`/api/servers/${sid}/leave`, {}, m.token)).status).toBe(403);
  });

  test("only the owner deletes a server, by typing its name, and everything goes", async () => {
    const o = await makeUser(api);
    const m = await makeUser(api);
    const { sid, general } = await makeServer(api, o, "doomed");
    await invite(api, o, sid, m);
    await api.post(`/api/channels/${general}/messages`, { client_id: "c1", content: "hi" }, o.token);
    const url = `/api/servers/${sid}/delete`;
    expect((await api.post(url, { name: "doomed" }, m.token)).status).toBe(403);
    const wrong = await api.post(url, { name: "Doomed" }, o.token);
    expect(wrong.status).toBe(400);
    expect(wrong.json).toEqual({ error: "the name does not match" });
    expect((await api.post(url, { name: "doomed" }, o.token)).status).toBe(200);
    for (const u of [o, m]) expect((await api.get("/api/state", u.token)).json.servers).toEqual([]);
    expect((await api.post(url, { name: "doomed" }, o.token)).status).toBe(403);
  });

  test("channels: names are lowercased with dashes, members cannot create", async () => {
    const o = await makeUser(api);
    const m = await makeUser(api);
    const { sid } = await makeServer(api, o);
    await invite(api, o, sid, m);
    const r = await api.post(`/api/servers/${sid}/channels`, { name: "Dev Talk Room" }, o.token);
    expect(r.status).toBe(200);
    const st = (await api.get("/api/state", m.token)).json.servers[0];
    expect(st.channels.map((c: any) => c.name)).toEqual(["general", "dev-talk-room"]);
    expect((await api.post(`/api/servers/${sid}/channels`, { name: "x" }, m.token)).status).toBe(403);
    expect((await api.post(`/api/servers/${sid}/channels`, { name: " " }, o.token)).status).toBe(400);
  });

  test("a server holds at most 50 channels", async () => {
    const o = await makeUser(api);
    const { sid } = await makeServer(api, o);
    // The API rate limit is 40 requests of burst, so go through the websocket-free path in two accounts' worth of waiting.
    let made = 1;
    let last = 200;
    for (let i = 0; made < 50 && last === 200; i++) {
      last = (await api.post(`/api/servers/${sid}/channels`, { name: `c${i}` }, o.token)).status;
      if (last === 429) {
        await Bun.sleep(1200);
        last = 200;
        i--;
        continue;
      }
      if (last === 200) made++;
    }
    expect(made).toBe(50);
    await Bun.sleep(1200);
    const r = await api.post(`/api/servers/${sid}/channels`, { name: "one-too-many" }, o.token);
    expect(r.status).toBe(400);
    expect(r.json).toEqual({ error: "channel limit reached (50)" });
  }, 30000);

  test("rename and delete channels, a server keeps one", async () => {
    const o = await makeUser(api);
    const m = await makeUser(api);
    const { sid, general } = await makeServer(api, o);
    await invite(api, o, sid, m);
    const dev = (await api.post(`/api/servers/${sid}/channels`, { name: "dev" }, o.token)).json.channel_id;
    expect((await api.post(`/api/channels/${dev}/rename`, { name: "x" }, m.token)).status).toBe(403);
    expect((await api.post(`/api/channels/${dev}/delete`, {}, m.token)).status).toBe(403);
    expect((await api.post(`/api/channels/${dev}/rename`, { name: "Dev Talk" }, o.token)).status).toBe(200);
    expect((await api.get("/api/state", m.token)).json.servers[0].channels.map((c: any) => c.name)).toContain("dev-talk");
    expect((await api.post(`/api/channels/${dev}/rename`, { name: "  " }, o.token)).status).toBe(400);
    expect((await api.post(`/api/channels/${dev}/delete`, {}, o.token)).status).toBe(200);
    const last = await api.post(`/api/channels/${general}/delete`, {}, o.token);
    expect(last.status).toBe(400);
    expect(last.json).toEqual({ error: "a server needs at least one channel" });
    expect((await api.post(`/api/channels/424242/delete`, {}, o.token)).status).toBe(404);
  });

  test("deleting a channel removes its messages from history", async () => {
    const o = await makeUser(api);
    const { sid } = await makeServer(api, o);
    const dev = (await api.post(`/api/servers/${sid}/channels`, { name: "dev" }, o.token)).json.channel_id;
    await api.post(`/api/channels/${dev}/delete`, {}, o.token);
    expect((await api.get(`/api/channels/${dev}/messages`, o.token)).status).toBe(403);
  });

  test("server settings: rename, icon set and clear, members forbidden", async () => {
    const o = await makeUser(api);
    const m = await makeUser(api);
    const { sid } = await makeServer(api, o, "Home");
    await invite(api, o, sid, m);
    const icon = { letter: "H", font: "serif", fg: "#ffffff", bg: "#224466" };
    expect((await api.post(`/api/servers/${sid}/settings`, { name: "Hacked" }, m.token)).status).toBe(403);
    expect((await api.post(`/api/servers/${sid}/settings`, { name: "Casa", icon }, o.token)).status).toBe(200);
    let s = (await api.get("/api/state", m.token)).json.servers[0];
    expect(s.name).toBe("Casa");
    expect(s.icon).toEqual(icon);
    // Absent icon leaves it alone; a name alone keeps it.
    await api.post(`/api/servers/${sid}/settings`, { name: "Casa 2" }, o.token);
    s = (await api.get("/api/state", m.token)).json.servers[0];
    expect(s.name).toBe("Casa 2");
    expect(s.icon).toEqual(icon);
    // null clears.
    await api.post(`/api/servers/${sid}/settings`, { icon: null }, o.token);
    s = (await api.get("/api/state", m.token)).json.servers[0];
    expect(s.icon).toBeNull();
    expect(s.name).toBe("Casa 2");
  });

  test.each([
    [{ letter: "", font: "sans", fg: "#ffffff", bg: "#000000" }, "icon letter must be one visible character"],
    [{ letter: "HH", font: "sans", fg: "#ffffff", bg: "#000000" }, "icon letter must be one visible character"],
    [{ letter: " ", font: "sans", fg: "#ffffff", bg: "#000000" }, "icon letter must be one visible character"],
    [{ letter: "H", font: "comic", fg: "#ffffff", bg: "#000000" }, "unknown icon font"],
    [{ letter: "H", font: "sans", fg: "red", bg: "#000000" }, "icon colors must look like #rrggbb"],
    [{ letter: "H", font: "sans", fg: "#ffffff", bg: "#00000" }, "icon colors must look like #rrggbb"],
  ])("invalid icon %p is a 400", async (icon, msg) => {
    const o = await makeUser(api);
    const { sid } = await makeServer(api, o);
    const r = await api.post(`/api/servers/${sid}/settings`, { icon }, o.token);
    expect(r.status).toBe(400);
    expect(r.json).toEqual({ error: msg });
  });

  test("an icon with a missing field is a 422 and an astral letter counts as one character", async () => {
    const o = await makeUser(api);
    const { sid } = await makeServer(api, o);
    expect((await api.post(`/api/servers/${sid}/settings`, { icon: { letter: "H" } }, o.token)).status).toBe(422);
    const ok = await api.post(`/api/servers/${sid}/settings`, { icon: { letter: "😀", font: "mono", fg: "#aabbcc", bg: "#DDEEFF" } }, o.token);
    expect(ok.status).toBe(200);
  });

  test("categories: create, rename, move channels, delete keeps channels", async () => {
    const o = await makeUser(api);
    const m = await makeUser(api);
    const { sid, general } = await makeServer(api, o);
    await invite(api, o, sid, m);
    expect((await api.post(`/api/servers/${sid}/categories`, { name: "Text" }, m.token)).status).toBe(403);
    const cat = (await api.post(`/api/servers/${sid}/categories`, { name: "Text" }, o.token)).json.category_id;
    expect((await api.post(`/api/channels/${general}/category`, { category: cat }, o.token)).status).toBe(200);
    let s = (await api.get("/api/state", m.token)).json.servers[0];
    expect(s.categories).toEqual([{ id: cat, name: "Text" }]);
    expect(s.channels[0].category).toBe(cat);
    expect((await api.post(`/api/categories/${cat}/rename`, { name: "Chat" }, m.token)).status).toBe(403);
    expect((await api.post(`/api/categories/${cat}/rename`, { name: "Chat" }, o.token)).status).toBe(200);
    s = (await api.get("/api/state", o.token)).json.servers[0];
    expect(s.categories[0].name).toBe("Chat");
    expect((await api.post(`/api/channels/${general}/category`, { category: null }, o.token)).status).toBe(200);
    expect((await api.get("/api/state", o.token)).json.servers[0].channels[0].category).toBeNull();
    await api.post(`/api/channels/${general}/category`, { category: cat }, o.token);
    expect((await api.post(`/api/categories/${cat}/delete`, {}, o.token)).status).toBe(200);
    s = (await api.get("/api/state", o.token)).json.servers[0];
    expect(s.categories).toEqual([]);
    expect(s.channels[0].category).toBeNull();
    expect((await api.post(`/api/categories/${cat}/delete`, {}, o.token)).status).toBe(404);
  });

  test("a channel cannot go under another server's category", async () => {
    const o = await makeUser(api);
    const { sid: a, general } = await makeServer(api, o, "a");
    const { sid: b } = await makeServer(api, o, "b");
    void a;
    const cat = (await api.post(`/api/servers/${b}/categories`, { name: "other" }, o.token)).json.category_id;
    const r = await api.post(`/api/channels/${general}/category`, { category: cat }, o.token);
    expect(r.status).toBe(400);
    expect(r.json).toEqual({ error: "category is not in this server" });
  });

  test("at most 20 categories", async () => {
    const o = await makeUser(api);
    const { sid } = await makeServer(api, o);
    for (let i = 0; i < 20; i++) {
      const r = await api.post(`/api/servers/${sid}/categories`, { name: `c${i}` }, o.token);
      expect(r.status).toBe(200);
    }
    const r = await api.post(`/api/servers/${sid}/categories`, { name: "extra" }, o.token);
    expect(r.status).toBe(400);
    expect(r.json).toEqual({ error: "category limit reached (20)" });
  });

  test("roles: only the owner promotes and demotes", async () => {
    const o = await makeUser(api);
    const a = await makeUser(api);
    const m = await makeUser(api);
    const { sid } = await makeServer(api, o);
    await invite(api, o, sid, a);
    await invite(api, o, sid, m);
    expect((await api.post(`/api/servers/${sid}/members/${a.name}/role`, { role: "admin" }, o.token)).status).toBe(200);
    expect((await api.get("/api/state", a.token)).json.servers[0].role).toBe("Admin");
    // An admin cannot change roles.
    expect((await api.post(`/api/servers/${sid}/members/${m.name}/role`, { role: "admin" }, a.token)).status).toBe(403);
    // The owner's role cannot be changed, nor can anyone be made owner.
    expect((await api.post(`/api/servers/${sid}/members/${o.name}/role`, { role: "member" }, o.token)).status).toBe(404);
    const bad = await api.post(`/api/servers/${sid}/members/${m.name}/role`, { role: "owner" }, o.token);
    expect(bad.status).toBe(400);
    expect(bad.json).toEqual({ error: "role must be admin or member" });
    expect((await api.post(`/api/servers/${sid}/members/${a.name}/role`, { role: "member" }, o.token)).status).toBe(200);
    expect((await api.post(`/api/servers/${sid}/members/nobody-here/role`, { role: "admin" }, o.token)).status).toBe(404);
  });

  test("admins can create channels, members cannot", async () => {
    const o = await makeUser(api);
    const a = await makeUser(api);
    const { sid } = await makeServer(api, o);
    await invite(api, o, sid, a);
    expect((await api.post(`/api/servers/${sid}/channels`, { name: "x" }, a.token)).status).toBe(403);
    await api.post(`/api/servers/${sid}/members/${a.name}/role`, { role: "admin" }, o.token);
    expect((await api.post(`/api/servers/${sid}/channels`, { name: "x" }, a.token)).status).toBe(200);
  });

  test("kick: owner removes anyone, admin only members, nobody removes the owner", async () => {
    const o = await makeUser(api);
    const a = await makeUser(api);
    const a2 = await makeUser(api);
    const m = await makeUser(api);
    const { sid } = await makeServer(api, o);
    for (const u of [a, a2, m]) await invite(api, o, sid, u);
    for (const u of [a, a2]) await api.post(`/api/servers/${sid}/members/${u.name}/role`, { role: "admin" }, o.token);
    expect((await api.del(`/api/servers/${sid}/members/${a2.name}`, a.token)).status).toBe(403);
    expect((await api.del(`/api/servers/${sid}/members/${o.name}`, a.token)).status).toBe(403);
    expect((await api.del(`/api/servers/${sid}/members/${a.name}`, m.token)).status).toBe(403);
    expect((await api.del(`/api/servers/${sid}/members/${m.name}`, a.token)).status).toBe(200);
    expect((await api.get("/api/state", m.token)).json.servers).toEqual([]);
    expect((await api.del(`/api/servers/${sid}/members/${a2.name}`, o.token)).status).toBe(200);
    expect((await api.del(`/api/servers/${sid}/members/${o.name}`, o.token)).status).toBe(403);
    expect((await api.del(`/api/servers/${sid}/members/${m.name}`, o.token)).status).toBe(404);
    expect((await api.del(`/api/servers/${sid}/members/${uname("ghost")}`, o.token)).status).toBe(404);
  });

  test("member info shows role, join time, message count and online state", async () => {
    const o = await makeUser(api);
    const m = await makeUser(api);
    const { sid, general } = await makeServer(api, o);
    await invite(api, o, sid, m);
    const before = (await api.get(`/api/servers/${sid}/members/${m.name.toUpperCase()}`, o.token)).json;
    expect(before).toMatchObject({ username: m.name, role: "member", messages: 0, online: false });
    expect(typeof before.joined).toBe("number");
    expect(typeof before.account_created).toBe("number");
    expect(Object.keys(before).sort()).toEqual(["account_created", "joined", "messages", "online", "role", "username"]);
    const owner = (await api.get(`/api/servers/${sid}/members/${o.name}`, m.token)).json;
    expect(owner.role).toBe("owner");
    void general;
  });

  test("member info needs membership and an existing member", async () => {
    const o = await makeUser(api);
    const x = await makeUser(api);
    const { sid } = await makeServer(api, o);
    expect((await api.get(`/api/servers/${sid}/members/${o.name}`, x.token)).status).toBe(403);
    expect((await api.get(`/api/servers/${sid}/members/${x.name}`, o.token)).status).toBe(404);
  });

  test("user search is a literal, case-insensitive prefix with a limit of 8", async () => {
    const o = await makeUser(api);
    const p = uname("srch");
    for (const suffix of ["a", "b", "c"]) await api.post("/api/register", { username: p + suffix, password: "password1" });
    const r = await api.get(`/api/users?q=${encodeURIComponent("@" + p.toUpperCase())}`, o.token);
    expect(r.json).toEqual([p + "a", p + "b", p + "c"]);
    expect((await api.get(`/api/users?q=${encodeURIComponent("zz-nobody-zz")}`, o.token)).json).toEqual([]);
    const wild = await api.get(`/api/users?q=${encodeURIComponent("%")}`, o.token);
    expect(wild.json).toEqual([]);
    const all = await api.get("/api/users", o.token);
    expect(all.json.length).toBeLessThanOrEqual(8);
    expect((await api.get("/api/users")).status).toBe(401);
  });

  test("a user can be in several servers, listed in creation order", async () => {
    const o = await makeUser(api);
    const a = await makeServer(api, o, "one");
    const b = await makeServer(api, o, "two");
    const st = (await api.get("/api/state", o.token)).json;
    expect(st.servers.map((s: any) => s.id)).toEqual([a.sid, b.sid]);
  });
});
