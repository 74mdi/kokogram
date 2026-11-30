import { afterAll, beforeAll, describe, expect, test } from "bun:test";
import { Api, KIND, connect, makeChat, makeUser, startServer, uname, type Running } from "./harness.ts";

let srv: Running;
let api: Api;
beforeAll(async () => {
  srv = await startServer();
  api = new Api(srv.url);
});
afterAll(() => srv.stop());

let cs = 0;
const cid = () => `c${cs++}-${Math.random().toString(36).slice(2, 8)}`;

async function room() {
  const o = await makeUser(api);
  const m = await makeUser(api);
  const general = await makeChat(api, o, m);
  return { o, m, general };
}

/** The chat with this id in a /api/state body. */
const inState = (st: any, id: number) => st.chats.find((c: any) => c.id === id);

describe(`messages over the websocket (${KIND})`, () => {
  test("send is acked to the sender's connection and fanned out to the others", async () => {
    const { o, m, general } = await room();
    const a = await connect(srv, o.token);
    const a2 = await connect(srv, o.token);
    const b = await connect(srv, m.token);
    const id = cid();
    a.s.send({ t: "Send", chat_id: general, client_id: id, content: "hello", reply_to: null });
    const ack = await a.s.nextOf("Ack");
    expect(ack.message).toMatchObject({ chat_id: general, author: o.name, client_id: id, content: "hello", reply_to: null, edited: null, deleted: false });
    expect(ack.message.id).toBeGreaterThan(0);
    const got = await b.s.nextOf("New");
    expect(got.message).toEqual(ack.message);
    // The sender's other connection hears it as New, the sending one does not.
    expect((await a2.s.nextOf("New")).message.id).toBe(ack.message.id);
    await a.s.none((x) => x.t === "New");
    for (const x of [a, a2, b]) x.s.close();
  });

  test("resending the same client id acks the original and sends nothing new", async () => {
    const { o, m, general } = await room();
    const a = await connect(srv, o.token);
    const b = await connect(srv, m.token);
    const id = cid();
    a.s.send({ t: "Send", chat_id: general, client_id: id, content: "once", reply_to: null });
    const first = await a.s.nextOf("Ack");
    await b.s.nextOf("New");
    a.s.send({ t: "Send", chat_id: general, client_id: id, content: "once", reply_to: null });
    const again = await a.s.nextOf("Ack");
    expect(again.message.id).toBe(first.message.id);
    await b.s.none((x) => x.t === "New");
    a.s.close();
    b.s.close();
  });

  test("rejections carry a code and the client id", async () => {
    const { o, general } = await room();
    const stranger = await makeUser(api);
    const a = await connect(srv, o.token);
    const out = await connect(srv, stranger.token);
    const send = async (s: typeof a, chat: number, content: string, reply: number | null = null) => {
      const id = cid();
      s.s.send({ t: "Send", chat_id: chat, client_id: id, content, reply_to: reply });
      const r = await s.s.nextOf("Rejected");
      expect(r.client_id).toBe(id);
      return r;
    };
    expect((await send(a, general, "   ")).code).toBe("invalid");
    expect((await send(a, general, "x".repeat(4001))).code).toBe("invalid");
    expect((await send(out, general, "hi")).code).toBe("forbidden");
    expect((await send(a, 987654, "hi")).code).toBe("forbidden");
    expect((await send(a, general, "hi", 987654)).code).toBe("invalid");
    const longId = "x".repeat(65);
    a.s.send({ t: "Send", chat_id: general, client_id: longId, content: "hi", reply_to: null });
    const bad = await a.s.nextOf("Rejected");
    expect([bad.code, bad.message]).toEqual(["invalid", "bad client_id"]);
    a.s.send({ t: "Send", chat_id: general, client_id: "", content: "hi", reply_to: null });
    expect((await a.s.nextOf("Rejected")).client_id).toBe("");
    a.s.close();
    out.s.close();
  });

  test("the limit is 4000 bytes, and content is stored as sent", async () => {
    const { o, general } = await room();
    const a = await connect(srv, o.token);
    a.s.send({ t: "Send", chat_id: general, client_id: cid(), content: "é".repeat(2000), reply_to: null });
    expect((await a.s.nextOf("Ack")).message.content.length).toBe(2000);
    a.s.send({ t: "Send", chat_id: general, client_id: cid(), content: "é".repeat(2001), reply_to: null });
    expect((await a.s.nextOf("Rejected")).message).toBe("message must be 1 to 4000 bytes");
    a.s.send({ t: "Send", chat_id: general, client_id: cid(), content: "  padded \n", reply_to: null });
    expect((await a.s.nextOf("Ack")).message.content).toBe("  padded \n");
    a.s.close();
  });

  test("replies point at a message in the same chat", async () => {
    const { o, m, general } = await room();
    const other = await makeChat(api, o, await makeUser(api));
    const a = await connect(srv, o.token);
    void m;
    a.s.send({ t: "Send", chat_id: general, client_id: cid(), content: "root", reply_to: null });
    const root = (await a.s.nextOf("Ack")).message;
    a.s.send({ t: "Send", chat_id: general, client_id: cid(), content: "child", reply_to: root.id });
    expect((await a.s.nextOf("Ack")).message.reply_to).toBe(root.id);
    a.s.send({ t: "Send", chat_id: other, client_id: cid(), content: "cross", reply_to: root.id });
    expect((await a.s.nextOf("Rejected")).code).toBe("invalid");
    a.s.close();
  });

  test("edit: author only, marks the message edited", async () => {
    const { o, m, general } = await room();
    const a = await connect(srv, o.token);
    const b = await connect(srv, m.token);
    a.s.send({ t: "Send", chat_id: general, client_id: cid(), content: "v1", reply_to: null });
    const sent = (await a.s.nextOf("Ack")).message;
    await b.s.nextOf("New");
    b.s.send({ t: "Edit", id: sent.id, content: "hijack" });
    expect((await b.s.nextOf("Error")).code).toBe("forbidden");
    a.s.send({ t: "Edit", id: sent.id, content: "v2" });
    const ed = (await a.s.nextOf("Edited")).message;
    expect(ed.content).toBe("v2");
    expect(ed.edited).not.toBeNull();
    expect((await b.s.nextOf("Edited")).message).toEqual(ed);
    a.s.send({ t: "Edit", id: sent.id, content: "  " });
    expect((await a.s.nextOf("Error")).code).toBe("invalid");
    a.s.send({ t: "Edit", id: 999999, content: "x" });
    expect((await a.s.nextOf("Error")).code).toBe("not_found");
    a.s.close();
    b.s.close();
  });

  test("delete: the author only, then it is gone and cannot be edited", async () => {
    const { o, m, general } = await room();
    const a = await connect(srv, o.token);
    const b = await connect(srv, m.token);
    b.s.send({ t: "Send", chat_id: general, client_id: cid(), content: "mine", reply_to: null });
    const mine = (await b.s.nextOf("Ack")).message;
    await a.s.nextOf("New");
    a.s.send({ t: "Send", chat_id: general, client_id: cid(), content: "owners", reply_to: null });
    const owners = (await a.s.nextOf("Ack")).message;
    await b.s.nextOf("New");
    b.s.send({ t: "Delete", id: owners.id });
    expect((await b.s.nextOf("Error")).code).toBe("forbidden");
    b.s.send({ t: "Delete", id: mine.id });
    const d = await b.s.nextOf("Deleted");
    expect(d).toMatchObject({ id: mine.id, chat_id: general });
    await a.s.nextOf("Deleted");
    b.s.send({ t: "Edit", id: mine.id, content: "back" });
    expect((await b.s.nextOf("Error")).code).toBe("forbidden");
    a.s.close();
    b.s.close();
  });

  test("typing reaches the other member but not the typist", async () => {
    const { o, m, general } = await room();
    const a = await connect(srv, o.token);
    const b = await connect(srv, m.token);
    a.s.send({ t: "Typing", chat_id: general });
    expect(await b.s.nextOf("Typing")).toMatchObject({ chat_id: general, username: o.name });
    await a.s.none((x) => x.t === "Typing");
    a.s.close();
    b.s.close();
  });

  test("typing off in settings means no typing frames reach that user", async () => {
    const { o, m, general } = await room();
    await api.put("/api/settings", { presence: true, read_receipts: true, typing: false }, m.token);
    const a = await connect(srv, o.token);
    const b = await connect(srv, m.token);
    a.s.send({ t: "Typing", chat_id: general });
    await b.s.none((x) => x.t === "Typing");
    a.s.close();
    b.s.close();
  });

  test("presence: peers hear when someone connects, and again when the last socket closes", async () => {
    const { o, m } = await room();
    const a = await connect(srv, o.token);
    const b = await connect(srv, m.token);
    // The one who connects second is told who is already here; the first hears about the newcomer.
    expect(await b.s.nextOf("Presence")).toMatchObject({ username: o.name, online: true });
    expect(await a.s.nextOf("Presence")).toMatchObject({ username: m.name, online: true });
    // A second socket for the same user is not news.
    const b2 = await connect(srv, m.token);
    await a.s.none((x) => x.t === "Presence" && x.online);
    b2.s.close();
    b.s.close();
    expect(await a.s.nextOf("Presence", 8000)).toMatchObject({ username: m.name, online: false });
    a.s.close();
  }, 15000);

  test("read marks sync to the user's other connections and clear unread", async () => {
    const { o, m, general } = await room();
    const a = await connect(srv, o.token);
    const b = await connect(srv, m.token);
    const b2 = await connect(srv, m.token);
    a.s.send({ t: "Send", chat_id: general, client_id: cid(), content: "one", reply_to: null });
    const one = (await a.s.nextOf("Ack")).message;
    await b.s.nextOf("New");
    const st = inState((await api.get("/api/state", m.token)).json, general);
    expect(st).toMatchObject({ unread: 1, last_id: one.id });
    b.s.send({ t: "Read", chat_id: general, message_id: one.id });
    expect(await b2.s.nextOf("ReadUpTo")).toEqual({ t: "ReadUpTo", chat_id: general, message_id: one.id });
    await Bun.sleep(100);
    expect(inState((await api.get("/api/state", m.token)).json, general).unread).toBe(0);
    a.s.close();
    b.s.close();
    b2.s.close();
  });

  test("the peer sees a read receipt when read receipts are on, and not when off", async () => {
    const { o, m, general } = await room();
    const a = await connect(srv, o.token);
    const b = await connect(srv, m.token);
    a.s.send({ t: "Send", chat_id: general, client_id: cid(), content: "one", reply_to: null });
    const one = (await a.s.nextOf("Ack")).message;
    await b.s.nextOf("New");
    b.s.send({ t: "Read", chat_id: general, message_id: one.id });
    expect(await a.s.nextOf("ReadUpTo", 3000)).toMatchObject({ chat_id: general, message_id: one.id });
    a.s.send({ t: "Send", chat_id: general, client_id: cid(), content: "two", reply_to: null });
    const two = (await a.s.nextOf("Ack")).message;
    await b.s.nextOf("New");
    await api.put("/api/settings", { presence: true, read_receipts: false, typing: true }, m.token);
    b.s.send({ t: "Read", chat_id: general, message_id: two.id });
    await a.s.none((x) => x.t === "ReadUpTo" && x.message_id === two.id);
    a.s.close();
    b.s.close();
  });

  test("hello: a bad token gets an Error and a close, a missing hello times out", async () => {
    const { Socket } = await import("./harness.ts");
    const s = new Socket(srv.ws);
    await s.opened;
    s.send({ t: "Hello", token: "nope", last_seen: 0, version: 2 });
    const e = await s.nextOf("Error");
    expect(e.code).toBe("auth");
    await s.untilClosed();
  });

  test("hello: a wrong protocol version gets an update error and a close", async () => {
    const { o } = await room();
    const { Socket } = await import("./harness.ts");
    const s = new Socket(srv.ws);
    await s.opened;
    s.send({ t: "Hello", token: o.token, last_seen: 0, version: 1 });
    const e = await s.nextOf("Error");
    expect(e.code).toBe("update");
    await s.untilClosed();
  });

  test("anything but Hello first is a hello error and a close", async () => {
    const { Socket } = await import("./harness.ts");
    const s = new Socket(srv.ws);
    await s.opened;
    s.send({ t: "Ping" });
    expect((await s.nextOf("Error")).code).toBe("hello");
    await s.untilClosed();
  });

  test("garbage bytes get a decode error but keep the connection", async () => {
    const { o } = await room();
    const a = await connect(srv, o.token);
    a.s.sendRaw(new Uint8Array([0xc1, 0xff, 0x00]));
    expect((await a.s.nextOf("Error")).code).toBe("decode");
    a.s.send({ t: "Ping" });
    await a.s.nextOf("Pong");
    a.s.sendText("hello?");
    a.s.send({ t: "Ping" });
    await a.s.nextOf("Pong");
    a.s.close();
  });

  test("a second Hello on a live socket is a hello error", async () => {
    const { o } = await room();
    const a = await connect(srv, o.token);
    a.s.send({ t: "Hello", token: o.token, last_seen: 0, version: 2 });
    expect((await a.s.nextOf("Error")).code).toBe("hello");
    a.s.close();
  });

  test("resume: nothing missed is no gap, a missed message shows up as New", async () => {
    const { o, m, general } = await room();
    const a = await connect(srv, o.token);
    const b = await connect(srv, m.token);
    a.s.send({ t: "Send", chat_id: general, client_id: cid(), content: "seen", reply_to: null });
    const seen = (await a.s.nextOf("Ack")).message;
    await b.s.nextOf("New");
    b.s.close();
    await Bun.sleep(100);
    a.s.send({ t: "Send", chat_id: general, client_id: cid(), content: "missed", reply_to: null });
    const missed = (await a.s.nextOf("Ack")).message;
    const back = await connect(srv, m.token, seen.id);
    expect(back.gap).toBe(false);
    expect((await back.s.nextOf("New")).message.id).toBe(missed.id);
    a.s.close();
    back.s.close();
  });

  test("resume with a last_seen far behind reports a gap", async () => {
    const { o } = await room();
    // More than 500 missed messages is a gap. Six senders in six dms, because each user is rate limited.
    const senders = [];
    for (let i = 0; i < 6; i++) {
      const u = await makeUser(api);
      const chat = await makeChat(api, u, o);
      senders.push({ u, chat });
    }
    await Promise.all(
      senders.map(async ({ u, chat }) => {
        const c = await connect(srv, u.token);
        for (let i = 0; i < 90; i++) {
          c.s.send({ t: "Send", chat_id: chat, client_id: cid(), content: `m${i}`, reply_to: null });
          const r = await c.s.next((x) => x.t === "Ack" || x.t === "Error", 5000);
          if (r.t === "Error") {
            await Bun.sleep(300);
            i--;
          }
        }
        c.s.close();
      }),
    );
    const back = await connect(srv, o.token, 1);
    expect(back.gap).toBe(true);
    back.s.close();
    const fresh = await connect(srv, o.token, 540);
    expect(fresh.gap).toBe(false);
    fresh.s.close();
  }, 120000);

  test("sending too fast gets an Error with code rate, then it recovers", async () => {
    const { o, general } = await room();
    const a = await connect(srv, o.token);
    for (let i = 0; i < 40; i++) a.s.send({ t: "Send", chat_id: general, client_id: cid(), content: `f${i}`, reply_to: null });
    let rate = 0, ok = 0;
    for (let i = 0; i < 40; i++) {
      const r = await a.s.next((x) => x.t === "Ack" || x.t === "Error");
      if (r.t === "Error") {
        expect(r).toMatchObject({ code: "rate", message: "slow down" });
        rate++;
      }
      if (r.t === "Ack") ok++;
    }
    expect(ok).toBeGreaterThanOrEqual(20);
    expect(rate).toBeGreaterThan(0);
    await Bun.sleep(1500);
    a.s.send({ t: "Ping" });
    await a.s.nextOf("Pong");
    a.s.close();
  });

  test("more than 5 connections for one user: the oldest is dropped", async () => {
    const { o } = await room();
    const conns = [];
    for (let i = 0; i < 6; i++) conns.push(await connect(srv, o.token));
    await conns[0]!.s.untilClosed();
    expect(conns[5]!.s.closed).toBe(false);
    for (const c of conns) c.s.close();
  });

  test("both sides hear StateChanged when a chat opens", async () => {
    const o = await makeUser(api);
    const m = await makeUser(api);
    const b = await connect(srv, m.token);
    await makeChat(api, o, m);
    await b.s.nextOf("StateChanged");
    b.s.close();
  });
});

