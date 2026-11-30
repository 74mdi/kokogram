// Starts a real Bun server process and talks to it over HTTP and WebSocket.
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { decodeServer, encodeClient, PROTOCOL_VERSION, type ClientMsg, type ServerMsg } from "../src/protocol.ts";


const root = resolve(import.meta.dir, "..");

export interface Running {
  url: string;
  ws: string;
  dbPath: string;
  stop(): Promise<void>;
}


let nextPort = 20000 + Math.floor(Math.random() * 20000);

export async function startServer(env: Record<string, string> = {}, dbPath?: string): Promise<Running> {
  const dir = dbPath ? "" : mkdtempSync(join(tmpdir(), "kokogram-conf-"));
  const db = dbPath ?? join(dir, "kokogram.db");
  for (let attempt = 0; attempt < 20; attempt++) {
    const port = nextPort++;
    const cmd = [process.execPath, join(root, "src/main.ts")];
    const proc = Bun.spawn(cmd, {
      env: { ...process.env, KOKOGRAM_BIND: `127.0.0.1:${port}`, KOKOGRAM_DB: db, KOKOGRAM_TRUST_PROXY: "1", ...env },
      stdout: "ignore",
      stderr: "pipe",
    });
    const url = `http://127.0.0.1:${port}`;
    let up = false;
    for (let i = 0; i < 100 && !up; i++) {
      if (proc.exitCode !== null) break;
      try {
        const r = await fetch(`${url}/healthz`);
        up = r.ok;
      } catch {
        await Bun.sleep(30);
      }
    }
    if (up) {
      return {
        url,
        ws: `ws://127.0.0.1:${port}/ws`,
        dbPath: db,
        async stop() {
          proc.kill();
          await proc.exited;
        },
      };
    }
    proc.kill();
  }
  throw new Error("server did not start");
}

let ipSeq = 1;
/** A fresh fake client address per request so the per-IP rate limits never get in the way (the server trusts X-Forwarded-For here). */
export const freshIp = () => `10.${(ipSeq >> 16) & 255}.${(ipSeq >> 8) & 255}.${ipSeq++ & 255}`;

export interface Reply {
  status: number;
  json: any;
  text: string;
  headers: Headers;
}

export class Api {
  constructor(public url: string) {}

  async raw(method: string, path: string, init: { body?: string | Uint8Array; token?: string | null; headers?: Record<string, string>; json?: boolean } = {}): Promise<Reply> {
    const headers: Record<string, string> = { "x-forwarded-for": freshIp(), ...(init.headers ?? {}) };
    if (init.token) headers.authorization = `Bearer ${init.token}`;
    if (init.json !== false && init.body !== undefined && !headers["content-type"]) headers["content-type"] = "application/json";
    const r = await fetch(this.url + path, { method, headers, body: init.body as BodyInit | undefined });
    const text = await r.text();
    let json: any = null;
    try {
      json = JSON.parse(text);
    } catch {
      json = null;
    }
    return { status: r.status, json, text, headers: r.headers };
  }

  call(method: string, path: string, body?: unknown, token?: string | null): Promise<Reply> {
    return this.raw(method, path, { body: body === undefined ? undefined : JSON.stringify(body), token });
  }
  get = (path: string, token?: string | null) => this.call("GET", path, undefined, token);
  post = (path: string, body: unknown, token?: string | null) => this.call("POST", path, body, token);
  put = (path: string, body: unknown, token?: string | null) => this.call("PUT", path, body, token);
  del = (path: string, token?: string | null) => this.call("DELETE", path, undefined, token);
}

let nameSeq = 0;
const run = Math.random().toString(36).slice(2, 6);
export const uname = (prefix = "u") => `${prefix}${run}${(nameSeq++).toString(36)}`;
export const PASSWORD = "correct-horse-battery";

export interface User {
  name: string;
  token: string;
}

export async function makeUser(api: Api, name = uname()): Promise<User> {
  const r = await api.post("/api/register", { username: name, password: PASSWORD });
  if (r.status !== 200) throw new Error(`register ${name}: ${r.status} ${r.text}`);
  return { name: r.json.username, token: r.json.token };
}

