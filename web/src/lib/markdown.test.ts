import { describe, expect, it } from 'vitest';
import { parse, parseInline, safeHref, isRtl, type Inline } from './markdown';
import cases from '../../../docs/markdown-cases.json';
import { messageOk, mixedContent, normalizeUsername, passwordOk } from './rules';

describe('markdown-lite', () => {
  it('parses the supported syntax', () => {
    expect(parseInline('a **b** *c* `d` ||e||')).toEqual([
      { k: 'text', v: 'a ' }, { k: 'bold', c: [{ k: 'text', v: 'b' }] }, { k: 'text', v: ' ' },
      { k: 'italic', c: [{ k: 'text', v: 'c' }] }, { k: 'text', v: ' ' }, { k: 'code', v: 'd' }, { k: 'text', v: ' ' },
      { k: 'spoiler', c: [{ k: 'text', v: 'e' }] }
    ]);
    expect(parse('> q1\n> q2\nafter')).toEqual([{ k: 'quote', c: [[{ k: 'text', v: 'q1' }], [{ k: 'text', v: 'q2' }]] }, { k: 'p', c: [{ k: 'text', v: 'after' }] }]);
    expect(parse('```\nlet a = **1**\n```')).toEqual([{ k: 'pre', v: 'let a = **1**' }]);
  });
  it('keeps markup characters as text, never as HTML', () => {
    const payloads = ['<script>alert(1)</script>', '<img src=x onerror=alert(1)>', '"><svg onload=alert(1)>', '&lt;b&gt;'];
    for (const p of payloads) {
      const flat = JSON.stringify(parse(p));
      expect(flat).toContain('"k":"text"');
      expect(parse(p).every((b) => b.k === 'p')).toBe(true);
    }
  });
  it('only links http and https', () => {
    expect(safeHref('https://example.org/a?b=1')).toBe('https://example.org/a?b=1');
    for (const bad of ['javascript:alert(1)', 'data:text/html,<script>1</script>', 'vbscript:x', 'file:///etc/passwd', 'ftp://x.org', '//evil.org']) expect(safeHref(bad)).toBeNull();
    expect(parseInline('see javascript:alert(1) now')).toEqual([{ k: 'text', v: 'see javascript:alert(1) now' }]);
  });
  it('links bare URLs and leaves trailing punctuation out', () => {
    expect(parseInline('go to https://example.org/x.')).toEqual([{ k: 'text', v: 'go to ' }, { k: 'link', href: 'https://example.org/x', v: 'https://example.org/x' }, { k: 'text', v: '.' }]);
  });
  it('terminates on pathological input', () => {
    const t = Date.now();
    parse('*'.repeat(5000) + '`'.repeat(5000) + '|'.repeat(5000) + '> '.repeat(2000));
    expect(Date.now() - t).toBeLessThan(2000);
  });
});

/** The flat form kokogram-client-core produces: text plus style letters (b i s c x) and an optional @link. */
function flat(items: Inline[], st = ''): [string, string][] {
  const out: [string, string][] = [];
  const add = (v: string, f: string) => {
    const last = out[out.length - 1];
    if (last && last[1] === f && !f.includes('@') && !f.includes('c')) last[0] += v;
    else out.push([v, f]);
  };
  for (const n of items) {
    if (n.k === 'text') add(n.v, st);
    else if (n.k === 'code') add(n.v, [...st, 'c'].join(''));
    else if (n.k === 'link') add(n.v, st + '@' + n.href);
    else {
      const l = { bold: 'b', italic: 'i', strike: 's', spoiler: 'x' }[n.k];
      for (const [v, f] of flat(n.c, st + l)) add(v, f);
    }
  }
  return out.map(([v, f]) => [v, [...'bisxc'].filter((l) => f.replace(/@.*/, '').includes(l)).join('') + (f.includes('@') ? f.slice(f.indexOf('@')) : '')]);
}

describe('shared cases with kokogram-client-core', () => {
  it('parses the same', () => {
    for (const c of cases.inline) expect(flat(parseInline(c.in)), c.in).toEqual(c.out);
  });
  it('detects rtl the same', () => {
    for (const c of cases.rtl) expect(isRtl(c.in), c.in).toBe(c.out);
  });
});

describe('rules', () => {
  it('normalizes usernames like the server', () => {
    expect(normalizeUsername('Bob_1.x-y')).toEqual({ ok: true, name: 'bob_1.x-y' });
    expect(normalizeUsername('ab')).toEqual({ ok: false, error: 'too_short' });
    expect(normalizeUsername('a'.repeat(33))).toEqual({ ok: false, error: 'too_long' });
    expect(normalizeUsername('bob smith')).toEqual({ ok: false, error: 'bad_char' });
    expect(normalizeUsername('bøb')).toEqual({ ok: false, error: 'bad_char' });
  });
  it('checks password and message size in bytes', () => {
    expect(passwordOk('short')).toBe(false);
    expect(passwordOk('longenough')).toBe(true);
    expect(messageOk('x'.repeat(4000))).toBe(true);
    expect(messageOk('é'.repeat(2001))).toBe(false);
    expect(messageOk('   ')).toBe(false);
  });
});

describe('mixed content', () => {
  it('flags plain http servers from an https page, except localhost', () => {
    expect(mixedContent('https:', 'http://192.168.1.7:8080')).toBe(true);
    expect(mixedContent('https:', 'http://localhost:8080')).toBe(false);
    expect(mixedContent('https:', 'https://chat.example')).toBe(false);
    expect(mixedContent('http:', 'http://192.168.1.7:8080')).toBe(false);
    expect(mixedContent('https:', 'not a url')).toBe(false);
  });
});
