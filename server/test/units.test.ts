import { describe, expect, test } from "bun:test";
import { decode, encode, DecodeError } from "../src/msgpack.ts";
import { decodeClient, decodeServer, encodeClient, encodeServer } from "../src/protocol.ts";
import { normalizeUsername, passwordOk, utf8Len } from "../src/core.ts";
import { Limiter } from "../src/limit.ts";
import { Cors } from "../src/cors.ts";
import { afterEnvelopes } from "../src/push.ts";
import { mailboxDays } from "../src/server.ts";
import { Db, DbError } from "../src/db.ts";
import { toApiError } from "../src/http.ts";

const hex = (b: Uint8Array) => Buffer.from(b).toString("hex");
const unhex = (s: string) => new Uint8Array(Buffer.from(s, "hex"));

describe("msgpack", () => {
  test("integers use the smallest width, like rmp-serde", () => {
    const cases: [number, string][] = [
      [0, "00"], [127, "7f"], [128, "cc80"], [255, "ccff"], [256, "cd0100"], [65535, "cdffff"], [65536, "ce00010000"],
      [4294967295, "ceffffffff"], [4294967296, "cf0000000100000000"], [-1, "ff"], [-32, "e0"], [-33, "d0df"], [-128, "d080"], [-129, "d1ff7f"],
      [-32768, "d18000"], [-32769, "d2ffff7fff"],
    ];
    for (const [n, h] of cases) {
      expect(hex(encode(n))).toBe(h);
      expect(decode(unhex(h))).toBe(n);
    }
  });

  test("millisecond timestamps are 64 bit and survive a round trip", () => {
    const t = 1795943862456;
    const b = encode(t);
    expect(b[0]).toBe(0xcf);
    expect(decode(b)).toBe(t);
  });

  test("strings, nil, bools, arrays and maps", () => {
    expect(hex(encode("hi"))).toBe("a26869");
    expect(hex(encode(null))).toBe("c0");
    expect(hex(encode(false))).toBe("c2");
    expect(hex(encode(true))).toBe("c3");
    expect(hex(encode([1, "a"]))).toBe("9201a161");
    expect(hex(encode({ a: 1 }))).toBe("81a16101");
    const long = "x".repeat(40);
    expect(hex(encode(long)).startsWith("d928")).toBe(true);
    expect(decode(encode(long))).toBe(long);
    const huge = "é".repeat(200);
    expect(decode(encode(huge))).toBe(huge);
  });

  test("decoding rejects truncated and trailing data", () => {
    expect(() => decode(unhex("92a1"))).toThrow(DecodeError);
    expect(() => decode(unhex("00ff"))).toThrow(DecodeError);
    expect(() => decode(unhex("c1"))).toThrow(DecodeError);
    expect(() => decode(new Uint8Array())).toThrow(DecodeError);
  });
});

