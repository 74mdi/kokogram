// MessagePack, only what the Kokogram wire format uses. Integers take the smallest width, like rmp-serde,
// so frames are byte for byte what the Rust server sends.

export type Value = null | boolean | number | string | Uint8Array | Value[] | { [k: string]: Value };

const enc = new TextEncoder();
const dec = new TextDecoder("utf-8", { fatal: true });

export function encode(v: Value): Uint8Array {
  const out: number[] = [];
  put(out, v);
  return Uint8Array.from(out);
}

function put(o: number[], v: Value): void {
  if (v === null) return void o.push(0xc0);
  if (v === false) return void o.push(0xc2);
  if (v === true) return void o.push(0xc3);
  if (typeof v === "number") return putInt(o, v);
  if (typeof v === "string") {
    const b = enc.encode(v);
    const n = b.length;
    if (n < 32) o.push(0xa0 | n);
    else if (n < 256) o.push(0xd9, n);
    else if (n < 65536) o.push(0xda, n >> 8, n & 255);
    else o.push(0xdb, (n >>> 24) & 255, (n >> 16) & 255, (n >> 8) & 255, n & 255);
    for (const x of b) o.push(x);
    return;
  }
  if (v instanceof Uint8Array) {
    const n = v.length;
    if (n < 256) o.push(0xc4, n);
    else if (n < 65536) o.push(0xc5, n >> 8, n & 255);
    else o.push(0xc6, (n >>> 24) & 255, (n >> 16) & 255, (n >> 8) & 255, n & 255);
    for (const x of v) o.push(x);
    return;
  }
  if (Array.isArray(v)) {
    const n = v.length;
    if (n < 16) o.push(0x90 | n);
    else if (n < 65536) o.push(0xdc, n >> 8, n & 255);
    else o.push(0xdd, (n >>> 24) & 255, (n >> 16) & 255, (n >> 8) & 255, n & 255);
    for (const x of v) put(o, x);
    return;
  }
  const keys = Object.keys(v);
  const n = keys.length;
  if (n < 16) o.push(0x80 | n);
  else if (n < 65536) o.push(0xde, n >> 8, n & 255);
  else o.push(0xdf, (n >>> 24) & 255, (n >> 16) & 255, (n >> 8) & 255, n & 255);
  for (const k of keys) {
    put(o, k);
    put(o, v[k] as Value);
  }
}

function putInt(o: number[], n: number): void {
  if (!Number.isInteger(n)) {
    const b = new DataView(new ArrayBuffer(8));
    b.setFloat64(0, n);
    o.push(0xcb);
    for (let i = 0; i < 8; i++) o.push(b.getUint8(i));
    return;
  }
  if (n >= 0) {
    if (n < 128) o.push(n);
    else if (n < 256) o.push(0xcc, n);
    else if (n < 65536) o.push(0xcd, n >> 8, n & 255);
    else if (n < 4294967296) o.push(0xce, (n >>> 24) & 255, (n >>> 16) & 255, (n >>> 8) & 255, n & 255);
    else {
      const b = new DataView(new ArrayBuffer(8));
      b.setBigUint64(0, BigInt(n));
      o.push(0xcf);
      for (let i = 0; i < 8; i++) o.push(b.getUint8(i));
    }
    return;
  }
  if (n >= -32) o.push(n & 255);
  else if (n >= -128) o.push(0xd0, n & 255);
  else if (n >= -32768) o.push(0xd1, (n >> 8) & 255, n & 255);
  else if (n >= -2147483648) o.push(0xd2, (n >> 24) & 255, (n >> 16) & 255, (n >> 8) & 255, n & 255);
  else {
    const b = new DataView(new ArrayBuffer(8));
    b.setBigInt64(0, BigInt(n));
    o.push(0xd3);
    for (let i = 0; i < 8; i++) o.push(b.getUint8(i));
  }
}

export class DecodeError extends Error {}

/** Decodes exactly one value; trailing bytes are an error. */
export function decode(b: Uint8Array): Value {
  const r = { b, i: 0, v: new DataView(b.buffer, b.byteOffset, b.byteLength), depth: 0 };
  const v = take(r);
  if (r.i !== b.length) throw new DecodeError("trailing bytes");
  return v;
}

