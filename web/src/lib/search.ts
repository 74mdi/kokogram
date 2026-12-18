/**
 * What a search result needs to be worth reading: the word that matched, marked where it matched, and when it was
 * said. Two identical lines with no time tell a person nothing about which one they want.
 */

export interface Part {
  text: string;
  hit: boolean;
}

/** Splits `text` into runs, marking every case-insensitive occurrence of `query`. */
export function highlight(text: string, query: string): Part[] {
  const needle = query.trim();
  if (!needle) return [{ text, hit: false }];
  const hay = text.toLowerCase();
  const low = needle.toLowerCase();
  const out: Part[] = [];
  let at = 0;
  for (;;) {
    const i = hay.indexOf(low, at);
    if (i < 0) break;
    if (i > at) out.push({ text: text.slice(at, i), hit: false });
    out.push({ text: text.slice(i, i + needle.length), hit: true });
    at = i + needle.length;
  }
  if (at < text.length) out.push({ text: text.slice(at), hit: false });
  return out.length ? out : [{ text, hit: false }];
}

/** A short window around the first match, so a long message still shows the word it was found by. */
export function around(text: string, query: string, width = 60): string {
  const i = text.toLowerCase().indexOf(query.trim().toLowerCase());
  if (i < 0 || text.length <= width) return text;
  const start = Math.max(0, i - Math.floor(width / 2));
  const end = Math.min(text.length, start + width);
  return (start > 0 ? '...' : '') + text.slice(start, end) + (end < text.length ? '...' : '');
}

/** The day and time a message was sent, in the reader's own clock. */
export function when(sec: number, now = Date.now()): string {
  const d = new Date(sec * 1000);
  const today = new Date(now);
  const sameDay = d.getFullYear() === today.getFullYear() && d.getMonth() === today.getMonth() && d.getDate() === today.getDate();
  const time = d.toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' });
  if (sameDay) return time;
  const day = d.toLocaleDateString(undefined, { day: 'numeric', month: 'short' });
  return `${day}, ${time}`;
}