describe("protocol frames match the Rust golden frames", () => {
  test("client frames", () => {
    expect(hex(encodeClient({ t: "Hello", token: "t", version: 3 }))).toBe("81a548656c6c6f92a17403");
    expect(hex(encodeClient({ t: "Ping" }))).toBe("a450696e67");
    expect(hex(encodeClient({ t: "Send", chat_id: 1, client_id: "c", envelopes: [{ device_id: 5, prekey: false, body: "e1" }] }))).toBe("81a453656e649301a163919305c2a26531");
    expect(hex(encodeClient({ t: "Ack", ids: [1, 2] }))).toBe("81a341636b91920102");
  });

  test("server frames", () => {
    expect(hex(encodeServer({ t: "Pong" }))).toBe("a4506f6e67");
    expect(hex(encodeServer({ t: "Welcome", username: "a" }))).toBe("81a757656c636f6d6591a161");
    expect(hex(encodeServer({ t: "Typing", chat_id: 1, username: "a" }))).toBe("81a6547970696e679201a161");
    const env = { id: 3, chat_id: 1, sender: "a", sender_device: 2, client_id: "c", prekey: false, body: "x" };
    expect(hex(encodeServer({ t: "Envelope", envelope: env }))).toBe("81a8456e76656c6f706591970301a16102a163c2a178");
    expect(hex(encodeServer({ t: "Ack", client_id: "c", ids: [7] }))).toBe("81a341636b92a1639107");
  });

  test("every server frame decodes back to itself", () => {
    const envelope = { id: 3, chat_id: 1, sender: "a", sender_device: 2, client_id: "c", prekey: true, body: "hi" };
    const all = [
      { t: "Welcome", username: "a" }, { t: "Envelope", envelope }, { t: "Ack", client_id: "c", ids: [3, 4] },
      { t: "Typing", chat_id: 1, username: "a" },
      { t: "Rejected", client_id: "c", code: "invalid", message: "m" },
      { t: "Presence", username: "a", online: true },
      { t: "StateChanged" }, { t: "Pong" }, { t: "Error", code: "rate", message: "slow down" },
    ] as const;
    for (const m of all) expect(decodeServer(encodeServer(m as any))).toEqual(m as any);
  });

  test("an envelope is a seven element array", () => {
    const envelope = { id: 1, chat_id: 2, sender: "a", sender_device: 3, client_id: "c", prekey: false, body: "x" };
    const v = decode(encodeServer({ t: "Envelope", envelope })) as any;
    expect(v.Envelope[0]).toEqual([1, 2, "a", 3, "c", false, "x"]);
  });

  test("client frames decode, malformed ones do not", () => {
    for (const m of [
      { t: "Hello", token: "t", version: 3 }, { t: "Send", chat_id: 1, client_id: "c", envelopes: [{ device_id: 4, prekey: true, body: "x" }] },
      { t: "Ack", ids: [1] }, { t: "Typing", chat_id: 1 }, { t: "Ping" },
    ] as const) expect(decodeClient(encodeClient(m as any))).toEqual(m as any);
    expect(decodeClient(encode("Pong"))).toBeNull();
    expect(decodeClient(encode({ Send: [1, "c"] }))).toBeNull();
    expect(decodeClient(encode({ Send: [1, "c", [[1, false]]] }))).toBeNull();
    expect(decodeClient(encode({ Send: [1, "c", [[1, "no", "x"]]] }))).toBeNull();
    expect(decodeClient(encode({ Ack: [["a"]] }))).toBeNull();
    expect(decodeClient(encode({ Ack: [[1]], Ping: [] }))).toBeNull();
    expect(decodeClient(encode({ Nope: [1] }))).toBeNull();
    expect(decodeClient(encode(7))).toBeNull();
    expect(decodeClient(unhex("c1"))).toBeNull();
  });
});

describe("core validation", () => {
  test("usernames are lowercased and checked by character count", () => {
    expect(normalizeUsername("Alice_9")).toEqual({ ok: "alice_9" });
    expect(normalizeUsername("ab")).toEqual({ err: "TooShort" });
    expect(normalizeUsername("a".repeat(33))).toEqual({ err: "TooLong" });
    expect(normalizeUsername("a".repeat(32))).toEqual({ ok: "a".repeat(32) });
    expect(normalizeUsername("bad name")).toEqual({ err: "BadChar(' ')" });
    expect(normalizeUsername("café")).toEqual({ err: "BadChar('é')" });
    expect(normalizeUsername("it's")).toEqual({ err: "BadChar('\\'')" });
    expect(normalizeUsername("😀😀😀")).toEqual({ err: "BadChar('😀')" });
  });

  test("passwords are 8 to 128 bytes", () => {
    expect(passwordOk("1234567")).toBe(false);
    expect(passwordOk("12345678")).toBe(true);
    expect(passwordOk("a".repeat(128))).toBe(true);
    expect(passwordOk("a".repeat(129))).toBe(false);
    expect(passwordOk("é".repeat(4))).toBe(true);
    expect(utf8Len("é😀")).toBe(6);
  });
});

describe("limiter", () => {
  test("a burst, then refill over time", () => {
    let t = 0;
    const l = new Limiter(() => t);
    for (let i = 0; i < 3; i++) expect(l.allow("k", 3, 1)).toBe(true);
    expect(l.allow("k", 3, 1)).toBe(false);
    t = 0.5;
    expect(l.allow("k", 3, 1)).toBe(false);
    t = 1;
    expect(l.allow("k", 3, 1)).toBe(true);
    t = 1000;
    for (let i = 0; i < 3; i++) expect(l.allow("k", 3, 1)).toBe(true);
    expect(l.allow("k", 3, 1)).toBe(false);
  });

  test("keys do not share tokens", () => {
    const l = new Limiter(() => 0);
    expect(l.allow("a", 1, 0)).toBe(true);
    expect(l.allow("a", 1, 0)).toBe(false);
    expect(l.allow("b", 1, 0)).toBe(true);
  });
});

