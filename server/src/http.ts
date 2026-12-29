// Small helpers that reproduce how the Rust server (axum) answers: the same status codes for the same mistakes.
import { DbError } from "./db.ts";

export class ApiError extends Error {
  constructor(public status: number, message: string, public plain = false) {
    super(message);
  }
}

export function toApiError(e: unknown): ApiError {
  if (e instanceof ApiError) return e;
  if (e instanceof DbError) {
    switch (e.kind) {
      case "invalid": return new ApiError(400, e.message);
      case "conflict": return new ApiError(409, e.message);
      case "not_found": return new ApiError(404, "not found");
      // A block is the one forbidden case with something to say. The server does not tell the sender who blocked whom -
      // it cannot honestly tell whether they blocked the other person or the other person blocked them - so it says what
      // is true from where the sender stands: this person cannot be messaged.
      case "forbidden": {
        if (e.message === "blocked") return new ApiError(403, "you cannot message this person");
        // A member the server will not put in a group is a different thing from a message it will not carry: the person
        // was adding someone to a group, not writing to them, so the sentence has to fit the card that asked. The server
        // still cannot say which of the two blocked the other.
        if (e.message.startsWith("blocked:")) {
          return new ApiError(403, `${e.message.slice("blocked:".length)} cannot be added to this group: one of you has blocked the other`);
        }
        return new ApiError(403, e.message || "forbidden");
      }
      case "auth": return new ApiError(401, "invalid username or password");
      default: console.error("internal error:", e.message); return new ApiError(500, "internal error");
    }
  }
  console.error("internal error:", e);
  return new ApiError(500, "internal error");
}

export function jsonResponse(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json" } });
}

export function errorResponse(e: ApiError): Response {
  if (e.plain) return new Response(e.message, { status: e.status, headers: { "content-type": "text/plain; charset=utf-8" } });
  return jsonResponse({ error: e.message }, e.status);
}

export const MAX_BODY = 16 * 1024;

/** An i64 path segment. Anything else is a 400, like axum's Path extractor. */
export function pathInt(s: string): number {
  if (!/^[+-]?\d+$/.test(s)) throw new ApiError(400, `Invalid URL: cannot parse \`${s}\` as an integer`, true);
  const n = Number(s);
  if (!Number.isSafeInteger(n)) throw new ApiError(400, "Invalid URL: number out of range", true);
  return n;
}

/** Reads a JSON object body the way axum's Json extractor does: 415 without a JSON content type, 413 over 16 KiB, 400 for bad JSON. */
export async function jsonBody(req: Request): Promise<Record<string, unknown>> {
  const ct = req.headers.get("content-type") ?? "";
  const mime = ct.split(";")[0]!.trim().toLowerCase();
  if (!(mime === "application/json" || (mime.startsWith("application/") && mime.endsWith("+json")))) {
    throw new ApiError(415, "Expected request with `Content-Type: application/json`", true);
  }
  const declared = Number(req.headers.get("content-length") ?? "0");
  if (declared > MAX_BODY) throw new ApiError(413, "length limit exceeded", true);
  const buf = new Uint8Array(await req.arrayBuffer());
  if (buf.length > MAX_BODY) throw new ApiError(413, "length limit exceeded", true);
  let v: unknown;
  try {
    v = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(buf));
  } catch {
    throw new ApiError(400, "Failed to parse the request body as JSON", true);
  }
  if (typeof v !== "object" || v === null || Array.isArray(v)) throw bad("expected an object");
  return v as Record<string, unknown>;
}

/** A body that parsed as JSON but has the wrong shape: 422. */
export function bad(why: string): ApiError {
  return new ApiError(422, `Failed to deserialize the JSON body into the target type: ${why}`, true);
}

export function reqStr(o: Record<string, unknown>, k: string): string {
  const v = o[k];
  if (typeof v !== "string") throw bad(`missing or invalid field \`${k}\``);
  return v;
}
export function optStr(o: Record<string, unknown>, k: string): string | null {
  const v = o[k];
  if (v === undefined || v === null) return null;
  if (typeof v !== "string") throw bad(`invalid field \`${k}\``);
  return v;
}
export function optInt(o: Record<string, unknown>, k: string): number | null {
  const v = o[k];
  if (v === undefined || v === null) return null;
  if (typeof v !== "number" || !Number.isSafeInteger(v)) throw bad(`invalid field \`${k}\``);
  return v;
}

/** The query string as axum's Query<T> sees it: an unparsable number is a 400. */
export function queryInt(url: URL, k: string, unsigned: boolean): number | null {
  const v = url.searchParams.get(k);
  if (v === null) return null;
  if (!(unsigned ? /^\+?\d+$/ : /^[+-]?\d+$/).test(v)) throw new ApiError(400, `Failed to deserialize query string: invalid ${k}`, true);
  const n = Number(v);
  if (!Number.isSafeInteger(n)) throw new ApiError(400, `Failed to deserialize query string: ${k} out of range`, true);
  return n;
}
