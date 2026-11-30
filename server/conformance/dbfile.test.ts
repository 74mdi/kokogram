// A database written by one server must open and work in the other. It starts both binaries itself, so it does not depend on KOKOGRAM_SERVER.
import { describe, expect, test } from "bun:test";
import { existsSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { Api, PASSWORD, connect, uname } from "./harness.ts";

const rustBin = process.env.KOKOGRAM_RUST_BIN ?? resolve(import.meta.dir, "../../target/debug/kokogram-server");
const both = existsSync(rustBin);

describe.skipIf(!both)("a database file moves between the Rust and Bun servers", () => {
  test.each([["bun", "rust"], ["rust", "bun"]] as const)("written by %s, read by %s", async (first, second) => {
    const db = join(mkdtempSync(join(tmpdir(), "kokogram-x-")), "x.db");
    // startServer picks the binary from KOKOGRAM_SERVER at import time, so spawn directly for each side.
    const spawn = async (kind: "bun" | "rust") => {
      const port = 41000 + Math.floor(Math.random() * 9000);
      const cmd = kind === "rust" ? [rustBin] : [process.execPath, resolve(import.meta.dir, "../src/main.ts")];
      const proc = Bun.spawn(cmd, { env: { ...process.env, KOKOGRAM_BIND: `127.0.0.1:${port}`, KOKOGRAM_DB: db, KOKOGRAM_TRUST_PROXY: "1" }, stdout: "ignore", stderr: "ignore" });
      const url = `http://127.0.0.1:${port}`;
      for (let i = 0; i < 100; i++) {
        try {
          if ((await fetch(`${url}/healthz`)).ok) break;
        } catch {
          await Bun.sleep(30);
        }
      }
      return { url, ws: `ws://127.0.0.1:${port}/ws`, dbPath: db, async stop() { proc.kill(); await proc.exited; } };
    };
    const name = uname("x");
    const a = await spawn(first);
    const api = new Api(a.url);
    const reg = await api.post("/api/register", { username: name, password: PASSWORD });
    const sid = (await api.post("/api/servers", { name: "moved" }, reg.json.token)).json.server_id;
    const ch = (await api.get("/api/state", reg.json.token)).json.servers[0].channels[0].id;
    const c = await connect(a, reg.json.token);
    c.s.send({ t: "Send", channel_id: ch, client_id: "k1", content: "from " + first, reply_to: null });
    await c.s.nextOf("Ack");
    c.s.close();
    await a.stop();

    const b = await spawn(second);
    const api2 = new Api(b.url);
    const login = await api2.post("/api/login", { username: name, password: PASSWORD });
    expect(login.status).toBe(200);
    const st = (await api2.get("/api/state", reg.json.token)).json;
    expect(st.servers[0].id).toBe(sid);
    const hist = (await api2.get(`/api/channels/${ch}/messages`, login.json.token)).json;
    expect(hist.map((m: any) => m.content)).toEqual(["from " + first]);
    await b.stop();
  });
});
