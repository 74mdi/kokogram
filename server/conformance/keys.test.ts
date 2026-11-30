// Key-bundle endpoints: upload, claim, replenish, validation and blocking.
import { expect, test } from "bun:test";
import { randomBytes } from "node:crypto";
import { Api, makeUser, startServer, PASSWORD } from "./harness.ts";

const key = (bytes: number) => randomBytes(bytes).toString("base64");

function bundle(otkCount: number, firstId = 0) {
  return {
    identity_key: key(32),
    signing_key: key(32),
    signed_prekey: { id: 1, key: key(32), signature: key(64) },
    one_time_prekeys: Array.from({ length: otkCount }, (_, i) => ({ id: firstId + i, key: key(32) })),
  };
}

test("upload, fetch claims one-time prekeys in order", async () => {
  const s = await startServer();
  const api = new Api(s.url);
  const alice = await makeUser(api);
  const bob = await makeUser(api);

  const up = await api.put("/api/keys/bundle", bundle(3), alice.token);
  expect(up.status).toBe(200);

  const f1 = await api.get(`/api/keys/${alice.name}`, bob.token);
  expect(f1.status).toBe(200);
  expect(f1.json.devices.length).toBe(1);
  const d = f1.json.devices[0];
  expect(d.identity_key).toBeString();
  expect(d.signed_prekey.signature).toBeString();
  expect(d.one_time_prekey.id).toBe(0);

  // The claimed key is gone; the next fetch gets the next one.
  const f2 = await api.get(`/api/keys/${alice.name}`, bob.token);
  expect(f2.json.devices[0].one_time_prekey.id).toBe(1);

  const count = await api.get("/api/keys/count", alice.token);
  expect(count.json.count).toBe(1);

  await s.stop();
});

test("exhausted one-time prekeys fall back to the signed prekey", async () => {
  const s = await startServer();
  const api = new Api(s.url);
  const alice = await makeUser(api);
  const bob = await makeUser(api);
  await api.put("/api/keys/bundle", bundle(1), alice.token);

  const f1 = await api.get(`/api/keys/${alice.name}`, bob.token);
  expect(f1.json.devices[0].one_time_prekey).not.toBeNull();
  const f2 = await api.get(`/api/keys/${alice.name}`, bob.token);
  expect(f2.json.devices[0].one_time_prekey).toBeNull();

  await s.stop();
});

test("every device of a user shows up, self included", async () => {
  const s = await startServer();
  const api = new Api(s.url);
  const alice = await makeUser(api);
  const second = await api.post("/api/login", { username: alice.name, password: PASSWORD, device: "phone" });
  expect(second.status).toBe(200);

  await api.put("/api/keys/bundle", bundle(1), alice.token);
  await api.put("/api/keys/bundle", bundle(1), second.json.token);

  const f = await api.get(`/api/keys/${alice.name}`, alice.token);
  expect(f.status).toBe(200);
  expect(f.json.devices.length).toBe(2);

  await s.stop();
});

test("replenish adds keys and respects the server cap", async () => {
  const s = await startServer();
  const api = new Api(s.url);
  const alice = await makeUser(api);
  const bob = await makeUser(api);
  await api.put("/api/keys/bundle", bundle(2), alice.token);

  const add = await api.post("/api/keys/otks", { one_time_prekeys: [{ id: 7, key: key(32) }] }, alice.token);
  expect(add.status).toBe(200);
  const count = await api.get("/api/keys/count", alice.token);
  expect(count.json.count).toBe(3);

  // New keys are claimable after the old ones.
  await api.get(`/api/keys/${alice.name}`, bob.token);
  await api.get(`/api/keys/${alice.name}`, bob.token);
  const f3 = await api.get(`/api/keys/${alice.name}`, bob.token);
  expect(f3.json.devices[0].one_time_prekey.id).toBe(7);

  // The cap is 200 stored keys. All three were claimed above, so the
  // count starts at 0: 100 + 100 fits, one more does not.
  const flood = await api.post("/api/keys/otks", { one_time_prekeys: Array.from({ length: 100 }, (_, i) => ({ id: 100 + i, key: key(32) })) }, alice.token);
  expect(flood.status).toBe(200);
  const fill = await api.post("/api/keys/otks", { one_time_prekeys: Array.from({ length: 100 }, (_, i) => ({ id: 200 + i, key: key(32) })) }, alice.token);
  expect(fill.status).toBe(200);
  const over = await api.post("/api/keys/otks", { one_time_prekeys: [{ id: 999, key: key(32) }] }, alice.token);
  expect(over.status).toBe(400);

  await s.stop();
});

