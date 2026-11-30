// koko-server-bun: an alternative implementation of the Koko server. The Rust server is the canonical one.
import { existsSync, renameSync } from "node:fs";
import { Db } from "./db.ts";
import { serve } from "./server.ts";

/** KOKO_* first, then the pre-rename CORD_* name, like koko-core. */
function env(name: string): string | undefined {
  return process.env[name] ?? (name.startsWith("KOKO_") ? process.env[`CORD_${name.slice(5)}`] : undefined);
}

const bind = env("KOKO_BIND") ?? "0.0.0.0:8080";
const path = env("KOKO_DB") ?? "koko.db";
const trustProxy = env("KOKO_TRUST_PROXY") === "1";
const corsOrigin = env("KOKO_CORS_ORIGIN") ?? "";

// After the Cord to Koko rename the default file is koko.db: move an old cord.db (and WAL files) next to it once.
if (path.split("/").pop() === "koko.db") {
  const old = path.slice(0, -"koko.db".length) + "cord.db";
  if (!existsSync(path) && existsSync(old)) {
    renameSync(old, path);
    for (const s of ["-wal", "-shm"]) if (existsSync(old + s)) renameSync(old + s, path + s);
    console.error("koko-server-bun: renamed cord.db to koko.db");
  }
}

const i = bind.lastIndexOf(":");
const hostname = bind.slice(0, i).replace(/^\[|\]$/g, "") || "0.0.0.0";
const port = Number(bind.slice(i + 1));
if (!Number.isInteger(port)) {
  console.error(`cannot bind ${bind}`);
  process.exit(1);
}

let db: Db;
try {
  db = new Db(path);
} catch (e) {
  console.error(`cannot open database ${path}:`, e);
  process.exit(1);
}

try {
  serve(db, { hostname, port, trustProxy, corsOrigin });
} catch (e) {
  console.error(`cannot bind ${bind}:`, e);
  process.exit(1);
}
console.error(`koko-server-bun listening on ${bind}, database ${path}`);
process.on("SIGINT", () => process.exit(0));
process.on("SIGTERM", () => process.exit(0));
