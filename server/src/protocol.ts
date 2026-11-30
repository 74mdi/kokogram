// Wire types. WebSocket frames are MessagePack, REST bodies are JSON with the same shapes.
// Struct variants encode as {Name: [fields in order]}, unit variants as the bare name, structs as arrays.
import { decode, encode, type Value } from "./msgpack.ts";

export const PROTOCOL_VERSION = 1;

export type Role = "Owner" | "Admin" | "Member";

export interface Message {
  id: number;
  channel_id: number;
  author: string;
  client_id: string;
  content: string;
  reply_to: number | null;
  created: number;
  edited: number | null;
  deleted: boolean;
}

export interface ChannelInfo {
  id: number;
  server_id: number | null;
  name: string;
  unread: number;
  last_id: number;
  category: number | null;
}

export interface CategoryInfo {
  id: number;
  name: string;
}

export interface ServerIcon {
  letter: string;
  font: string;
  fg: string;
  bg: string;
}

export const ICON_FONTS = ["sans", "serif", "mono", "cursive"];

/** Returns an error message, or null when the icon is fine. */
export function validateIcon(i: ServerIcon): string | null {
  const hex = (s: string) => /^#[0-9a-fA-F]{6}$/.test(s);
  const chars = Array.from(i.letter);
  if (chars.length !== 1 || /[\p{Cc}\s]/u.test(i.letter)) return "icon letter must be one visible character";
  if (!ICON_FONTS.includes(i.font)) return "unknown icon font";
  if (!hex(i.fg) || !hex(i.bg)) return "icon colors must look like #rrggbb";
  return null;
}

export interface ServerInfo {
  id: number;
  name: string;
  role: Role;
  channels: ChannelInfo[];
  members: [string, Role][];
  icon: ServerIcon | null;
  categories: CategoryInfo[];
}

export interface State {
  username: string;
  servers: ServerInfo[];
  dms: ChannelInfo[];
}

export type ClientMsg =
  | { t: "Hello"; token: string; last_seen: number }
  | { t: "Send"; channel_id: number; client_id: string; content: string; reply_to: number | null }
  | { t: "Edit"; id: number; content: string }
  | { t: "Delete"; id: number }
  | { t: "Typing"; channel_id: number }
  | { t: "Read"; channel_id: number; message_id: number }
  | { t: "Ping" };

export type ServerMsg =
  | { t: "Welcome"; username: string; gap: boolean }
  | { t: "Ack"; message: Message }
  | { t: "New"; message: Message }
  | { t: "Edited"; message: Message }
  | { t: "Deleted"; id: number; channel_id: number }
  | { t: "Typing"; channel_id: number; username: string }
  | { t: "Rejected"; client_id: string; code: string; message: string }
  | { t: "ReadUpTo"; channel_id: number; message_id: number }
  | { t: "Presence"; username: string; online: boolean }
  | { t: "StateChanged" }
  | { t: "Pong" }
  | { t: "Error"; code: string; message: string };

const msgArr = (m: Message): Value => [m.id, m.channel_id, m.author, m.client_id, m.content, m.reply_to, m.created, m.edited, m.deleted];

export function encodeServer(m: ServerMsg): Uint8Array {
  switch (m.t) {
    case "Welcome": return encode({ Welcome: [m.username, m.gap] });
    case "Ack": return encode({ Ack: [msgArr(m.message)] });
    case "New": return encode({ New: [msgArr(m.message)] });
    case "Edited": return encode({ Edited: [msgArr(m.message)] });
    case "Deleted": return encode({ Deleted: [m.id, m.channel_id] });
    case "Typing": return encode({ Typing: [m.channel_id, m.username] });
    case "Rejected": return encode({ Rejected: [m.client_id, m.code, m.message] });
    case "ReadUpTo": return encode({ ReadUpTo: [m.channel_id, m.message_id] });
    case "Presence": return encode({ Presence: [m.username, m.online] });
    case "StateChanged": return encode("StateChanged");
    case "Pong": return encode("Pong");
    case "Error": return encode({ Error: [m.code, m.message] });
  }
}

export function encodeClient(m: ClientMsg): Uint8Array {
  switch (m.t) {
    case "Hello": return encode({ Hello: [m.token, m.last_seen] });
    case "Send": return encode({ Send: [m.channel_id, m.client_id, m.content, m.reply_to] });
    case "Edit": return encode({ Edit: [m.id, m.content] });
    case "Delete": return encode({ Delete: [m.id] });
    case "Typing": return encode({ Typing: [m.channel_id] });
    case "Read": return encode({ Read: [m.channel_id, m.message_id] });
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
    case "Hello": return f.length === 2 && isStr(f[0]) && isInt(f[1]) ? { t: "Hello", token: f[0], last_seen: f[1] } : null;
    case "Send": return f.length === 4 && isInt(f[0]) && isStr(f[1]) && isStr(f[2]) && optInt(f[3]) ? { t: "Send", channel_id: f[0], client_id: f[1], content: f[2], reply_to: f[3] } : null;
    case "Edit": return f.length === 2 && isInt(f[0]) && isStr(f[1]) ? { t: "Edit", id: f[0], content: f[1] } : null;
    case "Delete": return f.length === 1 && isInt(f[0]) ? { t: "Delete", id: f[0] } : null;
    case "Typing": return f.length === 1 && isInt(f[0]) ? { t: "Typing", channel_id: f[0] } : null;
    case "Read": return f.length === 2 && isInt(f[0]) && isInt(f[1]) ? { t: "Read", channel_id: f[0], message_id: f[1] } : null;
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
    const [id, channel_id, author, client_id, content, reply_to, created, edited, deleted] = x as [number, number, string, string, string, number | null, number, number | null, boolean];
    return { id, channel_id, author, client_id, content, reply_to, created, edited, deleted };
  };
  switch (name) {
    case "Welcome": return { t: "Welcome", username: f[0] as string, gap: f[1] as boolean };
    case "Ack": case "New": case "Edited": { const m = msg(f[0]); return m ? { t: name, message: m } : null; }
    case "Deleted": return { t: "Deleted", id: f[0] as number, channel_id: f[1] as number };
    case "Typing": return { t: "Typing", channel_id: f[0] as number, username: f[1] as string };
    case "Presence": return { t: "Presence", username: f[0] as string, online: f[1] as boolean };
    case "Rejected": return { t: "Rejected", client_id: f[0] as string, code: f[1] as string, message: f[2] as string };
    case "ReadUpTo": return { t: "ReadUpTo", channel_id: f[0] as number, message_id: f[1] as number };
    case "Error": return { t: "Error", code: f[0] as string, message: f[1] as string };
    default: return null;
  }
}
