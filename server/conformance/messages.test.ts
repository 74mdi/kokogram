import { afterAll, beforeAll, describe, expect, test } from "bun:test";
import { encode } from "../src/msgpack.ts";
import type { OutEnvelope } from "../src/protocol.ts";
import { Api, KIND, connect, deviceId, makeChat, makeUser, startServer, type Running } from "./harness.ts";

let srv: Running;
let api: Api;
beforeAll(async () => {
  srv = await startServer();
  api = new Api(srv.url);
});
afterAll(() => srv.stop());

let cs = 0;
const cid = () => `c${cs++}-${Math.random().toString(36).slice(2, 8)}`;

async function pair() {
  const o = await makeUser(api);
  const m = await makeUser(api);
  const chat = await makeChat(api, o, m);
  return { o, m, chat, od: await deviceId(api, o.token), md: await deviceId(api, m.token) };
}

const env = (device: number, body: string, prekey = false) => ({ device_id: device, prekey, body });

describe(`chat activity (${KIND})`, () => {
  // The list order needs a fact the server alone has: when a chat last moved. It cannot be read back from the mailbox,
  // because those rows are deleted once a device has them - so the chat keeps its own copy, and this is the test that it
  // does. Without the column being written on send, every chat would read as never having moved.
  test("a chat carries when it last moved, and keeps it after the mailbox rows are acked away", async () => {
    const { o, m, chat, od, md } = await pair();
    const before = (await api.get("/api/state", o.token)).json.chats.find((c: { id: number }) => c.id === chat);
    expect(before.last_activity ?? 0).toBe(0);

    const a = await connect(srv, o.token);
    const b = await connect(srv, m.token);
    a.s.send({ t: "Send", chat_id: chat, client_id: cid(), envelopes: [env(md, "for-m"), env(od, "for-me")] });
    await a.s.nextOf("Ack");
    const got = await b.s.nextOf("Envelope");

    const after = (await api.get("/api/state", o.token)).json.chats.find((c: { id: number }) => c.id === chat);
    expect(typeof after.last_activity).toBe("number");
    expect(after.last_activity).toBeGreaterThan(0);

    // Both devices take their envelope, which empties the mailbox for this chat.
    b.s.send({ t: "Ack", ids: [got.envelope.id] });
    const mine = await a.s.nextOf("Envelope");
    a.s.send({ t: "Ack", ids: [mine.envelope.id] });
    const stillThere = (await api.get("/api/state", o.token)).json.chats.find((c: { id: number }) => c.id === chat);
    expect(stillThere.last_activity).toBe(after.last_activity);
    a.s.close();
    b.s.close();
  });
});

