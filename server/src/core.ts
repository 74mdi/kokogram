// Shared validation rules, the same numbers and messages as kokogram-core.

export const USERNAME_MIN = 3;
export const USERNAME_MAX = 32;
export const PASSWORD_MIN = 8;
export const PASSWORD_MAX = 128;
export const MESSAGE_MAX_BYTES = 4000;

/** The error text matches Rust's `{:?}` of the UsernameError enum, which clients show to people. */
export function normalizeUsername(raw: string): { ok: string } | { err: string } {
  const chars = Array.from(raw);
  if (chars.length < USERNAME_MIN) return { err: "TooShort" };
  if (chars.length > USERNAME_MAX) return { err: "TooLong" };
  const lower = raw.toLowerCase();
  for (const c of Array.from(lower)) {
    const ok = (c >= "a" && c <= "z") || (c >= "0" && c <= "9") || c === "_" || c === "." || c === "-";
    if (!ok) return { err: `BadChar(${rustChar(c)})` };
  }
  return { ok: lower };
}

/** Rust's Debug for char: single quotes, backslash escapes for the quote and backslash. */
function rustChar(c: string): string {
  if (c === "'") return "'\\''";
  if (c === "\\") return "'\\\\'";
  if (c === "\n") return "'\\n'";
  if (c === "\r") return "'\\r'";
  if (c === "\t") return "'\\t'";
  return `'${c}'`;
}

export function utf8Len(s: string): number {
  return new TextEncoder().encode(s).length;
}

export function passwordOk(p: string): boolean {
  const n = utf8Len(p);
  return n >= PASSWORD_MIN && n <= PASSWORD_MAX;
}
