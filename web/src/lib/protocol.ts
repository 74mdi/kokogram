// Wire types, protocol v3. Frames are MessagePack, REST bodies are JSON. The server is a blind mailbox:
// Send carries one opaque ciphertext envelope per recipient device. Mirrors server/src/protocol.ts and
// kokogram-protocol; the golden frames in msgpack.test.ts pin the bytes.
import { decode, encode, type MP } from './msgpack';

export const PROTOCOL_VERSION = 3;

export interface ChatInfo {
  id: number;
  kind: 'self' | 'dm' | 'group';
  /** The other user for a dm, your own username for the note to self, the name of a group. */
  peer: string;
  pinned: boolean;
  muted: boolean;
  archived: boolean;
  /** Groups only: who made it, and everyone in it, you included. */
  owner?: string;
  members?: string[];
  /** When the newest message in this chat was written, on the server's clock; absent when there is none yet. */
  last_activity?: number;
}

export interface AppState {
  username: string;
  chats: ChatInfo[];
}

/** One ciphertext copy for one device. `body` is base64. */
export interface OutEnvelope {
  device_id: number;
  prekey: boolean;
  body: string;
}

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
  | { t: 'Hello'; token: string; version: number }
  | { t: 'Send'; chat_id: number; client_id: string; envelopes: OutEnvelope[] }
  | { t: 'Ack'; ids: number[] }
  | { t: 'Typing'; chat_id: number }
  | { t: 'Ping' };

export type ServerMsg =
  | { t: 'Welcome'; username: string }
  | { t: 'Envelope'; envelope: InEnvelope }
  | { t: 'Ack'; client_id: string; ids: number[] }
  | { t: 'Rejected'; client_id: string; code: string; message: string }
  | { t: 'Typing'; chat_id: number; username: string }
  | { t: 'Presence'; username: string; online: boolean }
  | { t: 'StateChanged' }
  | { t: 'Pong' }
  | { t: 'Error'; code: string; message: string };

export function encodeClient(m: ClientMsg): Uint8Array {
  switch (m.t) {
    case 'Ping':
      return encode('Ping');
    case 'Hello':
      return encode({ Hello: [m.token, m.version] });
    case 'Send':
      return encode({ Send: [m.chat_id, m.client_id, m.envelopes.map((e) => [e.device_id, e.prekey, e.body])] });
    case 'Ack':
      return encode({ Ack: [m.ids] });
    case 'Typing':
      return encode({ Typing: [m.chat_id] });
  }
}

const bad = (what: string): never => {
  throw new Error('bad ' + what);
};
const int = (v: MP | undefined): number => (typeof v === 'number' && Number.isInteger(v) ? v : bad('integer'));
const text = (v: MP | undefined): string => (typeof v === 'string' ? v : bad('string'));
const flag = (v: MP | undefined): boolean => (typeof v === 'boolean' ? v : bad('boolean'));

function toEnvelope(v: MP | undefined): InEnvelope {
  if (!Array.isArray(v) || v.length !== 7) return bad('envelope');
  return { id: int(v[0]), chat_id: int(v[1]), sender: text(v[2]), sender_device: int(v[3]), client_id: text(v[4]), prekey: flag(v[5]), body: text(v[6]) };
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
    case 'Welcome': return { t: k, username: text(f[0]) };
    case 'Envelope': return { t: k, envelope: toEnvelope(f[0]) };
    case 'Ack': return { t: k, client_id: text(f[0]), ids: (Array.isArray(f[1]) ? f[1] : bad('ids')).map(int) };
    case 'Rejected': return { t: k, client_id: text(f[0]), code: text(f[1]), message: text(f[2]) };
    case 'Typing': return { t: k, chat_id: int(f[0]), username: text(f[1]) };
    case 'Presence': return { t: k, username: text(f[0]), online: flag(f[1]) };
    case 'Error': return { t: k, code: text(f[0]), message: text(f[1]) };
    default: return bad('frame');
  }
}