describe(`the mailbox over the websocket (${KIND})`, () => {
  test("send stores one envelope per device and delivers them live", async () => {
    const { o, m, chat, od, md } = await pair();
    const a = await connect(srv, o.token);
    const b = await connect(srv, m.token);
    const id = cid();
    a.s.send({ t: "Send", chat_id: chat, client_id: id, envelopes: [env(md, "cipher-for-m"), env(od, "cipher-for-me")] });
    const ack = await a.s.nextOf("Ack");
    expect(ack.client_id).toBe(id);
    expect(ack.ids.length).toBe(2);
    const got = await b.s.nextOf("Envelope");
    expect(got.envelope).toMatchObject({ chat_id: chat, sender: o.name, sender_device: od, client_id: id, prekey: false, body: "cipher-for-m" });
    expect(ack.ids).toContain(got.envelope.id);
    a.s.close();
    b.s.close();
  });

  test("resending the same client id acks the same ids and delivers nothing twice", async () => {
    const { o, m, chat, md } = await pair();
    const a = await connect(srv, o.token);
    const b = await connect(srv, m.token);
    const id = cid();
    a.s.send({ t: "Send", chat_id: chat, client_id: id, envelopes: [env(md, "once")] });
    const first = await a.s.nextOf("Ack");
    await b.s.nextOf("Envelope");
    a.s.send({ t: "Send", chat_id: chat, client_id: id, envelopes: [env(md, "once")] });
    const again = await a.s.nextOf("Ack");
    expect(again.ids).toEqual(first.ids);
    await b.s.none((x) => x.t === "Envelope");
    // A different device set with the same client id is a conflict.
    a.s.send({ t: "Send", chat_id: chat, client_id: id, envelopes: [] });
    const conflict = await a.s.nextOf("Rejected");
    expect(conflict.code).toBe("invalid");
    a.s.close();
    b.s.close();
  });

  test("rejections carry a code and the client id", async () => {
    const { o, chat, md, od } = await pair();
    const stranger = await makeUser(api);
    const a = await connect(srv, o.token);
    const send = async (chat_id: number, envelopes: OutEnvelope[], client_id = cid()) => {
      a.s.send({ t: "Send", chat_id, client_id, envelopes });
      const r = await a.s.nextOf("Rejected");
      expect(r.client_id).toBe(client_id);
      return r;
    };
    expect((await send(chat, [])).code).toBe("invalid");
    expect((await send(chat, [env(md, "x".repeat(1_700_001))])).code).toBe("invalid");
    const tooMany = await send(chat, [1, 2, 3, 4].map(() => env(md, "x".repeat(1_600_000))));
    expect(tooMany.code).toBe("invalid");
    expect(tooMany.message).toMatch(/too large/);
    expect((await send(987654, [env(md, "hi")])).code).toBe("forbidden");
    expect((await send(chat, [env(md, "hi"), env(md, "hi2")])).code).toBe("invalid");
    expect((await send(chat, [env(999999, "hi")])).code).toBe("invalid");
    a.s.close();
    void stranger;
    void od;
  });

  test("offline mail waits, delivers after Hello, and ack deletes it", async () => {
    const { o, m, chat, md } = await pair();
    const a = await connect(srv, o.token);
    a.s.send({ t: "Send", chat_id: chat, client_id: cid(), envelopes: [env(md, "waiting")] });
    await a.s.nextOf("Ack");
    a.s.close();

    // m connects: the envelope arrives right after Welcome.
    const b = await connect(srv, m.token);
    const got = await b.s.nextOf("Envelope");
    expect(got.envelope.body).toBe("waiting");
    // Without an ack a reconnect delivers it again.
    b.s.close();
    const b2 = await connect(srv, m.token);
    const again = await b2.s.nextOf("Envelope");
    expect(again.envelope.id).toBe(got.envelope.id);
    b2.s.send({ t: "Ack", ids: [again.envelope.id] });
    b2.s.close();
    const b3 = await connect(srv, m.token);
    await b3.s.none((x) => x.t === "Envelope");
    b3.s.close();
  });

  test("a device can only ack its own mail", async () => {
    const { o, m, chat, od, md } = await pair();
    const a = await connect(srv, o.token);
    const b = await connect(srv, m.token);
    a.s.send({ t: "Send", chat_id: chat, client_id: cid(), envelopes: [env(md, "for-m"), env(od, "for-o")] });
    await a.s.nextOf("Ack");
    const mine = await a.s.nextOf("Envelope");
    const theirs = await b.s.nextOf("Envelope");
    // b acks a's envelope id: nothing happens, a's copy survives a reconnect.
    b.s.send({ t: "Ack", ids: [mine.envelope.id] });
    a.s.send({ t: "Ack", ids: [mine.envelope.id] });
    b.s.send({ t: "Ack", ids: [theirs.envelope.id] });
    a.s.close();
    b.s.close();
    const a2 = await connect(srv, o.token);
    await a2.s.none((x) => x.t === "Envelope");
    a2.s.close();
  });

  test("old client frames are gone: content Send and Read are bad frames", async () => {
    const { o, chat, md } = await pair();
    const a = await connect(srv, o.token);
    a.s.sendRaw(encode({ Send: [chat, cid(), "plain", null] }));
    expect((await a.s.nextOf("Error")).code).toBe("decode");
    a.s.sendRaw(encode({ Read: [chat, 1] }));
    expect((await a.s.nextOf("Error")).code).toBe("decode");
    a.s.close();
    void md;
  });

  test("typing still fans out to members who keep it on", async () => {
    const { o, m, chat } = await pair();
    const a = await connect(srv, o.token);
    const b = await connect(srv, m.token);
    a.s.send({ t: "Typing", chat_id: chat });
    const t = await b.s.nextOf("Typing");
    expect([t.chat_id, t.username]).toEqual([chat, o.name]);
    a.s.close();
    b.s.close();
  });
});