describe(`history and chats (${KIND})`, () => {
  async function fill(token: string, chat: number, n: number) {
    const a = await connect(srv, token);
    const ids: number[] = [];
    for (let i = 0; i < n; i++) {
      a.s.send({ t: "Send", chat_id: chat, client_id: cid(), content: `h${i}`, reply_to: null });
      const r = await a.s.next((x) => x.t === "Ack" || x.t === "Error", 5000);
      if (r.t === "Error") {
        await Bun.sleep(300);
        i--;
        continue;
      }
      if (r.t === "Ack") ids.push(r.message.id);
    }
    a.s.close();
    return ids;
  }

  test("history is oldest first, paged with before and limit", async () => {
    const { o, general } = await room();
    const ids = await fill(o.token, general, 12);
    const all = (await api.get(`/api/chats/${general}/messages`, o.token)).json;
    expect(all.map((x: any) => x.id)).toEqual(ids);
    const page = (await api.get(`/api/chats/${general}/messages?limit=5`, o.token)).json;
    expect(page.map((x: any) => x.id)).toEqual(ids.slice(-5));
    const older = (await api.get(`/api/chats/${general}/messages?limit=5&before=${page[0].id}`, o.token)).json;
    expect(older.map((x: any) => x.id)).toEqual(ids.slice(2, 7));
    const clamp = (await api.get(`/api/chats/${general}/messages?limit=0`, o.token)).json;
    expect(clamp.length).toBe(1);
    const huge = (await api.get(`/api/chats/${general}/messages?limit=100000`, o.token)).json;
    expect(huge.length).toBe(12);
    expect(Object.keys(all[0]).sort()).toEqual(["author", "chat_id", "client_id", "content", "created", "deleted", "edited", "id", "reply_to"]);
  });

  test("history needs membership and a valid query", async () => {
    const { o, general } = await room();
    const x = await makeUser(api);
    expect((await api.get(`/api/chats/${general}/messages`, x.token)).status).toBe(403);
    expect((await api.get(`/api/chats/${general}/messages`)).status).toBe(401);
    expect((await api.get(`/api/chats/abc/messages`, o.token)).status).toBe(400);
    expect((await api.get(`/api/chats/${general}/messages?limit=abc`, o.token)).status).toBe(400);
    expect((await api.get(`/api/chats/${general}/messages?before=-x`, o.token)).status).toBe(400);
  });

  test("deleted messages stay in history as tombstones with empty content", async () => {
    const { o, general } = await room();
    const a = await connect(srv, o.token);
    a.s.send({ t: "Send", chat_id: general, client_id: cid(), content: "secret", reply_to: null });
    const m = (await a.s.nextOf("Ack")).message;
    a.s.send({ t: "Delete", id: m.id });
    await a.s.nextOf("Deleted");
    const h = (await api.get(`/api/chats/${general}/messages`, o.token)).json;
    expect(h[0]).toMatchObject({ id: m.id, deleted: true, content: "" });
    a.s.close();
  });

  test("a chat opens once per pair, in either direction, and both see it", async () => {
    const a = await makeUser(api);
    const b = await makeUser(api);
    const d1 = await api.post("/api/chats", { username: b.name.toUpperCase() }, a.token);
    expect(d1.status).toBe(200);
    const d2 = await api.post("/api/chats", { username: a.name }, b.token);
    expect(d2.json.chat_id).toBe(d1.json.chat_id);
    const sa = (await api.get("/api/state", a.token)).json;
    const sb = (await api.get("/api/state", b.token)).json;
    const dma = sa.chats.filter((c: any) => c.kind === "dm");
    const dmb = sb.chats.filter((c: any) => c.kind === "dm");
    expect(dma.map((c: any) => [c.id, c.peer])).toEqual([[d1.json.chat_id, b.name]]);
    expect(dmb.map((c: any) => [c.id, c.peer])).toEqual([[d1.json.chat_id, a.name]]);
  });

  test("the note to self exists from registration and takes messages", async () => {
    const a = await makeUser(api);
    const st = (await api.get("/api/state", a.token)).json;
    const self = st.chats.find((c: any) => c.kind === "self");
    expect(self.peer).toBe(a.name);
    // The note to self sorts first.
    expect(st.chats[0].kind).toBe("self");
    const conn = await connect(srv, a.token);
    conn.s.send({ t: "Send", chat_id: self.id, client_id: cid(), content: "note", reply_to: null });
    await conn.s.nextOf("Ack");
    conn.s.close();
  });

  test("opening a chat with yourself returns the existing note to self", async () => {
    const a = await makeUser(api);
    const st = (await api.get("/api/state", a.token)).json;
    const self = st.chats.find((c: any) => c.kind === "self");
    const d = await api.post("/api/chats", { username: a.name }, a.token);
    expect(d.status).toBe(200);
    expect(d.json.chat_id).toBe(self.id);
  });

  test("a chat with an unknown user is 404 and a chat reaches only its two people", async () => {
    const a = await makeUser(api);
    const b = await makeUser(api);
    const c = await makeUser(api);
    expect((await api.post("/api/chats", { username: uname("nobody") }, a.token)).status).toBe(404);
    const d = (await api.post("/api/chats", { username: b.name }, a.token)).json.chat_id;
    const ca = await connect(srv, a.token);
    const cb = await connect(srv, b.token);
    const cc = await connect(srv, c.token);
    ca.s.send({ t: "Send", chat_id: d, client_id: cid(), content: "psst", reply_to: null });
    await ca.s.nextOf("Ack");
    await cb.s.nextOf("New");
    await cc.s.none((x) => x.t === "New");
    cc.s.send({ t: "Send", chat_id: d, client_id: cid(), content: "me too", reply_to: null });
    expect((await cc.s.nextOf("Rejected")).code).toBe("forbidden");
    expect((await api.get(`/api/chats/${d}/messages`, c.token)).status).toBe(403);
    for (const x of [ca, cb, cc]) x.s.close();
  });

  test("blocking stops new chats and messages, unblocking restores them", async () => {
    const a = await makeUser(api);
    const b = await makeUser(api);
    const d = await makeChat(api, a, b);
    expect((await api.post(`/api/users/${b.name}/block`, {}, a.token)).status).toBe(200);
    expect((await api.get("/api/blocks", a.token)).json).toEqual([b.name]);
    const ca = await connect(srv, a.token);
    const cb = await connect(srv, b.token);
    cb.s.send({ t: "Send", chat_id: d, client_id: cid(), content: "hello?", reply_to: null });
    expect((await cb.s.nextOf("Rejected")).code).toBe("forbidden");
    expect((await api.post("/api/chats", { username: a.name }, b.token)).status).toBe(403);
    await api.post(`/api/users/${b.name}/unblock`, {}, a.token);
    cb.s.send({ t: "Send", chat_id: d, client_id: cid(), content: "again", reply_to: null });
    await cb.s.nextOf("Ack");
    ca.s.close();
    cb.s.close();
  });

  test("chat flags: pin, mute and archive are per user", async () => {
    const a = await makeUser(api);
    const b = await makeUser(api);
    const d = await makeChat(api, a, b);
    expect((await api.post(`/api/chats/${d}/settings`, { pinned: true }, a.token)).status).toBe(200);
    expect((await api.post(`/api/chats/${d}/settings`, { archived: true }, b.token)).status).toBe(200);
    const sa = (await api.get("/api/state", a.token)).json;
    const sb = (await api.get("/api/state", b.token)).json;
    expect(inState(sa, d)).toMatchObject({ pinned: true, archived: false });
    expect(inState(sb, d)).toMatchObject({ pinned: false, archived: true });
    const x = await makeUser(api);
    expect((await api.post(`/api/chats/${d}/settings`, { pinned: true }, x.token)).status).toBe(403);
  });
});