describe("a refusal says something", () => {
  test("a block is answered in words the sender can act on, without saying who blocked whom", () => {
    const e = toApiError(new DbError("forbidden", "blocked"));
    expect(e.status).toBe(403);
    expect(e.message).toBe("you cannot message this person");
  });

  test("a member refused for a group says which person and what was happening", () => {
    const e = toApiError(new DbError("forbidden", "blocked:alice"));
    expect(e.status).toBe(403);
    expect(e.message).toBe("alice cannot be added to this group: one of you has blocked the other");
  });

  test("another forbidden case keeps its own words", () => {
    expect(toApiError(new DbError("forbidden", "only the group owner can do that")).message).toBe("only the group owner can do that");
    expect(toApiError(new DbError("forbidden")).message).toBe("forbidden");
  });
});

describe("cors", () => {
  test("parsing", () => {
    expect(new Cors("").enabled).toBe(false);
    const c = new Cors("https://a.example/, https://b.example");
    expect(c.allow("https://a.example")).toBe("https://a.example");
    expect(c.allow("https://b.example")).toBe("https://b.example");
    expect(c.allow("https://c.example")).toBeNull();
    expect(new Cors("*").allow("https://anything")).toBe("*");
  });
  test("a WebSocket upgrade returns nothing and is passed through", async () => {
    const req = new Request("http://x/ws", { headers: { origin: "https://a.example" } });
    const out = await new Cors("https://a.example").apply(req, async () => undefined as unknown as Response);
    expect(out).toBeUndefined();
  });
});

