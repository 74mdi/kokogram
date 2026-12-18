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
      return app.cors.apply(req, async () => {
        const url = new URL(req.url);
        if (url.pathname === "/healthz" && req.method === "GET") return new Response("ok", { headers: { "content-type": "text/plain; charset=utf-8" } });
        if (url.pathname === "/ws" && req.method === "GET") {
          const data: WsData = { app, stage: "hello", uid: 0, device: 0, username: "", conn: -1, helloTimer: null, req: 0 };
          if (server.upgrade(req, { data })) return undefined as unknown as Response;
          return new Response("expected a WebSocket upgrade", { status: 400 });
        }
        return handleRest(app, req, server);
      });
    },
    websocket,
  });
  // Undelivered mail expires after 30 days so the database stays small.
  const sweep = setInterval(() => db.sweepMailbox(MAIL_TTL_MS), 60 * 60 * 1000);
  sweep.unref();
  return { server, app };
}

/** Undelivered envelopes are kept this long, then deleted. */
export const MAIL_TTL_MS = 30 * 24 * 60 * 60 * 1000;
