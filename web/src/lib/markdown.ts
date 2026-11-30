/**
 * Markdown-lite for chat: **bold**, *italic*, ~~strike~~, `code`, ``` fenced code ```, > quotes, ||spoilers||, links.
 * The parser returns a plain tree. render() builds DOM nodes with createElement and textContent only.
 * There is no innerHTML anywhere, so message text can never become markup.
 */
export type Inline =
  | { k: 'text'; v: string }
  | { k: 'bold' | 'italic' | 'strike' | 'spoiler'; c: Inline[] }
  | { k: 'code'; v: string }
  | { k: 'link'; href: string; v: string };

export type Block = { k: 'p'; c: Inline[] } | { k: 'quote'; c: Inline[][] } | { k: 'pre'; v: string };

const URL_RE = /^https?:\/\/[^\s<>"'`]+/i;

/** Only http and https links are produced. Everything else stays text. */
export function safeHref(raw: string): string | null {
  try {
    const u = new URL(raw);
    return u.protocol === 'http:' || u.protocol === 'https:' ? u.href : null;
  } catch {
    return null;
  }
}

export function parseInline(s: string, depth = 0): Inline[] {
  const out: Inline[] = [];
  let buf = '';
  const flush = () => {
    if (buf) out.push({ k: 'text', v: buf });
    buf = '';
  };
  let i = 0;
  while (i < s.length) {
    const rest = s.slice(i);
    if (rest[0] === '`') {
      const end = s.indexOf('`', i + 1);
      if (end > i + 1) {
        flush();
        out.push({ k: 'code', v: s.slice(i + 1, end) });
        i = end + 1;
        continue;
      }
    }
    const pair: [string, 'bold' | 'strike' | 'spoiler'][] = [['**', 'bold'], ['~~', 'strike'], ['||', 'spoiler']];
    let hit = false;
    for (const [mark, kind] of pair) {
      if (depth < 4 && rest.startsWith(mark)) {
        const end = s.indexOf(mark, i + 2);
        if (end > i + 2) {
          flush();
          out.push({ k: kind, c: parseInline(s.slice(i + 2, end), depth + 1) });
          i = end + 2;
          hit = true;
          break;
        }
      }
    }
    if (hit) continue;
    if (depth < 4 && rest[0] === '*' && rest[1] !== '*' && rest[1] !== ' ') {
      const end = s.indexOf('*', i + 1);
      if (end > i + 1 && s[end - 1] !== ' ') {
        flush();
        out.push({ k: 'italic', c: parseInline(s.slice(i + 1, end), depth + 1) });
        i = end + 1;
        continue;
      }
    }
    const m = (i === 0 || /[\s(]/.test(s[i - 1])) ? URL_RE.exec(rest) : null;
    if (m) {
      // Trailing punctuation belongs to the sentence, not the link.
      const raw = m[0].replace(/[.,;:!?)\]]+$/, '');
      const href = safeHref(raw);
      if (href) {
        flush();
        out.push({ k: 'link', href, v: raw });
        i += raw.length;
        continue;
      }
    }
    buf += s[i++];
  }
  flush();
  return out;
}

export function parse(src: string): Block[] {
  const lines = src.replace(/\r\n?/g, '\n').split('\n');
  const blocks: Block[] = [];
  let para: string[] = [];
  const flushPara = () => {
    if (para.length) blocks.push({ k: 'p', c: parseInline(para.join('\n')) });
    para = [];
  };
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (line.startsWith('```')) {
      const close = lines.indexOf('```', i + 1);
      if (close > i) {
        flushPara();
        blocks.push({ k: 'pre', v: lines.slice(i + 1, close).join('\n') });
        i = close;
        continue;
      }
    }
    if (line.startsWith('> ') || line === '>') {
      flushPara();
      const q: Inline[][] = [];
      while (i < lines.length && (lines[i].startsWith('> ') || lines[i] === '>')) q.push(parseInline(lines[i++].slice(2)));
      i--;
      blocks.push({ k: 'quote', c: q });
      continue;
    }
    para.push(line);
  }
  flushPara();
  return blocks;
}

function mentionNodes(doc: Document, value: string, mention?: string): Node[] {
  if (!mention) return [doc.createTextNode(value)];
  const escaped = mention.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const re = new RegExp(`(^|[^A-Za-z0-9_.-])(@${escaped})(?=$|[^A-Za-z0-9_.-])`, 'gi');
  const out: Node[] = [];
  let last = 0;
  for (const m of value.matchAll(re)) {
    const start = m.index ?? 0;
    const marker = m[1] ?? '';
    const at = start + marker.length;
    if (start > last) out.push(doc.createTextNode(value.slice(last, start)));
    if (marker) out.push(doc.createTextNode(marker));
    const e = doc.createElement('mark');
    e.className = 'mention';
    e.textContent = m[2];
    out.push(e);
    last = at + m[2].length;
  }
  if (last < value.length) out.push(doc.createTextNode(value.slice(last)));
  return out.length ? out : [doc.createTextNode(value)];
}

function inlineNodes(doc: Document, items: Inline[], mention?: string): Node[] {
  return items.flatMap((n) => {
    switch (n.k) {
      case 'text':
        return mentionNodes(doc, n.v, mention);
      case 'code': {
        const e = doc.createElement('code');
        e.textContent = n.v;
        return e;
      }
      case 'link': {
        const e = doc.createElement('a');
        e.setAttribute('href', n.href);
        e.setAttribute('rel', 'noopener noreferrer nofollow');
        e.setAttribute('target', '_blank');
        e.textContent = n.v;
        return e;
      }
      case 'spoiler': {
        const e = doc.createElement('span');
        e.className = 'spoiler';
        e.setAttribute('role', 'button');
        e.setAttribute('tabindex', '0');
        e.setAttribute('aria-label', 'Spoiler, activate to reveal');
        e.append(...inlineNodes(doc, n.c, mention));
        return e;
      }
      default: {
        const e = doc.createElement(n.k === 'bold' ? 'strong' : n.k === 'strike' ? 's' : 'em');
        e.append(...inlineNodes(doc, n.c, mention));
        return e;
      }
    }
  });
}

export function render(doc: Document, blocks: Block[], mention?: string): DocumentFragment {
  const f = doc.createDocumentFragment();
  for (const b of blocks) {
    if (b.k === 'pre') {
      const pre = doc.createElement('pre');
      const code = doc.createElement('code');
      code.textContent = b.v;
      pre.append(code);
      f.append(pre);
    } else if (b.k === 'quote') {
      const q = doc.createElement('blockquote');
      b.c.forEach((line, i) => {
        if (i) q.append(doc.createElement('br'));
        q.append(...inlineNodes(doc, line, mention));
      });
      f.append(q);
    } else {
      const p = doc.createElement('div');
      p.className = 'para';
      p.append(...inlineNodes(doc, b.c, mention));
      f.append(p);
    }
  }
  return f;
}

/** Right-to-left when the text has letters and every letter is from an RTL script (Arabic, Hebrew, Syriac, Thaana, N'Ko). Same rule as kokogram-client-core. */
export function isRtl(text: string): boolean {
  let letters = 0;
  for (const ch of text) {
    if (!/\p{L}/u.test(ch)) continue;
    const c = ch.codePointAt(0)!;
    if (!((c >= 0x590 && c <= 0x8ff) || (c >= 0xfb1d && c <= 0xfdff) || (c >= 0xfe70 && c <= 0xfeff))) return false;
    letters++;
  }
  return letters > 0;
}
