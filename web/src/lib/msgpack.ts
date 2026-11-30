/**
 * The small part of MessagePack the Kokogram protocol uses: nil, bool, integers, str, arrays, maps.
 * About 100 lines instead of a dependency. Floats and bin are not part of the protocol.
 */
export type MP = null | boolean | number | string | MP[] | { [k: string]: MP };

const enc = new TextEncoder();
const dec = new TextDecoder('utf-8', { fatal: true });

export function encode(v: MP): Uint8Array {
  const out: number[] = [];
  put(v, out);
  return Uint8Array.from(out);
}

function put(v: MP, o: number[]): void {
  if (v === null) o.push(0xc0);
  else if (typeof v === 'boolean') o.push(v ? 0xc3 : 0xc2);
  else if (typeof v === 'number') putInt(v, o);
  else if (typeof v === 'string') {
    const b = enc.encode(v);
    const n = b.length;
    if (n < 32) o.push(0xa0 | n);
    else if (n < 256) o.push(0xd9, n);
    else if (n < 65536) o.push(0xda, n >> 8, n & 255);
    else o.push(0xdb, (n >>> 24) & 255, (n >> 16) & 255, (n >> 8) & 255, n & 255);
    for (const x of b) o.push(x);
  } else if (Array.isArray(v)) {
    head(v.length, 0x90, 0xdc, o);
    for (const x of v) put(x, o);
  } else {
    const ks = Object.keys(v);
    head(ks.length, 0x80, 0xde, o);
    for (const k of ks) {
      put(k, o);
      put(v[k], o);
    }
  }
}

function head(n: number, fix: number, b16: number, o: number[]): void {
  if (n < 16) o.push(fix | n);
  else if (n < 65536) o.push(b16, n >> 8, n & 255);
  else throw new RangeError('collection too large');
}

function putInt(n: number, o: number[]): void {
  if (!Number.isSafeInteger(n)) throw new RangeError('not a safe integer');
  if (n >= 0) {
    if (n < 128) o.push(n);
    else if (n < 256) o.push(0xcc, n);
    else if (n < 65536) o.push(0xcd, n >> 8, n & 255);
    else if (n < 4294967296) o.push(0xce, (n >>> 24) & 255, (n >>> 16) & 255, (n >>> 8) & 255, n & 255);
    else {
      const hi = Math.floor(n / 4294967296);
      const lo = n >>> 0;
      o.push(0xcf, (hi >>> 24) & 255, (hi >>> 16) & 255, (hi >>> 8) & 255, hi & 255, (lo >>> 24) & 255, (lo >>> 16) & 255, (lo >>> 8) & 255, lo & 255);
    }
  } else if (n >= -32) o.push(0xe0 | (n + 32));
  else if (n >= -128) o.push(0xd0, n & 255);
  else if (n >= -32768) o.push(0xd1, (n >> 8) & 255, n & 255);
  else if (n >= -2147483648) o.push(0xd2, (n >> 24) & 255, (n >> 16) & 255, (n >> 8) & 255, n & 255);
  else {
    const hi = Math.floor(n / 4294967296);
    const lo = n - hi * 4294967296;
    o.push(0xd3, (hi >> 24) & 255, (hi >> 16) & 255, (hi >> 8) & 255, hi & 255, (lo >>> 24) & 255, (lo >>> 16) & 255, (lo >>> 8) & 255, lo & 255);
  }
}

/** Decodes one value. Throws on truncated input, unknown types, trailing bytes and nesting over 16. */
export function decode(b: Uint8Array): MP {
  const r = { b, i: 0 };
  const v = get(r, 0);
  if (r.i !== b.length) throw new Error('trailing bytes');
  return v;
}

type R = { b: Uint8Array; i: number };

function need(r: R, n: number): void {
  if (r.i + n > r.b.length) throw new Error('truncated');
}
function u(r: R, n: number): number {
  need(r, n);
  let x = 0;
  for (let k = 0; k < n; k++) x = x * 256 + r.b[r.i++];
  return x;
}
function s(r: R, n: number): number {
  if (n === 8) {
    const hi = s(r, 4);
    const v = hi * 4294967296 + u(r, 4);
    if (!Number.isSafeInteger(v)) throw new Error('integer out of range');
    return v;
  }
  const x = u(r, n);
  const half = 2 ** (8 * n - 1);
  const v = x >= half ? x - 2 * half : x;
  if (!Number.isSafeInteger(v)) throw new Error('integer out of range');
  return v;
}
function str(r: R, n: number): string {
  need(r, n);
  const v = dec.decode(r.b.subarray(r.i, r.i + n));
  r.i += n;
  return v;
}
function arr(r: R, n: number, d: number): MP[] {
  if (n > r.b.length - r.i) throw new Error('truncated');
  const a: MP[] = [];
  for (let k = 0; k < n; k++) a.push(get(r, d + 1));
  return a;
}
function map(r: R, n: number, d: number): { [k: string]: MP } {
  if (n * 2 > r.b.length - r.i) throw new Error('truncated');
  const m: { [k: string]: MP } = Object.create(null);
  for (let k = 0; k < n; k++) {
    const key = get(r, d + 1);
    if (typeof key !== 'string') throw new Error('map key must be a string');
    m[key] = get(r, d + 1);
  }
  return m;
}

function get(r: R, d: number): MP {
  if (d > 16) throw new Error('nested too deep');
  need(r, 1);
  const t = r.b[r.i++];
  if (t < 0x80) return t;
  if (t >= 0xe0) return t - 256;
  if (t >= 0xa0 && t < 0xc0) return str(r, t & 31);
  if (t >= 0x90 && t < 0xa0) return arr(r, t & 15, d);
  if (t >= 0x80 && t < 0x90) return map(r, t & 15, d);
  switch (t) {
    case 0xc0: return null;
    case 0xc2: return false;
    case 0xc3: return true;
    case 0xcc: return u(r, 1);
    case 0xcd: return u(r, 2);
    case 0xce: return u(r, 4);
    case 0xcf: {
      const v = u(r, 8);
      if (!Number.isSafeInteger(v)) throw new Error('integer out of range');
      return v;
    }
    case 0xd0: return s(r, 1);
    case 0xd1: return s(r, 2);
    case 0xd2: return s(r, 4);
    case 0xd3: return s(r, 8);
    case 0xd9: return str(r, u(r, 1));
    case 0xda: return str(r, u(r, 2));
    case 0xdb: return str(r, u(r, 4));
    case 0xdc: return arr(r, u(r, 2), d);
    case 0xde: return map(r, u(r, 2), d);
    default: throw new Error('unsupported type 0x' + t.toString(16));
  }
}
