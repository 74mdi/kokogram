// Starts a real server process (the Bun one or the Rust one, chosen by KOKOGRAM_SERVER) and talks to it over HTTP and WebSocket.
// Every test file in this folder runs unchanged against both, which is the point: the two must behave the same.
import { mkdtempSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { decodeServer, encodeClient, type ClientMsg, type ServerMsg } from "../src/protocol.ts";

export const KIND = (process.env.KOKOGRAM_SERVER ?? "bun") as "bun" | "rust";
const root = resolve(import.meta.dir, "..");

export interface Running {
  url: string;
  ws: string;
  dbPath: string;
  stop(): Promise<void>;
}

function rustBinary(): string {
  const candidates = [process.env.KOKOGRAM_RUST_BIN, resolve(root, "../target/debug/kokogram-server"), resolve(root, "../target/release/kokogram-server")].filter(Boolean) as string[];
  const found = candidates.find((p) => existsSync(p));
  if (!found) throw new Error("no Rust server binary: run `cargo build -p kokogram-server` or set KOKOGRAM_RUST_BIN");
  return found;
}

let nextPort = 20000 + Math.floor(Math.random() * 20000);

export async function startServer(env: Record<string, string> = {}, dbPath?: string): Promise<Running> {
  const dir = dbPath ? "" : mkdtempSync(join(tmpdir(), "kokogram-conf-"));
  const db = dbPath ?? join(dir, "kokogram.db");
  for (let attempt = 0; attempt < 20; attempt++) {
    const port = nextPort++;
    const cmd = KIND === "rust" ? [rustBinary()] : [process.execPath, join(root, "src/main.ts")];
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

/** Owner with a server (and its default #general channel). */
export async function makeServer(api: Api, owner: User, name = "home") {
  const r = await api.post("/api/servers", { name }, owner.token);
  if (r.status !== 200) throw new Error(`create server: ${r.status} ${r.text}`);
  const sid: number = r.json.server_id;
  const st = await api.get("/api/state", owner.token);
  const server = st.json.servers.find((s: any) => s.id === sid);
  return { sid, general: server.channels[0].id as number };
}

export async function invite(api: Api, owner: User, sid: number, who: User): Promise<void> {
  const c = await api.post(`/api/servers/${sid}/invites`, {}, owner.token);
  const j = await api.post("/api/join", { code: c.json.code }, who.token);
  if (j.status !== 200) throw new Error(`join: ${j.status} ${j.text}`);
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
export async function connect(run: Running, token: string, lastSeen = 0): Promise<{ s: Socket; gap: boolean; username: string }> {
  const s = new Socket(run.ws);
  await s.opened;
  s.send({ t: "Hello", token, last_seen: lastSeen });
  const w = await s.nextOf("Welcome");
  return { s, gap: w.gap, username: w.username };
}
