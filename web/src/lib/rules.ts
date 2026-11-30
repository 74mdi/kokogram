/** Shared rules. UX only: the server is authoritative. Mirrors kokogram-core/src/lib.rs. */
export const USERNAME_MIN = 3;
export const USERNAME_MAX = 32;
export const PASSWORD_MIN = 8;
export const PASSWORD_MAX = 128;
export const MESSAGE_MAX_BYTES = 4000;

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