describe("db", () => {
  test("register, login, sessions and revoke", async () => {
    const db = new Db(":memory:");
    await db.register("Alice", "correct-horse");
    await expect(db.register("alice", "correct-horse")).rejects.toBeInstanceOf(DbError);
    const t = await db.login("ALICE", "correct-horse");
    expect(db.userForToken(t)?.username).toBe("alice");
    await expect(db.login("alice", "wrong-password")).rejects.toBeInstanceOf(DbError);
    await expect(db.login("alice", "x".repeat(129))).rejects.toBeInstanceOf(DbError);
    db.revoke(t);
    expect(db.userForToken(t)).toBeNull();
  });

  // One revoked row, every path that reads devices. Each of these four assertions was watched failing with the filters
  // taken out: a revoked device that still authenticates, still lists, or still gets its mail is the whole bug back with
  // a nicer error message.
  test("a revoked session is refused on every path that reads devices", async () => {
    const db = new Db(":memory:");
    await db.register("alice", "correct-horse");
    await db.register("bob", "correct-horse");
    const bobTok = await db.login("bob", "correct-horse");
    const bobDev = db.deviceForToken(bobTok)!;
    const aliceTok = await db.login("alice", "correct-horse");
    const aliceDev = db.deviceForToken(aliceTok)!;
    const aliceUid = db.uidOf("alice")!;
    const cid = db.openChat(db.uidOf("bob")!, "alice")[0];
    db.insertEnvelopes(db.uidOf("bob")!, bobDev.id, cid, "c1", [{ device_id: aliceDev.id, prekey: false, body: "x" }]);
    expect(db.mailboxFor(aliceDev.id).length).toBe(1);

    const why = "this device was signed out because the account was recovered on another device";
    db.revoke(aliceTok, why);

    expect(db.userForToken(aliceTok)).toBeNull();
    expect(db.deviceForToken(aliceTok)).toBeNull();
    expect(db.devices(aliceUid, bobTok).some((d) => d.id === aliceDev.id)).toBe(false);
    expect(db.mailboxFor(aliceDev.id)).toEqual([]);
    expect(db.revokedReason(aliceTok)).toBe(why);
    expect(db.revokedReason("not-a-token-this-server-issued")).toBeNull();
    // A sender must not be handed a revoked device's bundle: the message would be sealed to a device that never reads it.
    db.putBundle(aliceDev.id, { identityKey: "i", signingKey: "s", spkId: 1, spkKey: "k", spkSig: "g", otks: [] });
    expect(db.bundlesFor(db.uidOf("bob")!, "alice").some((b) => b.device_id === aliceDev.id)).toBe(false);
    expect(db.deviceKeysFor(db.uidOf("bob")!, "alice").some((d) => d.device_id === aliceDev.id)).toBe(false);
    expect(() => db.insertEnvelopes(db.uidOf("bob")!, bobDev.id, cid, "c2", [{ device_id: aliceDev.id, prekey: false, body: "y" }])).toThrow();
  });

  test("a recovery verifier signs in a new password and signs every device out", async () => {
    const v = "ab".repeat(32);
    const db = new Db(":memory:");
    await db.register("alice", "correct-horse", v);
    await db.register("bob", "correct-horse");
    const old = await db.login("alice", "correct-horse");
    const uid = db.uidOf("alice")!;
    expect(db.hasRecovery(uid)).toBe(true);
    expect(db.hasRecovery(db.uidOf("bob")!)).toBe(false);
    await expect(db.recover("alice", "cd".repeat(32), "new-password-1")).rejects.toBeInstanceOf(DbError);
    await expect(db.recover("alice", "x".repeat(100000), "new-password-1")).rejects.toBeInstanceOf(DbError);
    await expect(db.recover("bob", v, "new-password-1")).rejects.toBeInstanceOf(DbError);
    await expect(db.recover("nobody", v, "new-password-1")).rejects.toBeInstanceOf(DbError);
    await expect(db.recover("alice", v, "short")).rejects.toBeInstanceOf(DbError);
    const t = await db.recover("ALICE", v, "new-password-1");
    expect(db.userForToken(old)).toBeNull();
    expect(db.userForToken(t)?.username).toBe("alice");
    await expect(db.login("alice", "correct-horse")).rejects.toBeInstanceOf(DbError);
    await db.login("alice", "new-password-1");
  });

  test("a recovery verifier is replaced only with the right password and must be 64 hex characters", async () => {
    const db = new Db(":memory:");
    await db.register("alice", "correct-horse");
    const uid = db.uidOf("alice")!;
    await expect(db.setRecovery(uid, "wrong-password", "ab".repeat(32))).rejects.toBeInstanceOf(DbError);
    await expect(db.setRecovery(uid, "correct-horse", "not hex")).rejects.toBeInstanceOf(DbError);
    await expect(db.register("carol", "correct-horse", "short")).rejects.toBeInstanceOf(DbError);
    expect(db.uidOf("carol")).toBeNull();
    await db.setRecovery(uid, "correct-horse", "ab".repeat(32));
    await db.setRecovery(uid, "correct-horse", "cd".repeat(32));
    await db.recover("alice", "cd".repeat(32), "new-password-1");
    await expect(db.recover("alice", "ab".repeat(32), "new-password-2")).rejects.toBeInstanceOf(DbError);
  });

  test("a message split into parts stores one copy per device and a retried part adds none", async () => {
    const db = new Db(":memory:");
    await db.register("alice", "correct-horse");
    const uid = db.uidOf("alice")!;
    const device = db.userForToken(await db.login("alice", "correct-horse"))!.device_id;
    const [cid] = db.openChat(uid, "alice");
    // One message, two parts: each part carries its own client id, and together they cover each device once.
    const one = db.insertEnvelopes(uid, device, cid, "m1#0", [{ device_id: device, prekey: false, body: "part-one" }]);
    // The connection drops before the ack reaches the sender, so the sender sends part one again.
    const oneAgain = db.insertEnvelopes(uid, device, cid, "m1#0", [{ device_id: device, prekey: false, body: "part-one" }]);
    expect(oneAgain.map((r) => r.id)).toEqual(one.map((r) => r.id));
    expect(oneAgain[0]!.fresh).toBe(false);
    const two = db.insertEnvelopes(uid, device, cid, "m1#1", [{ device_id: device, prekey: false, body: "part-two" }]);
    expect(two[0]!.fresh).toBe(true);
    const mail = db.mailboxFor(device);
    expect(mail.map((m) => m.body).sort()).toEqual(["part-one", "part-two"]);
    // The first copy wins for a given part: a retry re-acks what is already stored instead of adding another.
    const third = db.insertEnvelopes(uid, device, cid, "m1#0", [{ device_id: device, prekey: false, body: "other" }]);
    expect(third[0]!.fresh).toBe(false);
    expect(db.mailboxFor(device).filter((m) => m.body === "other")).toEqual([]);
  });

  test("the mailbox is idempotent per client id and acks delete", async () => {
    const db = new Db(":memory:");
    await db.register("alice", "correct-horse");
    const uid = db.uidOf("alice")!;
    const device = db.userForToken(await db.login("alice", "correct-horse"))!.device_id;
    const [cid] = db.openChat(uid, "alice");
    const first = db.insertEnvelopes(uid, device, cid, "c1", [{ device_id: device, prekey: false, body: "one" }]);
    const again = db.insertEnvelopes(uid, device, cid, "c1", [{ device_id: device, prekey: false, body: "one" }]);
    expect(again.map(({ fresh: _f, ...r }) => r)).toEqual(first.map(({ fresh: _f, ...r }) => r));
    expect(first[0]!.fresh).toBe(true);
    expect(again[0]!.fresh).toBe(false);
    expect(() => db.insertEnvelopes(uid, device, cid, "c1", [])).toThrow(DbError);
    const second = db.insertEnvelopes(uid, device, cid, "c2", [{ device_id: device, prekey: true, body: "two" }]);
    const mail = db.mailboxFor(device);
    expect(mail.map((m) => m.body)).toEqual(["one", "two"]);
    expect(mail[1]!.prekey).toBe(true);
    expect(mail[0]!.sender).toBe("alice");
    expect(db.envelope(second[0]!.id)?.body).toBe("two");
    db.ackMailbox(device, [first[0]!.id]);
    expect(db.mailboxFor(device).map((m) => m.body)).toEqual(["two"]);
    // A sweep with the real window keeps mail that is inside it.
    expect(db.sweepMailbox(30 * 24 * 60 * 60 * 1000)).toBe(0);
    expect(db.mailboxFor(device).map((m) => m.body)).toEqual(["two"]);
    // Same-millisecond inserts are not older than a 0 ms TTL; -1 sweeps all.
    db.sweepMailbox(-1);
    expect(db.mailboxFor(device)).toEqual([]);
  });

  test("the mailbox window is a setting, and a bad one is refused rather than guessed at", () => {
    expect(mailboxDays(undefined)).toBe(30);
    expect(mailboxDays("")).toBe(30);
    expect(mailboxDays("7")).toBe(7);
    expect(mailboxDays("365")).toBe(365);
    // A typo must not silently keep mail for a year, or for no time at all: the server refuses to start instead.
    expect(() => mailboxDays("0")).toThrow(/at least 1/);
    expect(() => mailboxDays("-3")).toThrow(/at least 1/);
    expect(() => mailboxDays("week")).toThrow(/whole number/);
    expect(() => mailboxDays("2.5")).toThrow(/whole number/);
  });

  test("a database made by this schema reopens with its data", async () => {
    const path = `${process.env.TMPDIR ?? "/tmp"}/kokogram-unit-${Math.random().toString(36).slice(2)}.db`;
    const a = new Db(path);
    await a.register("alice", "correct-horse");
    a.close();
    const b = new Db(path);
    expect(b.uidOf("alice")).not.toBeNull();
    b.close();
    for (const s of ["", "-wal", "-shm"]) await Bun.file(path + s).delete().catch(() => {});
  });
});

