/** Shared rules. UX only: the server is authoritative. Mirrors kokogram-core/src/lib.rs. */
import type { ChatInfo } from './protocol';

/**
 * The chat list order, stated once for every client, and it has two halves. Order: the note to self first because it is
 * the note to self, then pinned chats, then the most recently active, and creation order inside a group when nothing is
 * known about a chat's activity. Activity: the core moves a chat's last activity from every message it sends or receives,
 * so the list reorders from the message that moved it; the server's value is taken on load and on reconnect, and the
 * newer timestamp wins, because the message is the artifact and the field is a summary of it.
 */
export function chatOrder(a: ChatInfo, b: ChatInfo): number {
  const self = Number(b.kind === 'self') - Number(a.kind === 'self');
  if (self !== 0) return self;
  const pinned = Number(b.pinned) - Number(a.pinned);
  if (pinned !== 0) return pinned;
  const activity = (b.last_activity ?? 0) - (a.last_activity ?? 0);
  if (activity !== 0) return activity;
  return a.id - b.id;
}
export const USERNAME_MIN = 3;
export const USERNAME_MAX = 32;
export const PASSWORD_MIN = 8;
export const PASSWORD_MAX = 128;
export const MESSAGE_MAX_BYTES = 4000;
/** An image travels inside the sealed payload as base64, and the payload is sealed and base64ed again, so 1.7 MB on the wire
 *  (the server's envelope cap) leaves a little under 950 KB of image. 800 KB keeps room for the text and the JSON. */
export const IMAGE_MAX_BYTES = 800_000;
export const IMAGE_TYPES = ['image/jpeg', 'image/png', 'image/webp'] as const;
export const IMAGE_MAX_SIDE = 4096;
/** Profile pictures are small squares. */
export const AVATAR_SIDE = 128;
export const AVATAR_MAX_BYTES = 40_000;
/** What other clients show as the text of an image message, since they only know text. */
export const IMAGE_TEXT = '[image]';

export type UsernameError = 'too_short' | 'too_long' | 'bad_char';

/** Lower-cases and validates like the server. Returns the normalized name or the first problem. */
export function normalizeUsername(raw: string): { ok: true; name: string } | { ok: false; error: UsernameError } {
  const n = [...raw].length;
  if (n < USERNAME_MIN) return { ok: false, error: 'too_short' };
  if (n > USERNAME_MAX) return { ok: false, error: 'too_long' };
  const lower = raw.toLowerCase();
  if (!/^[a-z0-9_.-]+$/.test(lower)) return { ok: false, error: 'bad_char' };
  return { ok: true, name: lower };
}

export const usernameMessage: Record<UsernameError, string> = {
  too_short: 'Use at least 3 characters.',
  too_long: 'Use at most 32 characters.',
  bad_char: 'Use a to z, 0 to 9, underscore, dot or hyphen.'
};

export const passwordOk = (p: string) => new TextEncoder().encode(p).length >= PASSWORD_MIN && new TextEncoder().encode(p).length <= PASSWORD_MAX;
export const messageOk = (s: string) => s.trim().length > 0 && new TextEncoder().encode(s).length <= MESSAGE_MAX_BYTES;

/** True when an https page would be asked to talk to a plain http server, which browsers refuse (except for localhost). */
export function mixedContent(pageProtocol: string, server: string): boolean {
  if (pageProtocol !== 'https:') return false;
  try {
    const u = new URL(server);
    return u.protocol === 'http:' && !['localhost', '127.0.0.1', '[::1]'].includes(u.hostname);
  } catch {
    return false;
  }
}
