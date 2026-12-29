// The Kokogram server: a blind ciphertext mailbox. Reads its settings from the environment, then serves.
import { Db } from "./db.ts";
import { LOG_REQUESTS, mailboxDays as mailboxDaysFromEnv, serve } from "./server.ts";

const bind = process.env.KOKOGRAM_BIND ?? "0.0.0.0:8080";
const path = process.env.KOKOGRAM_DB ?? "kokogram.db";
const trustProxy = process.env.KOKOGRAM_TRUST_PROXY === "1";
const corsOrigin = process.env.KOKOGRAM_CORS_ORIGIN ?? "";
// A device-test server signs up several accounts in a row from one address. The default stays five an hour.
const regBurst = Number(process.env.KOKOGRAM_REG_BURST ?? "5");
// How long undelivered mail is kept. Refused rather than guessed at if it is not a whole number of days.
let mailboxDays: number;
try {
  mailboxDays = mailboxDaysFromEnv(process.env.KOKOGRAM_MAILBOX_DAYS);
} catch (e) {
  console.error(String(e instanceof Error ? e.message : e));
  process.exit(1);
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
  serve(db, { hostname, port, trustProxy, corsOrigin, regBurst, mailboxDays });
} catch (e) {
  console.error(`cannot bind ${bind}:`, e);
  process.exit(1);
}
console.error(`server listening on ${bind}, database ${path}, request log ${LOG_REQUESTS ? "on" : "off"}`);
process.on("SIGINT", () => process.exit(0));
process.on("SIGTERM", () => process.exit(0));