/** The device id behind a token, from GET /api/devices. */
export async function deviceId(api: Api, token: string): Promise<number> {
  const r = await api.get("/api/devices", token);
  if (r.status !== 200) throw new Error(`devices: ${r.status} ${r.text}`);
  return (r.json as any[]).find((d) => d.current).id as number;
}

/** Opens the dm between two users and returns its chat id. */
export async function makeChat(api: Api, from: User, other: User): Promise<number> {
  const r = await api.post("/api/chats", { username: other.name }, from.token);
  if (r.status !== 200) throw new Error(`open chat: ${r.status} ${r.text}`);
  return r.json.chat_id as number;
}

export class Socket {
  private q: ServerMsg[] = [];
  private waiters: (() => void)[] = [];
  closed = false;
  closeCode: number | null = null;
  rawFrames: Uint8Array[] = [];
  private ws: WebSocket;
  opened: Promise<void>;

  constructor(url: string) {
    this.ws = new WebSocket(url);
    this.ws.binaryType = "arraybuffer";
    this.opened = new Promise((res, rej) => {
      this.ws.onopen = () => res();
      this.ws.onerror = () => rej(new Error("websocket error"));
    });
    this.ws.onmessage = (e) => {
      if (typeof e.data === "string") return;
      const b = new Uint8Array(e.data as ArrayBuffer);
      this.rawFrames.push(b);
      const m = decodeServer(b);
      if (m) this.q.push(m);
      this.wake();
    };
    this.ws.onclose = (e) => {
      this.closed = true;
      this.closeCode = e.code;
      this.wake();
    };
  }

  private wake() {
    for (const w of this.waiters.splice(0)) w();
  }

  send(m: ClientMsg) {
    this.ws.send(encodeClient(m));
  }
  sendRaw(b: Uint8Array) {
    this.ws.send(b);
  }
  sendText(s: string) {
    this.ws.send(s);
  }
  close() {
    this.ws.close();
  }

  /** The next frame matching `pred` (others are skipped), or throws after `ms`. */
  async next(pred: (m: ServerMsg) => boolean = () => true, ms = 3000): Promise<ServerMsg> {
    const end = Date.now() + ms;
    for (;;) {
      const i = this.q.findIndex(pred);
      if (i >= 0) return this.q.splice(i, 1)[0]!;
      const left = end - Date.now();
      if (left <= 0) throw new Error(`timed out waiting for a frame; queued: ${JSON.stringify(this.q.map((m) => m.t))}`);
      await new Promise<void>((res) => {
        this.waiters.push(res);
        setTimeout(res, left);
      });
    }
  }

  nextOf<T extends ServerMsg["t"]>(t: T, ms = 3000): Promise<Extract<ServerMsg, { t: T }>> {
    return this.next((m) => m.t === t, ms) as Promise<Extract<ServerMsg, { t: T }>>;
  }

  /** Asserts no frame matching `pred` shows up within `ms`. */
  async none(pred: (m: ServerMsg) => boolean = () => true, ms = 250): Promise<void> {
    await Bun.sleep(ms);
    const hit = this.q.find(pred);
    if (hit) throw new Error(`unexpected frame ${JSON.stringify(hit)}`);
  }

  async untilClosed(ms = 3000): Promise<void> {
    const end = Date.now() + ms;
    while (!this.closed) {
      if (Date.now() > end) throw new Error("socket did not close");
      await new Promise<void>((res) => {
        this.waiters.push(res);
        setTimeout(res, 50);
      });
    }
  }
}

/** Opens a socket, says Hello and waits for Welcome. */
export async function connect(run: Running, token: string): Promise<{ s: Socket; username: string }> {
  const s = new Socket(run.ws);
  await s.opened;
  s.send({ t: "Hello", token, version: PROTOCOL_VERSION });
  const w = await s.nextOf("Welcome");
  return { s, username: w.username };
}

/** Only the Bun server remains; kept in test names so history reads the same. */
export const KIND = "bun";