describe("groups in the db", () => {
  test("membership drives access, peers and state, and leaving clears waiting mail", async () => {
    const db = new Db(":memory:");
    for (const n of ["owner", "mem", "other"]) await db.register(n, "correct-horse");
    const [o, m, x] = ["owner", "mem", "other"].map((n) => db.uidOf(n)!);
    const g = db.createGroup(o!, "crew", ["mem"]);
    expect(db.canAccess(m!, g.id)).toBe(true);
    expect(db.canAccess(x!, g.id)).toBe(false);
    expect(db.peers(m!).map((p) => p.username)).toEqual(["owner"]);
    expect(db.state(m!).chats.find((c) => c.kind === "group")).toMatchObject({ kind: "group", peer: "crew", owner: "owner" });
    const md = db.userForToken(db.newSession("mem"))!.device_id;
    const od = db.userForToken(db.newSession("owner"))!.device_id;
    db.insertEnvelopes(o!, od, g.id, "c1", [{ device_id: md, prekey: false, body: "hi" }]);
    expect(db.mailboxFor(md).length).toBe(1);
    db.removeGroupMember(m!, g.id, "mem");
    expect(db.mailboxFor(md)).toEqual([]);
    expect(db.peers(m!)).toEqual([]);
    db.deleteAccount(o!, "owner");
    expect(db.state(m!).chats.map((c) => c.kind)).toEqual(["self"]);
  });

  test("an old database gains groups without losing its chats or mail", async () => {
    const path = `${process.env.TMPDIR ?? "/tmp"}/kokogram-mig-${Math.random().toString(36).slice(2)}.db`;
    const a = new Db(path);
    await a.register("alice", "correct-horse");
    const uid = a.uidOf("alice")!;
    const dev = a.userForToken(a.newSession("alice"))!.device_id;
    const [cid] = a.openChat(uid, "alice");
    a.insertEnvelopes(uid, dev, cid, "c1", [{ device_id: dev, prekey: false, body: "kept" }]);
    a.close();
    const b = new Db(path);
    expect(b.state(uid).chats.map((c) => c.kind)).toEqual(["self"]);
    expect(b.mailboxFor(dev).map((r) => r.body)).toEqual(["kept"]);
    b.close();
    for (const s of ["", "-wal", "-shm"]) await Bun.file(path + s).delete().catch(() => {});
  });
});

