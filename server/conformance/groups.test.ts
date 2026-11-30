import { afterAll, beforeAll, describe, expect, test } from "bun:test";
import { Api, KIND, connect, deviceId, makeUser, startServer, type Running } from "./harness.ts";

let srv: Running;
let api: Api;
beforeAll(async () => {
  srv = await startServer();
  api = new Api(srv.url);
});
afterAll(() => srv.stop());

const groupOf = async (token: string, id: number) => (await api.get("/api/state", token)).json.chats.find((c: any) => c.id === id);

describe(`groups (${KIND})`, () => {
  test("create, list for every member, send to every member device", async () => {
    const [o, a, b] = [await makeUser(api), await makeUser(api), await makeUser(api)];
    const made = await api.post("/api/groups", { name: "  trio ", members: [a.name, b.name] }, o.token);
    expect(made.status).toBe(200);
    const id = made.json.chat_id as number;
    for (const u of [o, a, b]) {
      const g = await groupOf(u.token, id);
      expect(g).toMatchObject({ kind: "group", peer: "trio", owner: o.name });
      expect([...g.members].sort()).toEqual([o.name, a.name, b.name].sort());
    }

    const ows = await connect(srv, o.token);
    const aws = await connect(srv, a.token);
    const bws = await connect(srv, b.token);
    ows.s.send({ t: "Send", chat_id: id, client_id: "g1", envelopes: [
      { device_id: await deviceId(api, a.token), prekey: false, body: "for-a" },
      { device_id: await deviceId(api, b.token), prekey: false, body: "for-b" },
    ] });
    expect((await ows.s.nextOf("Ack")).ids.length).toBe(2);
    expect((await aws.s.nextOf("Envelope")).envelope).toMatchObject({ chat_id: id, sender: o.name, body: "for-a" });
    expect((await bws.s.nextOf("Envelope")).envelope.body).toBe("for-b");
    for (const w of [ows, aws, bws]) w.s.close();
  });

  test("only the owner adds or removes, and a member can leave", async () => {
    const [o, a, b, c] = [await makeUser(api), await makeUser(api), await makeUser(api), await makeUser(api)];
    const id = (await api.post("/api/groups", { name: "g", members: [a.name] }, o.token)).json.chat_id as number;
    expect((await api.post(`/api/groups/${id}/members`, { username: b.name }, a.token)).status).toBe(403);
    expect((await api.post(`/api/groups/${id}/members`, { username: b.name }, o.token)).status).toBe(200);
    expect((await api.post(`/api/groups/${id}/members`, { username: b.name }, o.token)).status).toBe(409);
    expect((await api.post(`/api/groups/${id}/members`, { username: "nobody-here" }, o.token)).status).toBe(404);
    expect((await api.post(`/api/groups/${id}/members`, { username: c.name }, c.token)).status).toBe(404);
    expect((await api.del(`/api/groups/${id}/members/${b.name}`, a.token)).status).toBe(403);
    expect((await api.del(`/api/groups/${id}/members/${b.name}`, b.token)).status).toBe(200);
    expect(await groupOf(b.token, id)).toBeUndefined();
    expect((await api.del(`/api/groups/${id}/members/${a.name}`, o.token)).status).toBe(200);
    expect((await groupOf(o.token, id)).members).toEqual([o.name]);
    expect((await api.del(`/api/groups/${id}/members/${o.name}`, o.token)).status).toBe(403);
  });

  test("a removed member can no longer send or receive, and loses waiting mail", async () => {
    const [o, a] = [await makeUser(api), await makeUser(api)];
    const id = (await api.post("/api/groups", { name: "g", members: [a.name] }, o.token)).json.chat_id as number;
    const ad = await deviceId(api, a.token);
    const ows = await connect(srv, o.token);
    ows.s.send({ t: "Send", chat_id: id, client_id: "w1", envelopes: [{ device_id: ad, prekey: false, body: "waiting" }] });
    await ows.s.nextOf("Ack");
    expect((await api.del(`/api/groups/${id}/members/${a.name}`, o.token)).status).toBe(200);
    const aws = await connect(srv, a.token);
    await aws.s.none((x) => x.t === "Envelope");
    aws.s.send({ t: "Send", chat_id: id, client_id: "w2", envelopes: [{ device_id: ad, prekey: false, body: "x" }] });
    expect((await aws.s.nextOf("Rejected")).code).toBe("forbidden");
    ows.s.send({ t: "Send", chat_id: id, client_id: "w3", envelopes: [{ device_id: ad, prekey: false, body: "x" }] });
    expect((await ows.s.nextOf("Rejected")).code).toBe("invalid");
    ows.s.close();
    aws.s.close();
  });

  test("bad requests are refused", async () => {
    const [o, a] = [await makeUser(api), await makeUser(api)];
    expect((await api.post("/api/groups", { name: "", members: [a.name] }, o.token)).status).toBe(400);
    expect((await api.post("/api/groups", { name: "solo", members: [] }, o.token)).status).toBe(400);
    expect((await api.post("/api/groups", { name: "x", members: "a" }, o.token)).status).toBe(422);
    expect((await api.post("/api/groups", { name: "x".repeat(41), members: [a.name] }, o.token)).status).toBe(400);
    const many = [];
    for (let i = 0; i < 8; i++) many.push((await makeUser(api)).name);
    expect((await api.post("/api/groups", { name: "big", members: many }, o.token)).status).toBe(400);
    expect((await api.post("/api/groups", { name: "ok", members: [a.name] })).status).toBe(401);
  });
});
