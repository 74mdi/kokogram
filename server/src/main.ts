// server: an alternative implementation of the Kokogram server. The Rust server is the canonical one.
import { existsSync, renameSync } from "node:fs";
import { Db } from "./db.ts";
import { serve } from "./server.ts";

/** KOKOGRAM_* first, then the pre-rename CORD_* name, like kokogram-core. */
function env(name: string): string | undefined {
  return process.env[name] ?? (name.startsWith("KOKOGRAM_") ? process.env[`CORD_${name.slice(5)}`] : undefined);
}

const bind = env("KOKOGRAM_BIND") ?? "0.0.0.0:8080";
const path = env("KOKOGRAM_DB") ?? "kokogram.db";
const trustProxy = env("KOKOGRAM_TRUST_PROXY") === "1";
const corsOrigin = env("KOKOGRAM_CORS_ORIGIN") ?? "";

// After the Cord to Kokogram rename the default file is kokogram.db: move an old cord.db (and WAL files) next to it once.
if (path.split("/").pop() === "kokogram.db") {
  const old = path.slice(0, -"kokogram.db".length) + "cord.db";
  if (!existsSync(path) && existsSync(old)) {
    renameSync(old, path);
    for (const s of ["-wal", "-shm"]) if (existsSync(old + s)) renameSync(old + s, path + s);
    console.error("server: renamed cord.db to kokogram.db");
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
console.error(`server listening on ${bind}, database ${path}`);
process.on("SIGINT", () => process.exit(0));
process.on("SIGTERM", () => process.exit(0));