describe("unifiedpush", () => {
  async function setup() {
    const db = new Db(":memory:");
    await db.register("alice", "correct-horse");
    await db.register("bob", "correct-horse");
    const a = db.uidOf("alice")!, b = db.uidOf("bob")!;
    const calls: { url: string; body: string }[] = [];
    const status = { code: 201 };
    const fetcher = (async (url: string, init: RequestInit) => {
      calls.push({ url, body: String(init.body) });
      return new Response(null, { status: status.code });
    }) as unknown as typeof fetch;
    const online = new Set<number>();
    const hub = { isOnline: (u: number) => online.has(u), deviceOnline: (u: number, _d: number) => online.has(u) } as any;
    return { db, a, b, calls, status, online, deps: { db, hub, limiter: new Limiter(() => 0), fetcher } };
  }
  const settle = () => Bun.sleep(30);

  test("an offline member gets a bare chat id, nothing else", async () => {
    const s = await setup();
    s.db.addPush(s.b, "unifiedpush", "https://push.example/b", null, null);
    afterEnvelopes(s.deps, s.a, [{ uid: s.a, device_id: 1 }, { uid: s.b, device_id: 2 }], 7);
    await settle();
    expect(s.calls).toEqual([{ url: "https://push.example/b", body: '{"chat":7}' }]);
  });

  test("online users and the author are skipped", async () => {
    const s = await setup();
    s.db.addPush(s.a, "unifiedpush", "https://push.example/a", null, null);
    s.db.addPush(s.b, "unifiedpush", "https://push.example/b", null, null);
    s.online.add(s.b);
    afterEnvelopes(s.deps, s.a, [{ uid: s.a, device_id: 1 }, { uid: s.b, device_id: 2 }], 1);
    await settle();
    expect(s.calls).toEqual([]);
  });

  test("an endpoint that answers 410 is forgotten", async () => {
    const s = await setup();
    s.db.addPush(s.b, "unifiedpush", "https://push.example/b", null, null);
    s.status.code = 410;
    afterEnvelopes(s.deps, s.a, [{ uid: s.b, device_id: 2 }], 1);
    await settle();
    expect(s.db.pushTargets([s.b])).toEqual([]);
  });

  test("at most 3 bursts per user in a row", async () => {
    const s = await setup();
    s.db.addPush(s.b, "unifiedpush", "https://push.example/b", null, null);
    for (let i = 0; i < 5; i++) afterEnvelopes(s.deps, s.a, [{ uid: s.b, device_id: 2 }], 1);
    await settle();
    expect(s.calls.length).toBe(3);
  });
});
