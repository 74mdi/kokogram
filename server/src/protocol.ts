// Wire types, protocol v3. WebSocket frames are MessagePack, REST bodies are JSON with the same shapes.
// Struct variants encode as {Name: [fields in order]}, unit variants as the bare name.
// The server is a blind mailbox: Send carries one opaque ciphertext envelope per recipient device,
// and everything about the message (text, images, replies, edits, deletes, read state) lives inside it.
// The Rust copies live in kokogram-protocol/src/lib.rs; golden-frame tests on both sides pin the shape.
import { decode, encode, type Value } from "./msgpack.ts";

export const PROTOCOL_VERSION = 3;

/** The largest ciphertext body a single envelope may carry (an image plus caption plus overhead). */
export const MAX_ENVELOPE_BYTES = 1_700_000;
/** The most devices one Send may address. */
export const MAX_ENVELOPES_PER_SEND = 20;

export interface ChatInfo {
  id: number;
  kind: ChatKind;
  /** The other user for a dm, your own username for the self chat. */
  peer: string;
  pinned: boolean;
  muted: boolean;
  archived: boolean;
  /** Groups only: the owner and everyone in it. For a group `peer` is its name. */
  owner?: string;
  members?: string[];
  /** When the newest message in this chat was written, on the server's clock; absent when there is none yet. */
  last_activity?: number;
}

export type ChatKind = "self" | "dm" | "group";

export interface State {
  username: string;
  chats: ChatInfo[];
}

/** One ciphertext copy, addressed to one device. */
export interface OutEnvelope {
  device_id: number;
  prekey: boolean;
  body: string;
}

/** A stored envelope on its way to a device. */
export interface InEnvelope {
  id: number;
  chat_id: number;
  sender: string;
  sender_device: number;
  client_id: string;
  prekey: boolean;
  body: string;
}

export type ClientMsg =
  | { t: "Hello"; token: string; version: number }
  | { t: "Send"; chat_id: number; client_id: string; envelopes: OutEnvelope[] }
  | { t: "Ack"; ids: number[] }
  | { t: "Typing"; chat_id: number }
  | { t: "Ping" };

export type ServerMsg =
  | { t: "Welcome"; username: string }
  /// Sent right after Welcome: the most envelopes one Send may carry. Clients split a message to fit it.
  | { t: "Limits"; max_envelopes: number }
  | { t: "Envelope"; envelope: InEnvelope }
  | { t: "Ack"; client_id: string; ids: number[] }
  | { t: "Rejected"; client_id: string; code: string; message: string }
  | { t: "Typing"; chat_id: number; username: string }
  | { t: "Presence"; username: string; online: boolean }
  | { t: "StateChanged" }
  | { t: "Pong" }
  | { t: "Error"; code: string; message: string };

export interface Credentials {
  username: string;
  password: string;
  /** Optional device name shown under linked devices. */
  device?: string;
}

export interface TokenReply {
  token: string;
  username: string;
}

export interface DeviceInfo {
  id: number;
  name: string;
  created: number;
  last_active: number;
  current: boolean;
}

export function encodeServer(m: ServerMsg): Uint8Array {
  switch (m.t) {
    case "Welcome": return encode({ Welcome: [m.username] });
    case "Limits": return encode({ Limits: [m.max_envelopes] });
    case "Envelope": {
      const e = m.envelope;
      return encode({ Envelope: [[e.id, e.chat_id, e.sender, e.sender_device, e.client_id, e.prekey, e.body]] });
    }
    case "Ack": return encode({ Ack: [m.client_id, m.ids] });
    case "Rejected": return encode({ Rejected: [m.client_id, m.code, m.message] });
    case "Typing": return encode({ Typing: [m.chat_id, m.username] });
    case "Presence": return encode({ Presence: [m.username, m.online] });
    case "StateChanged": return encode("StateChanged");
    case "Pong": return encode("Pong");
    case "Error": return encode({ Error: [m.code, m.message] });
  }
}

export function encodeClient(m: ClientMsg): Uint8Array {
  switch (m.t) {
    case "Hello": return encode({ Hello: [m.token, m.version] });
    case "Send": return encode({ Send: [m.chat_id, m.client_id, m.envelopes.map((e) => [e.device_id, e.prekey, e.body])] });
    case "Ack": return encode({ Ack: [m.ids] });
    case "Typing": return encode({ Typing: [m.chat_id] });
    case "Ping": return encode("Ping");
  }
}

