import { decode, encode, type MP } from './msgpack';

export type Role = 'Owner' | 'Admin' | 'Member';

export interface Message {
  id: number;
  channel_id: number;
  author: string;
  client_id: string;
  content: string;
  reply_to: number | null;
  /** Unix milliseconds. */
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
  category?: number | null;
}

export interface CategoryInfo {
  id: number;
  name: string;
}

export interface ServerIcon {
  letter: string;
  font: 'sans' | 'serif' | 'mono' | 'cursive';
  fg: string;
  bg: string;
}

export interface ServerInfo {
  id: number;
  name: string;
  role: Role;
  channels: ChannelInfo[];
  members: [string, Role][];
  icon?: ServerIcon | null;
  categories?: CategoryInfo[];
}

export interface AppState {
  username: string;
  servers: ServerInfo[];
  dms: ChannelInfo[];
}

export type ClientMsg =
  | { t: 'Hello'; token: string; last_seen: number }
  | { t: 'Send'; channel_id: number; client_id: string; content: string; reply_to: number | null }
  | { t: 'Edit'; id: number; content: string }
  | { t: 'Delete'; id: number }
  | { t: 'Typing'; channel_id: number }
  | { t: 'Read'; channel_id: number; message_id: number }
  | { t: 'Ping' };

export type ServerMsg =
  | { t: 'Welcome'; username: string; gap: boolean }
  | { t: 'Ack'; message: Message }
  | { t: 'New'; message: Message }
  | { t: 'Edited'; message: Message }
  | { t: 'Deleted'; id: number; channel_id: number }
  | { t: 'Typing'; channel_id: number; username: string }
  | { t: 'Presence'; username: string; online: boolean }
  | { t: 'Rejected'; client_id: string; code: string; message: string }
  | { t: 'ReadUpTo'; channel_id: number; message_id: number }
  | { t: 'StateChanged' }
  | { t: 'Pong' }
  | { t: 'Error'; code: string; message: string };

export function encodeClient(m: ClientMsg): Uint8Array {
  switch (m.t) {
    case 'Ping':
      return encode('Ping');
    case 'Hello':
      return encode({ Hello: [m.token, m.last_seen] });
    case 'Send':
      return encode({ Send: [m.channel_id, m.client_id, m.content, m.reply_to] });
    case 'Edit':
      return encode({ Edit: [m.id, m.content] });
    case 'Delete':
      return encode({ Delete: [m.id] });
    case 'Typing':
      return encode({ Typing: [m.channel_id] });
    case 'Read':
      return encode({ Read: [m.channel_id, m.message_id] });
  }
}

const bad = (what: string): never => {
  throw new Error('bad ' + what);
};
const int = (v: MP | undefined): number => (typeof v === 'number' && Number.isInteger(v) ? v : bad('integer'));
const text = (v: MP | undefined): string => (typeof v === 'string' ? v : bad('string'));
const flag = (v: MP | undefined): boolean => (typeof v === 'boolean' ? v : bad('boolean'));
const opt = (v: MP | undefined): number | null => (v === null ? null : int(v));

export function toMessage(v: MP | undefined): Message {
  if (!Array.isArray(v) || v.length !== 9) return bad('message');
  return { id: int(v[0]), channel_id: int(v[1]), author: text(v[2]), client_id: text(v[3]), content: text(v[4]), reply_to: opt(v[5]), created: int(v[6]), edited: opt(v[7]), deleted: flag(v[8]) };
}

/** Decodes one server frame. Throws on anything that is not a known, well-formed frame. */
export function decodeServer(b: Uint8Array): ServerMsg {
  const v = decode(b);
  if (v === 'Pong') return { t: 'Pong' };
  if (v === 'StateChanged') return { t: 'StateChanged' };
  if (v === null || typeof v !== 'object' || Array.isArray(v)) return bad('frame');
  const keys = Object.keys(v);
  if (keys.length !== 1) return bad('frame');
  const k = keys[0];
  const f = v[k];
  if (!Array.isArray(f)) return bad('frame');
  switch (k) {
    case 'Welcome': return { t: k, username: text(f[0]), gap: flag(f[1]) };
    case 'Ack': return { t: k, message: toMessage(f[0]) };
    case 'New': return { t: k, message: toMessage(f[0]) };
    case 'Edited': return { t: k, message: toMessage(f[0]) };
    case 'Deleted': return { t: k, id: int(f[0]), channel_id: int(f[1]) };
    case 'Typing': return { t: k, channel_id: int(f[0]), username: text(f[1]) };
    case 'Presence': return { t: k, username: text(f[0]), online: flag(f[1]) };
    case 'Rejected': return { t: k, client_id: text(f[0]), code: text(f[1]), message: text(f[2]) };
    case 'ReadUpTo': return { t: k, channel_id: int(f[0]), message_id: int(f[1]) };
    case 'Error': return { t: k, code: text(f[0]), message: text(f[1]) };
    default: return bad('frame');
  }
}