test("validation: shapes, sizes and auth", async () => {
  const s = await startServer();
  const api = new Api(s.url);
  const alice = await makeUser(api);

  expect((await api.get("/api/keys/count")).status).toBe(401);
  expect((await api.get(`/api/keys/${alice.name}`)).status).toBe(401);
  expect((await api.get("/api/keys/nobody-here", alice.token)).status).toBe(404);

  const badKey = bundle(1);
  badKey.identity_key = "not base64!!";
  expect((await api.put("/api/keys/bundle", badKey, alice.token)).status).toBe(422);

  const shortKey = bundle(1);
  shortKey.signed_prekey.key = key(16);
  expect((await api.put("/api/keys/bundle", shortKey, alice.token)).status).toBe(422);

  const noSpk = bundle(1) as Record<string, unknown>;
  delete noSpk.signed_prekey;
  expect((await api.put("/api/keys/bundle", noSpk, alice.token)).status).toBe(422);

  const tooMany = bundle(101);
  expect((await api.put("/api/keys/bundle", tooMany, alice.token)).status).toBe(422);

  const badId = bundle(1);
  badId.one_time_prekeys[0]!.id = -3;
  expect((await api.put("/api/keys/bundle", badId, alice.token)).status).toBe(422);

  await s.stop();
});

test("a block closes the key server both ways", async () => {
  const s = await startServer();
  const api = new Api(s.url);
  const alice = await makeUser(api);
  const bob = await makeUser(api);
  await api.put("/api/keys/bundle", bundle(1), alice.token);
  await api.put("/api/keys/bundle", bundle(1), bob.token);

  const before = await api.get(`/api/keys/${alice.name}`, bob.token);
  expect(before.status).toBe(200);

  await api.post(`/api/users/${alice.name}/block`, {}, bob.token);
  expect((await api.get(`/api/keys/${alice.name}`, bob.token)).status).toBe(403);
  expect((await api.get(`/api/keys/${bob.name}`, alice.token)).status).toBe(403);

  await api.post(`/api/users/${alice.name}/unblock`, {}, bob.token);
  expect((await api.get(`/api/keys/${alice.name}`, bob.token)).status).toBe(200);

  await s.stop();
});

test("device listing claims nothing and the device filter claims one", async () => {
  const s = await startServer();
  const api = new Api(s.url);
  const alice = await makeUser(api);
  const bob = await makeUser(api);
  const second = await api.post("/api/login", { username: alice.name, password: PASSWORD, device: "phone" });
  await api.put("/api/keys/bundle", bundle(2), alice.token);
  await api.put("/api/keys/bundle", bundle(2), second.json.token);

  const list = await api.get(`/api/keys/${alice.name}/devices`, bob.token);
  expect(list.status).toBe(200);
  expect(list.json.devices.length).toBe(2);
  expect(list.json.devices[0].one_time_prekey).toBeUndefined();
  expect((await api.get("/api/keys/count", alice.token)).json.count).toBe(2);
  expect((await api.get("/api/keys/count", second.json.token)).json.count).toBe(2);

  const one = await api.get(`/api/keys/${alice.name}?device=${list.json.devices[1].device_id}`, bob.token);
  expect(one.json.devices.length).toBe(1);
  expect(one.json.devices[0].device_id).toBe(list.json.devices[1].device_id);
  expect((await api.get("/api/keys/count", alice.token)).json.count).toBe(2);
  expect((await api.get("/api/keys/count", second.json.token)).json.count).toBe(1);

  expect((await api.get(`/api/keys/${alice.name}?device=abc`, bob.token)).status).toBe(422);
  await s.stop();
});
