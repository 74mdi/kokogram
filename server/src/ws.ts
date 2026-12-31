// One WebSocket per client. Frames are MessagePack; the first frame must be Hello.
// Protocol v3: the server is a blind mailbox. Send stores one opaque envelope per
// target device, online devices get them live, offline devices get them after Hello,
// and clients ack what they stored so the server can forget it.
import type { ServerWebSocket } from "bun";
import type { App } from "./app.ts";
import { DbError } from "./db.ts";
import { decodeClient, encodeServer, MAX_ENVELOPES_PER_SEND, PROTOCOL_VERSION, type ServerMsg } from "./protocol.ts";

export const HELLO_TIMEOUT_MS = 10_000;
export const OFFLINE_GRACE_MS = 4000;
/** One send seals the same picture once per device, so a frame holds several envelopes of up to 1.7 MB each. */
export const MAX_FRAME = 8 * 1024 * 1024;
/** Total envelope bytes in one send. Keeps a send with many devices from filling a frame. */
export const MAX_SEND_BYTES = 6_000_000;
/** Byte-based send rate: a burst of 8 MB, then 1 MB per second. */
const SEND_BURST_BYTES = 8 << 20;
const SEND_BYTES_PER_SEC = 1 << 20;

export interface WsData {
  app: App;
  stage: "hello" | "ready";
  uid: number;
  device: number;
  username: string;
  conn: number;
  helloTimer: ReturnType<typeof setTimeout> | null;
  /** Counts the frames this connection has sent, so each one's log lines can be matched up. */
  req: number;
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
  // The server pings and a peer silent for 70 seconds is dropped.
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
    // Text frames are ignored.
    if (typeof raw === "string") return;
    const d = ws.data;
    const bytes = new Uint8Array(raw.buffer, raw.byteOffset, raw.byteLength);
    if (d.stage === "hello") return hello(ws, bytes);
    // One line per inbound frame with a request id, and one line for its answer. A frame that arrives and
    // gets no answer is the thing that used to be invisible.
    const req = ++d.req;
    const name = frameName(bytes);
    try {
      const reply = handle(d, bytes);
      log(`req=${req} in=${name} answer=${reply ? reply.t : "none"}`);
      if (reply) sendMsg(ws, reply);
    } catch (e) {
      log(`req=${req} in=${name} threw=${e instanceof Error ? e.message : String(e)}`);
      sendMsg(ws, err("internal", "the server could not handle that"));
    }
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
  if (!u) {
    // A token this server revoked keeps its row, so the refusal can name the cause instead of leaving the person to guess
    // between "someone recovered my account" and "my session expired". A token it knows nothing about keeps the old words.
    const why = d.app.db.revokedReason(m.token);
    return fail(err("auth", why ?? "invalid or revoked token"));
  }
  // Register before reading the mailbox so nothing falls between the two. Clients dedupe by id.
  const wasOnline = d.app.hub.isOnline(u.id);
  const conn = d.app.hub.register(u.id, u.device_id, { send: (f) => ws.sendBinary(f), getBufferedAmount: () => ws.getBufferedAmount(), close: () => ws.close() });
  if (conn === null) return fail(err("busy", "server full"));
  const mail = d.app.db.mailboxFor(u.device_id);
  d.stage = "ready";
  d.uid = u.id;
  d.device = u.device_id;
  d.username = u.username;
  d.conn = conn;
  sendMsg(ws, { t: "Welcome", username: u.username });
  // One Send may carry only so many envelopes. The client learns the number here instead of guessing it.
  sendMsg(ws, { t: "Limits", max_envelopes: MAX_ENVELOPES_PER_SEND });
  for (const e of mail) sendMsg(ws, { t: "Envelope", envelope: e });
  d.app.presenceSnapshot(u.id);
  if (!wasOnline) d.app.announce(u.id, u.username, true);
}

/** Frames are logged only when KOKOGRAM_LOG is set, so an ordinary server stays quiet. */
function log(line: string) {
  if (process.env.KOKOGRAM_LOG) console.error(`ws ${line}`);
}

/** The frame's type, read from the MessagePack map key without decoding the whole frame. */
function frameName(bytes: Uint8Array): string {
  const m = decodeClient(bytes);
  return m ? m.t : "undecodable";
}

/** Returns a frame for this connection only; deliveries go through the hub. */
function handle(d: WsData, bytes: Uint8Array): ServerMsg | null {
  const { app, uid, username, device } = d;
  const msg = decodeClient(bytes);
  if (!msg) return err("decode", "bad frame");
  if (!app.limiter.allow(`ws:${uid}`, 20, 5)) return err("rate", "slow down");
  switch (msg.t) {
    case "Hello": return err("hello", "already signed in");
    case "Ping": return { t: "Pong" };
    case "Ack": {
      app.db.ackMailbox(device, msg.ids);
      return null;
    }
    case "Send": {
      // A drive can stage a refusal: with KOKOGRAM_REJECT_SENDS=1 every send is rejected the way a real one would be, so
      // the failure state can be photographed on demand rather than waited for. A refusal you arranged is as true a
      // refusal as one you met, and this is the only way to see the row that says so on a binary.
      if (process.env.KOKOGRAM_REJECT_SENDS === "1") {
        // Said out loud as well as refused: a drive that photographs a "refusal" needs to know the server really refused,
        // not that the row looks like it did.
        console.error(`send rejected by the drive hook: client_id=${msg.client_id} chat=${msg.chat_id}`);
        return { t: "Rejected", client_id: msg.client_id, code: "invalid", message: "the server refused this message" };
      }
      if (msg.envelopes.length > MAX_ENVELOPES_PER_SEND) {
        return { t: "Rejected", client_id: msg.client_id, code: "invalid", message: `at most ${MAX_ENVELOPES_PER_SEND} envelopes per send` };
      }
      const total = msg.envelopes.reduce((n, e) => n + e.body.length, 0);
      if (total > MAX_SEND_BYTES) {
        return { t: "Rejected", client_id: msg.client_id, code: "invalid", message: "this message is too large to send to all the devices" };
      }
      if (!app.limiter.allowCost(`wsbytes:${uid}`, total, SEND_BURST_BYTES, SEND_BYTES_PER_SEC)) {
        return { t: "Rejected", client_id: msg.client_id, code: "rate", message: "slow down" };
      }
      try {
        const stored = app.db.insertEnvelopes(uid, device, msg.chat_id, msg.client_id, msg.envelopes);
        // Live delivery to every targeted device on first store; a retry only re-acks,
        // the mailbox itself guarantees the copy. The rest waits in the mailbox.
        for (const row of stored) {
          if (!row.fresh) continue;
          const env = app.db.envelope(row.id);
          if (!env) continue;
          app.hub.sendDevice(row.uid, row.device_id, encodeServer({ t: "Envelope", envelope: env }));
        }
        app.afterEnvelopes(uid, stored, msg.chat_id);
        return { t: "Ack", client_id: msg.client_id, ids: stored.map((r) => r.id) };
      } catch (e) {
        const x = dbErr(e) as { code: string; message: string };
        return { t: "Rejected", client_id: msg.client_id, code: x.code, message: x.message };
      }
    }
    case "Typing": {
      if (app.db.canAccess(uid, msg.chat_id) && app.limiter.allow(`typ:${uid}`, 3, 0.5)) {
        const users = app.db.chatUsers(msg.chat_id).filter((u) => app.db.userSettings(u).typing);
        app.hub.send(users, encodeServer({ t: "Typing", chat_id: msg.chat_id, username }), d.conn);
      }
      return null;
    }
  }
}
