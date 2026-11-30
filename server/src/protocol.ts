// Wire types. WebSocket frames are MessagePack, REST bodies are JSON with the same shapes.
// Struct variants encode as {Name: [fields in order]}, unit variants as the bare name, structs as arrays.
// The Rust copies live in kokogram-protocol/src/lib.rs; golden-frame tests on both sides pin the shape.
import { decode, encode, type Value } from "./msgpack.ts";

export const PROTOCOL_VERSION = 2;

export interface Message {
  id: number;
  chat_id: number;
  author: string;
  client_id: string;
  content: string;
  reply_to: number | null;
  created: number;
  edited: number | null;
  deleted: boolean;
}

export type ChatKind = "self" | "dm";

export interface ChatInfo {
  id: number;
  kind: ChatKind;
  /** The other user for a dm, your own username for the self chat. */
  peer: string;
  unread: number;
  last_id: number;
  pinned: boolean;
  muted: boolean;
  archived: boolean;
}

export interface State {
  username: string;
  chats: ChatInfo[];
}

export type ClientMsg =
  | { t: "Hello"; token: string; last_seen: number; version: number }
  | { t: "Send"; chat_id: number; client_id: string; content: string; reply_to: number | null }
  | { t: "Edit"; id: number; content: string }
  | { t: "Delete"; id: number }
  | { t: "Typing"; chat_id: number }
  | { t: "Read"; chat_id: number; message_id: number }
  | { t: "Ping" };

export type ServerMsg =
  | { t: "Welcome"; username: string; gap: boolean }
  | { t: "Ack"; message: Message }
  | { t: "New"; message: Message }
  | { t: "Edited"; message: Message }
  | { t: "Deleted"; id: number; chat_id: number }
  | { t: "Typing"; chat_id: number; username: string }
  | { t: "Rejected"; client_id: string; code: string; message: string }
  | { t: "ReadUpTo"; chat_id: number; message_id: number }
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

const msgArr = (m: Message): Value => [m.id, m.chat_id, m.author, m.client_id, m.content, m.reply_to, m.created, m.edited, m.deleted];

export function encodeServer(m: ServerMsg): Uint8Array {
  switch (m.t) {
    case "Welcome": return encode({ Welcome: [m.username, m.gap] });
    case "Ack": return encode({ Ack: [msgArr(m.message)] });
    case "New": return encode({ New: [msgArr(m.message)] });
    case "Edited": return encode({ Edited: [msgArr(m.message)] });
    case "Deleted": return encode({ Deleted: [m.id, m.chat_id] });
    case "Typing": return encode({ Typing: [m.chat_id, m.username] });
    case "Rejected": return encode({ Rejected: [m.client_id, m.code, m.message] });
    case "ReadUpTo": return encode({ ReadUpTo: [m.chat_id, m.message_id] });
    case "Presence": return encode({ Presence: [m.username, m.online] });
    case "StateChanged": return encode("StateChanged");
    case "Pong": return encode("Pong");
    case "Error": return encode({ Error: [m.code, m.message] });
  }
}

export function encodeClient(m: ClientMsg): Uint8Array {
  switch (m.t) {
    case "Hello": return encode({ Hello: [m.token, m.last_seen, m.version] });
    case "Send": return encode({ Send: [m.chat_id, m.client_id, m.content, m.reply_to] });
    case "Edit": return encode({ Edit: [m.id, m.content] });
    case "Delete": return encode({ Delete: [m.id] });
    case "Typing": return encode({ Typing: [m.chat_id] });
    case "Read": return encode({ Read: [m.chat_id, m.message_id] });
    case "Ping": return encode("Ping");
  }
}

const isInt = (v: Value | undefined): v is number => typeof v === "number" && Number.isSafeInteger(v);
const isStr = (v: Value | undefined): v is string => typeof v === "string";
const optInt = (v: Value | undefined): v is number | null => v === null || isInt(v);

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
    case "Hello": return f.length === 3 && isStr(f[0]) && isInt(f[1]) && isInt(f[2]) ? { t: "Hello", token: f[0], last_seen: f[1], version: f[2] } : null;
    case "Send": return f.length === 4 && isInt(f[0]) && isStr(f[1]) && isStr(f[2]) && optInt(f[3]) ? { t: "Send", chat_id: f[0], client_id: f[1], content: f[2], reply_to: f[3] } : null;
    case "Edit": return f.length === 2 && isInt(f[0]) && isStr(f[1]) ? { t: "Edit", id: f[0], content: f[1] } : null;
    case "Delete": return f.length === 1 && isInt(f[0]) ? { t: "Delete", id: f[0] } : null;
    case "Typing": return f.length === 1 && isInt(f[0]) ? { t: "Typing", chat_id: f[0] } : null;
    case "Read": return f.length === 2 && isInt(f[0]) && isInt(f[1]) ? { t: "Read", chat_id: f[0], message_id: f[1] } : null;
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
  const msg = (x: Value | undefined): Message | null => {
    if (!Array.isArray(x) || x.length !== 9) return null;
    const [id, chat_id, author, client_id, content, reply_to, created, edited, deleted] = x as [number, number, string, string, string, number | null, number, number | null, boolean];
    return { id, chat_id, author, client_id, content, reply_to, created, edited, deleted };
  };
  switch (name) {
    case "Welcome": return { t: "Welcome", username: f[0] as string, gap: f[1] as boolean };
    case "Ack": case "New": case "Edited": { const m = msg(f[0]); return m ? { t: name, message: m } : null; }
    case "Deleted": return { t: "Deleted", id: f[0] as number, chat_id: f[1] as number };
    case "Typing": return { t: "Typing", chat_id: f[0] as number, username: f[1] as string };
    case "Presence": return { t: "Presence", username: f[0] as string, online: f[1] as boolean };
    case "Rejected": return { t: "Rejected", client_id: f[0] as string, code: f[1] as string, message: f[2] as string };
    case "ReadUpTo": return { t: "ReadUpTo", chat_id: f[0] as number, message_id: f[1] as number };
    case "Error": return { t: "Error", code: f[0] as string, message: f[1] as string };
    default: return null;
  }
}