const isInt = (v: Value | undefined): v is number => typeof v === "number" && Number.isSafeInteger(v);
const isStr = (v: Value | undefined): v is string => typeof v === "string";
const isBool = (v: Value | undefined): v is boolean => typeof v === "boolean";

/** Returns null for anything that is not exactly one valid client frame. */
export function decodeClient(b: Uint8Array): ClientMsg | null {
  let v: Value;
  try {
    v = decode(b);
  } catch {
    return null;
  }
  if (v === "Ping") return { t: "Ping" };
  if (typeof v !== "object" || v === null || Array.isArray(v) || v instanceof Uint8Array) return null;
  const keys = Object.keys(v);
  if (keys.length !== 1) return null;
  const name = keys[0] as string;
  const f = (v as { [k: string]: Value })[name];
  if (!Array.isArray(f)) return null;
  switch (name) {
    case "Hello": return f.length === 2 && isStr(f[0]) && isInt(f[1]) ? { t: "Hello", token: f[0], version: f[1] } : null;
    case "Send": {
      if (f.length !== 3 || !isInt(f[0]) || !isStr(f[1]) || !Array.isArray(f[2])) return null;
      const envelopes: OutEnvelope[] = [];
      for (const e of f[2]) {
        if (!Array.isArray(e) || e.length !== 3 || !isInt(e[0]) || !isBool(e[1]) || !isStr(e[2])) return null;
        envelopes.push({ device_id: e[0], prekey: e[1], body: e[2] });
      }
      return { t: "Send", chat_id: f[0], client_id: f[1], envelopes };
    }
    case "Ack": {
      if (f.length !== 1 || !Array.isArray(f[0])) return null;
      const ids: number[] = [];
      for (const i of f[0]) {
        if (!isInt(i)) return null;
        ids.push(i);
      }
      return { t: "Ack", ids };
    }
    case "Typing": return f.length === 1 && isInt(f[0]) ? { t: "Typing", chat_id: f[0] } : null;
    default: return null;
  }
}

/** Server frames back into objects. Used by tests and by anything that wants to talk to a server. */
export function decodeServer(b: Uint8Array): ServerMsg | null {
  let v: Value;
  try {
    v = decode(b);
  } catch {
    return null;
  }
  if (v === "Pong") return { t: "Pong" };
  if (v === "StateChanged") return { t: "StateChanged" };
  if (typeof v !== "object" || v === null || Array.isArray(v) || v instanceof Uint8Array) return null;
  const name = Object.keys(v)[0] as string;
  const f = (v as { [k: string]: Value })[name];
  if (!Array.isArray(f)) return null;
  switch (name) {
    case "Welcome": return f.length === 1 && isStr(f[0]) ? { t: "Welcome", username: f[0] } : null;
    case "Limits": return f.length === 1 && isInt(f[0]) ? { t: "Limits", max_envelopes: f[0] } : null;
    case "Envelope": {
      const e = f[0];
      if (!Array.isArray(e) || e.length !== 7) return null;
      const [id, chat_id, sender, sender_device, client_id, prekey, body] = e;
      if (!isInt(id) || !isInt(chat_id) || !isStr(sender) || !isInt(sender_device) || !isStr(client_id) || !isBool(prekey) || !isStr(body)) return null;
      return { t: "Envelope", envelope: { id, chat_id, sender, sender_device, client_id, prekey, body } };
    }
    case "Ack": {
      if (f.length !== 2 || !isStr(f[0]) || !Array.isArray(f[1])) return null;
      const ids: number[] = [];
      for (const i of f[1]) {
        if (!isInt(i)) return null;
        ids.push(i);
      }
      return { t: "Ack", client_id: f[0], ids };
    }
    case "Rejected": return f.length === 3 && isStr(f[0]) && isStr(f[1]) && isStr(f[2]) ? { t: "Rejected", client_id: f[0], code: f[1], message: f[2] } : null;
    case "Typing": return f.length === 2 && isInt(f[0]) && isStr(f[1]) ? { t: "Typing", chat_id: f[0], username: f[1] } : null;
    case "Presence": return f.length === 2 && isStr(f[0]) && isBool(f[1]) ? { t: "Presence", username: f[0], online: f[1] } : null;
    case "Error": return f.length === 2 && isStr(f[0]) && isStr(f[1]) ? { t: "Error", code: f[0], message: f[1] } : null;
    default: return null;
  }
}
