// One WebSocket per client. Frames are MessagePack; the first frame must be Hello.
import type { ServerWebSocket } from "bun";
import type { App } from "./app.ts";
import { DbError } from "./db.ts";
import { decodeClient, encodeServer, PROTOCOL_VERSION, type ServerMsg } from "./protocol.ts";

export const HELLO_TIMEOUT_MS = 10_000;
export const OFFLINE_GRACE_MS = 4000;
export const MAX_FRAME = 16 * 1024;

export interface WsData {
  app: App;
  stage: "hello" | "ready";
  uid: number;
  username: string;
  conn: number;
  helloTimer: ReturnType<typeof setTimeout> | null;
}

type Ws = ServerWebSocket<WsData>;

const err = (code: string, message: string): ServerMsg => ({ t: "Error", code, message });

function dbErr(e: unknown): ServerMsg {
  if (e instanceof DbError) {
    switch (e.kind) {
      case "invalid": return err("invalid", e.message);
      case "forbidden": return err("forbidden", "forbidden");
      case "not_found": return err("not_found", "not found");
      case "conflict": return err("conflict", e.message);
    }
  }
  console.error("ws db error:", e);
  return err("internal", "internal error");
}

const sendMsg = (ws: Ws, m: ServerMsg) => ws.sendBinary(encodeServer(m));

export const websocket = {
  maxPayloadLength: MAX_FRAME,
  // The server pings and a peer silent for 70 seconds is dropped, as in the Rust server.
  idleTimeout: 70,
  sendPings: true,
  open(ws: Ws) {
    ws.data.helloTimer = setTimeout(() => {
      if (ws.data.stage === "hello") {
        sendMsg(ws, err("hello", "expected Hello"));
        ws.close();
      }
    }, HELLO_TIMEOUT_MS);
  },
  message(ws: Ws, raw: string | Buffer) {
    // Text frames are ignored, as in the Rust server.
    if (typeof raw === "string") return;
    const d = ws.data;
    const bytes = new Uint8Array(raw.buffer, raw.byteOffset, raw.byteLength);
    if (d.stage === "hello") return hello(ws, bytes);
    const reply = handle(d, bytes);
    if (reply) sendMsg(ws, reply);
  },
  close(ws: Ws) {
    const d = ws.data;
    if (d.helloTimer) clearTimeout(d.helloTimer);
    if (d.stage === "ready" && d.app.hub.unregister(d.uid, d.conn)) {
      // A short grace so a reconnect after a network blip does not flash offline then online.
      const { app, uid, username } = d;
      setTimeout(() => { if (!app.hub.isOnline(uid)) app.announce(uid, username, false); }, OFFLINE_GRACE_MS);
    }
  },
};

function hello(ws: Ws, bytes: Uint8Array): void {
  const d = ws.data;
  if (d.helloTimer) clearTimeout(d.helloTimer);
  const fail = (m: ServerMsg) => { sendMsg(ws, m); ws.close(); };
  const m = decodeClient(bytes);
  if (!m || m.t !== "Hello") return fail(err("hello", "expected Hello"));
  if (m.version !== PROTOCOL_VERSION) return fail(err("update", `this client speaks protocol ${m.version}, the server speaks ${PROTOCOL_VERSION}: update needed`));
  const u = d.app.db.userForToken(m.token);
  if (!u) return fail(err("auth", "invalid or revoked token"));
  // Register before reading missed messages so nothing falls between the two. Clients dedupe by id.
  const wasOnline = d.app.hub.isOnline(u.id);
  const conn = d.app.hub.register(u.id, { send: (f) => ws.sendBinary(f), getBufferedAmount: () => ws.getBufferedAmount(), close: () => ws.close() });
  if (conn === null) return fail(err("busy", "server full"));
  let missed: ReturnType<typeof d.app.db.since>[0] = [];
  let gap = false;
  try {
    [missed, gap] = d.app.db.since(u.id, m.last_seen);
  } catch {
    gap = true;
  }
  d.stage = "ready";
  d.uid = u.id;
  d.username = u.username;
  d.conn = conn;
  sendMsg(ws, { t: "Welcome", username: u.username, gap });
  if (!gap) for (const x of missed) sendMsg(ws, { t: "New", message: x });
  d.app.presenceSnapshot(u.id);
  if (!wasOnline) d.app.announce(u.id, u.username, true);
}

/** Returns a frame for this connection only; broadcasts go through the hub. */
function handle(d: WsData, bytes: Uint8Array): ServerMsg | null {
  const { app, uid, username, conn } = d;
  const msg = decodeClient(bytes);
  if (!msg) return err("decode", "bad frame");
  if (!app.limiter.allow(`ws:${uid}`, 20, 5)) return err("rate", "slow down");
  switch (msg.t) {
    case "Hello": return err("hello", "already signed in");
    case "Ping": return { t: "Pong" };
    case "Send": {
      try {
        const [m, isNew] = app.db.insertMessage(uid, msg.chat_id, msg.client_id, msg.content, msg.reply_to);
        if (isNew) {
          const users = app.db.chatUsers(msg.chat_id);
          app.hub.send(users, encodeServer({ t: "New", message: m }), conn);
          app.afterMessage(uid, users, msg.chat_id, m.id);
        }
        return { t: "Ack", message: m };
      } catch (e) {
        const x = dbErr(e) as { code: string; message: string };
        return { t: "Rejected", client_id: msg.client_id, code: x.code, message: x.message };
      }
    }
    case "Edit": {
      try {
        const m = app.db.editMessage(uid, msg.id, msg.content);
        app.hub.send(app.db.chatUsers(m.chat_id), encodeServer({ t: "Edited", message: m }));
        return null;
      } catch (e) { return dbErr(e); }
    }
    case "Delete": {
      try {
        const cid = app.db.deleteMessage(uid, msg.id);
        app.hub.send(app.db.chatUsers(cid), encodeServer({ t: "Deleted", id: msg.id, chat_id: cid }));
        return null;
      } catch (e) { return dbErr(e); }
    }
    case "Typing": {
      if (app.db.canAccess(uid, msg.chat_id) && app.limiter.allow(`typ:${uid}`, 3, 0.5)) {
        const users = app.db.chatUsers(msg.chat_id).filter((u) => app.db.userSettings(u).typing);
        app.hub.send(users, encodeServer({ t: "Typing", chat_id: msg.chat_id, username }), conn);
      }
      return null;
    }
    case "Read": {
      try {
        app.db.markRead(uid, msg.chat_id, msg.message_id);
        // Own devices always hear it; the peer hears it only when read receipts are on.
        app.hub.send([uid], encodeServer({ t: "ReadUpTo", chat_id: msg.chat_id, message_id: msg.message_id }), conn);
        if (app.db.userSettings(uid).read_receipts) {
          const others = app.db.chatUsers(msg.chat_id).filter((u) => u !== uid);
          app.hub.send(others, encodeServer({ t: "ReadUpTo", chat_id: msg.chat_id, message_id: msg.message_id }));
        }
        return null;
      } catch (e) { return dbErr(e); }
    }
  }
}