type R = { b: Uint8Array; i: number; v: DataView; depth: number };

function need(r: R, n: number): void {
  if (r.i + n > r.b.length) throw new DecodeError("truncated");
}

function len(r: R, width: 1 | 2 | 4): number {
  need(r, width);
  const n = width === 1 ? r.v.getUint8(r.i) : width === 2 ? r.v.getUint16(r.i) : r.v.getUint32(r.i);
  r.i += width;
  return n;
}

function str(r: R, n: number): string {
  need(r, n);
  const s = r.b.subarray(r.i, r.i + n);
  r.i += n;
  try {
    return dec.decode(s);
  } catch {
    throw new DecodeError("invalid utf-8");
  }
}

function arr(r: R, n: number): Value[] {
  if (n > r.b.length - r.i) throw new DecodeError("length exceeds input");
  if (++r.depth > 32) throw new DecodeError("too deep");
  const a: Value[] = [];
  for (let k = 0; k < n; k++) a.push(take(r));
  r.depth--;
  return a;
}

function map(r: R, n: number): { [k: string]: Value } {
  if (n * 2 > r.b.length - r.i) throw new DecodeError("length exceeds input");
  if (++r.depth > 32) throw new DecodeError("too deep");
  const m: { [k: string]: Value } = Object.create(null);
  for (let k = 0; k < n; k++) {
    const key = take(r);
    if (typeof key !== "string") throw new DecodeError("map keys must be strings");
    m[key] = take(r);
  }
  r.depth--;
  return m;
}

function take(r: R): Value {
  need(r, 1);
  const t = r.b[r.i++] as number;
  if (t < 0x80) return t;
  if (t >= 0xe0) return t - 256;
  if (t >= 0xa0 && t <= 0xbf) return str(r, t & 31);
  if (t >= 0x90 && t <= 0x9f) return arr(r, t & 15);
  if (t >= 0x80 && t <= 0x8f) return map(r, t & 15);
  switch (t) {
    case 0xc0: return null;
    case 0xc2: return false;
    case 0xc3: return true;
    case 0xc4: { const n = len(r, 1); need(r, n); const s = r.b.slice(r.i, r.i + n); r.i += n; return s; }
    case 0xc5: { const n = len(r, 2); need(r, n); const s = r.b.slice(r.i, r.i + n); r.i += n; return s; }
    case 0xc6: { const n = len(r, 4); need(r, n); const s = r.b.slice(r.i, r.i + n); r.i += n; return s; }
    case 0xca: { need(r, 4); const x = r.v.getFloat32(r.i); r.i += 4; return x; }
    case 0xcb: { need(r, 8); const x = r.v.getFloat64(r.i); r.i += 8; return x; }
    case 0xcc: { need(r, 1); return r.b[r.i++] as number; }
    case 0xcd: { need(r, 2); const x = r.v.getUint16(r.i); r.i += 2; return x; }
    case 0xce: { need(r, 4); const x = r.v.getUint32(r.i); r.i += 4; return x; }
    case 0xcf: { need(r, 8); const x = r.v.getBigUint64(r.i); r.i += 8; return Number(x); }
    case 0xd0: { need(r, 1); const x = r.v.getInt8(r.i); r.i += 1; return x; }
    case 0xd1: { need(r, 2); const x = r.v.getInt16(r.i); r.i += 2; return x; }
    case 0xd2: { need(r, 4); const x = r.v.getInt32(r.i); r.i += 4; return x; }
    case 0xd3: { need(r, 8); const x = r.v.getBigInt64(r.i); r.i += 8; return Number(x); }
    case 0xd9: return str(r, len(r, 1));
    case 0xda: return str(r, len(r, 2));
    case 0xdb: return str(r, len(r, 4));
    case 0xdc: return arr(r, len(r, 2));
    case 0xdd: return arr(r, len(r, 4));
    case 0xde: return map(r, len(r, 2));
    case 0xdf: return map(r, len(r, 4));
    default: throw new DecodeError(`unsupported type byte 0x${t.toString(16)}`);
  }
}
