import { describe, expect, test } from "bun:test";
import { decode, encode, DecodeError } from "../src/msgpack.ts";
import { decodeClient, decodeServer, encodeClient, encodeServer } from "../src/protocol.ts";
import { normalizeUsername, passwordOk, utf8Len } from "../src/core.ts";
import { Limiter } from "../src/limit.ts";
import { Cors } from "../src/cors.ts";
import { afterMessage } from "../src/push.ts";
import { Db, DbError } from "../src/db.ts";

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
    expect(hex(encodeClient({ t: "Hello", token: "t", last_seen: 5 }))).toBe("81a548656c6c6f92a17405");
    expect(hex(encodeClient({ t: "Ping" }))).toBe("a450696e67");
    expect(hex(encodeClient({ t: "Send", channel_id: 1, client_id: "c", content: "hi", reply_to: null }))).toBe("81a453656e649401a163a26869c0");
  });

  test("server frames", () => {
    expect(hex(encodeServer({ t: "Pong" }))).toBe("a4506f6e67");
    expect(hex(encodeServer({ t: "Welcome", username: "a", gap: false }))).toBe("81a757656c636f6d6592a161c2");
    expect(hex(encodeServer({ t: "Typing", channel_id: 1, username: "a" }))).toBe("81a6547970696e679201a161");
  });

  test("every server frame decodes back to itself", () => {
    const message = { id: 3, channel_id: 1, author: "a", client_id: "c", content: "hi", reply_to: null, created: 1795943862456, edited: null, deleted: false };
    const all = [
      { t: "Welcome", username: "a", gap: true }, { t: "Ack", message }, { t: "New", message }, { t: "Edited", message },
      { t: "Deleted", id: 3, channel_id: 1 }, { t: "Typing", channel_id: 1, username: "a" },
      { t: "Rejected", client_id: "c", code: "invalid", message: "m" }, { t: "ReadUpTo", channel_id: 1, message_id: 2 },
      { t: "StateChanged" }, { t: "Pong" }, { t: "Error", code: "rate", message: "slow down" },
    ] as const;
    for (const m of all) expect(decodeServer(encodeServer(m as any))).toEqual(m as any);
  });

  test("a message is a nine element array", () => {
    const message = { id: 1, channel_id: 1, author: "a", client_id: "c", content: "x", reply_to: 2, created: 5, edited: 6, deleted: true };
    const v = decode(encodeServer({ t: "New", message })) as any;
    expect(v.New[0]).toEqual([1, 1, "a", "c", "x", 2, 5, 6, true]);
  });

  test("client frames decode, malformed ones do not", () => {
    for (const m of [
      { t: "Hello", token: "t", last_seen: 0 }, { t: "Send", channel_id: 1, client_id: "c", content: "x", reply_to: 4 },
      { t: "Edit", id: 1, content: "x" }, { t: "Delete", id: 1 }, { t: "Typing", channel_id: 1 }, { t: "Read", channel_id: 1, message_id: 2 }, { t: "Ping" },
    ] as const) expect(decodeClient(encodeClient(m as any))).toEqual(m as any);
    expect(decodeClient(encode("Pong"))).toBeNull();
    expect(decodeClient(encode({ Send: [1, "c", "x"] }))).toBeNull();
    expect(decodeClient(encode({ Send: [1, "c", 5, null] }))).toBeNull();
    expect(decodeClient(encode({ Delete: [1, 2] }))).toBeNull();
    expect(decodeClient(encode({ Delete: [1], Ping: [] }))).toBeNull();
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

describe("cors", () => {
  test("parsing", () => {
    expect(new Cors("").enabled).toBe(false);
    const c = new Cors("https://a.example/, https://b.example");
    expect(c.allow("https://a.example")).toBe("https://a.example");
    expect(c.allow("https://b.example")).toBe("https://b.example");
    expect(c.allow("https://c.example")).toBeNull();
    expect(new Cors("*").allow("https://anything")).toBe("*");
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
    db.revoke(t);
    expect(db.userForToken(t)).toBeNull();
  });

  test("messages dedupe on client id and history pages", async () => {
    const db = new Db(":memory:");
    await db.register("alice", "correct-horse");
    const uid = db.uidOf("alice")!;
    const sid = db.createServer(uid, "home");
    const cid = db.state(uid).servers[0]!.channels[0]!.id;
    expect(sid).toBeGreaterThan(0);
    const [m1, new1] = db.insertMessage(uid, cid, "c1", "one", null);
    const [m1b, new1b] = db.insertMessage(uid, cid, "c1", "one", null);
    expect([new1, new1b, m1b.id]).toEqual([true, false, m1.id]);
    const [m2] = db.insertMessage(uid, cid, "c2", "two", m1.id);
    expect(m2.reply_to).toBe(m1.id);
    expect(db.history(uid, cid, null, 50).map((m) => m.content)).toEqual(["one", "two"]);
    expect(db.history(uid, cid, m2.id, 50).map((m) => m.content)).toEqual(["one"]);
    const [missed, gap] = db.since(uid, m1.id);
    expect(gap).toBe(false);
    expect(missed.map((m) => m.id)).toEqual([m2.id]);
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
    const hub = { isOnline: (u: number) => online.has(u) } as any;
    return { db, a, b, calls, status, online, deps: { db, hub, limiter: new Limiter(() => 0), fetcher } };
  }
  const settle = () => Bun.sleep(30);

  test("an offline member gets a bare channel and message id, nothing else", async () => {
    const s = await setup();
    s.db.addPush(s.b, "unifiedpush", "https://push.example/b", null, null);
    afterMessage(s.deps, s.a, [s.a, s.b], 7, 42);
    await settle();
    expect(s.calls).toEqual([{ url: "https://push.example/b", body: '{"channel":7,"message":42}' }]);
  });

  test("online users and the author are skipped", async () => {
    const s = await setup();
    s.db.addPush(s.a, "unifiedpush", "https://push.example/a", null, null);
    s.db.addPush(s.b, "unifiedpush", "https://push.example/b", null, null);
    s.online.add(s.b);
    afterMessage(s.deps, s.a, [s.a, s.b], 1, 1);
    await settle();
    expect(s.calls).toEqual([]);
  });

  test("an endpoint that answers 410 is forgotten", async () => {
    const s = await setup();
    s.db.addPush(s.b, "unifiedpush", "https://push.example/b", null, null);
    s.status.code = 410;
    afterMessage(s.deps, s.a, [s.a, s.b], 1, 1);
    await settle();
    expect(s.db.pushTargets([s.b])).toEqual([]);
  });

  test("at most 3 bursts per user in a row", async () => {
    const s = await setup();
    s.db.addPush(s.b, "unifiedpush", "https://push.example/b", null, null);
    for (let i = 0; i < 5; i++) afterMessage(s.deps, s.a, [s.a, s.b], 1, i);
    await settle();
    expect(s.calls.length).toBe(3);
  });
});
