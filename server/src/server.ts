import { App, handleRest, type AppOptions } from "./app.ts";
import { Db } from "./db.ts";
import { websocket, type WsData } from "./ws.ts";

export { App, Db };

/** Starts the server. Use port 0 to let the OS pick one. */
export function serve(db: Db, opts: AppOptions & { hostname?: string; port: number }) {
  const app = new App(db, opts);
  const server = Bun.serve<WsData>({
    hostname: opts.hostname ?? "0.0.0.0",
    port: opts.port,
    async fetch(req, server) {
      const started = performance.now();
      const logged = new URL(req.url);
      const res = await app.cors.apply(req, async () => {
        const url = new URL(req.url);
        if (url.pathname === "/healthz" && req.method === "GET") return new Response("ok", { headers: { "content-type": "text/plain; charset=utf-8" } });
        if (url.pathname === "/ws" && req.method === "GET") {
          const data: WsData = { app, stage: "hello", uid: 0, device: 0, username: "", conn: -1, helloTimer: null, req: 0 };
          if (server.upgrade(req, { data })) return undefined as unknown as Response;
          return new Response("expected a WebSocket upgrade", { status: 400 });
        }
        return handleRest(app, req, server);
      });
      // One line per request, so an operator - and a failed device run - can see what the server was asked and what it
      // said. The path only: a query string can carry a search term and a header can carry a token, and neither belongs
      // in a log. A WebSocket upgrade has no response, and it is logged as the 101 it becomes.
      logRequest(req.method, logged.pathname, res?.status ?? 101, performance.now() - started);
      return res;
    },
    websocket,
  });
  // Undelivered mail expires after 30 days so the database stays small.
  const sweep = setInterval(() => db.sweepMailbox(MAIL_TTL_MS), 60 * 60 * 1000);
  sweep.unref();
  return { server, app };
}

/**
 * Whether each request is logged. Off unless `KOKOGRAM_LOG_REQUESTS=1`, and that default is deliberate: this is an
 * end-to-end encrypted messenger, and a request log is metadata - which chat, when, how often - which is exactly the
 * category the encryption is meant to leave alone. A dev or test server turns it on to answer a question; a shipped
 * server leaves no trail. `main.ts` reports which way it went in its startup line.
 */
export const LOG_REQUESTS = process.env.KOKOGRAM_LOG_REQUESTS === "1";

function logRequest(method: string, path: string, status: number, ms: number) {
  if (!LOG_REQUESTS) return;
  console.error(`${method} ${path} ${status} ${ms.toFixed(1)}ms`);
}

/** Undelivered envelopes are kept this long, then deleted. */
export const MAIL_TTL_MS = 30 * 24 * 60 * 60 * 1000;
