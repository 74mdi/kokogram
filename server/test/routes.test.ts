import { describe, expect, it } from "bun:test";
import { App, handleRest } from "../src/app.ts";
import { Db } from "../src/db.ts";
import { decodeServer } from "../src/protocol.ts";

/// A route-level harness: a request in, a response out, and the sockets a frame would have reached. The suite had no way
/// to ask a question about a route before this, which is why the notification a waiting row depends on went out for
/// chats, groups, blocks and settings and not for a device appearing - it was found on an emulator, sixty seconds at a
/// time, instead of here.
function harness() {
  const db = new Db(":memory:");
  const app = new App(db, { regBurst: 1000 });
  const call = async (method: string, path: string, body?: unknown, token?: string): Promise<{ status: number; body: any }> => {
    const headers: Record<string, string> = {};
    if (body !== undefined) headers["content-type"] = "application/json";
    if (token) headers.authorization = `Bearer ${token}`;
    const req = new Request(`http://test${path}`, { method, headers, body: body === undefined ? undefined : JSON.stringify(body) });
    const res = await handleRest(app, req, null);
    const text = await res.text();
    return { status: res.status, body: text ? JSON.parse(text) : null };
  };
  return { db, app, call };
}

/// A socket that records what it is sent, so a test can say which frames a user would have received.
function watch(app: App, uid: number, device: number) {
  const frames: string[] = [];
  app.hub.register(uid, device, {
    send(frame: Uint8Array) {
      frames.push(decodeServer(frame)?.t ?? "undecodable");
      return 1;
    },
    getBufferedAmount: () => 0,
    close() {},
  });
  return frames;
}

const key = (bytes: number) => Buffer.alloc(bytes, 7).toString("base64");

const bundle = () => ({
  identity_key: key(32),
  signing_key: key(32),
  signed_prekey: { id: 1, key: key(32), signature: key(64) },
  one_time_prekeys: [],
});

describe("a device publishing its keys", () => {
  it("tells the people who share a chat with it, because a waiting row promises exactly that", async () => {
    const h = harness();
    const a = await h.call("POST", "/api/register", { username: "alice", password: "password123" });
    const b = await h.call("POST", "/api/register", { username: "bob", password: "password123" });
    expect(a.status).toBe(200);
    expect(b.status).toBe(200);
    await h.call("POST", "/api/chats", { username: "bob" }, a.body.token);

    const alice = h.db.userForToken(a.body.token)!;
    const bob = h.db.userForToken(b.body.token)!;
    const aliceFrames = watch(h.app, alice.id, alice.device_id);

    const published = await h.call("PUT", "/api/keys/bundle", bundle(), b.body.token);
    expect(published.status).toBe(200);
    expect(aliceFrames).toContain("StateChanged");
  });

  it("does not tell someone who shares no chat with it", async () => {
    const h = harness();
    const a = await h.call("POST", "/api/register", { username: "alice", password: "password123" });
    const b = await h.call("POST", "/api/register", { username: "bob", password: "password123" });
    const c = await h.call("POST", "/api/register", { username: "carol", password: "password123" });
    await h.call("POST", "/api/chats", { username: "bob" }, a.body.token);

    const carol = h.db.userForToken(c.body.token)!;
    const carolFrames = watch(h.app, carol.id, carol.device_id);
    await h.call("PUT", "/api/keys/bundle", bundle(), b.body.token);
    // Carol has no chat with Bob, so nothing about his device is hers to hear. Without this the first test would pass
    // just as well if the route notified everybody.
    expect(carolFrames).not.toContain("StateChanged");
  });
});
