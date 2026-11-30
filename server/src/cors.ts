/** Minimal CORS for a web client hosted on another origin. Off unless KOKOGRAM_CORS_ORIGIN names origins (comma separated, or `*`). */
export class Cors {
  private any: boolean;
  private origins: string[];

  constructor(spec = "") {
    const items = spec.split(",").map((s) => s.trim()).filter(Boolean);
    this.any = items.includes("*");
    this.origins = items.filter((s) => s !== "*").map((s) => s.replace(/\/+$/, ""));
  }

  get enabled(): boolean {
    return this.any || this.origins.length > 0;
  }

  allow(origin: string): string | null {
    if (this.any) return "*";
    return this.origins.includes(origin) ? origin : null;
  }

  /** A preflight gets a clean 204 even when no origin is allowed. Allowed origins get the headers on every response. */
  apply(req: Request, next: () => Promise<Response> | Response): Promise<Response> | Response {
    const origin = req.headers.get("origin");
    const preflight = req.method === "OPTIONS" && req.headers.has("access-control-request-method");
    const allowed = origin ? this.allow(origin) : null;
    const finish = (resp: Response): Response => {
      // A WebSocket upgrade has already answered on the socket and returns nothing to decorate.
      if (allowed === null || resp === undefined) return resp;
      const h = new Headers(resp.headers);
      h.set("access-control-allow-origin", allowed);
      h.append("vary", "Origin");
      if (preflight) {
        h.set("access-control-allow-methods", "GET, POST, PUT, DELETE, OPTIONS");
        h.set("access-control-allow-headers", "authorization, content-type");
        h.set("access-control-max-age", "600");
      }
      return new Response(resp.body, { status: resp.status, statusText: resp.statusText, headers: h });
    };
    if (preflight) return finish(new Response(null, { status: 204 }));
    const r = next();
    return r instanceof Promise ? r.then(finish) : finish(r);
  }
}
