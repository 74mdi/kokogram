// Push to users with no live socket. UnifiedPush only: a plain POST of {"channel":..,"message":..} to the endpoint,
// so the distributor never sees message text. Web Push (VAPID plus payload encryption) is not implemented here;
// endpoints registered as webpush are stored and ignored. Endpoints that answer 404 or 410 are forgotten.
import type { Db } from "./db.ts";
import type { Hub } from "./hub.ts";
import type { Limiter } from "./limit.ts";

export interface PushDeps {
  db: Db;
  hub: Hub;
  limiter: Limiter;
  /** Replaceable in tests. */
  fetcher?: typeof fetch;
}

/** Called after a message is stored and broadcast. Returns at once; sends run in the background. */
export function afterMessage(d: PushDeps, author: number, users: number[], channel: number, message: number): void {
  const offline = users.filter((u) => u !== author && !d.hub.isOnline(u));
  if (offline.length === 0) return;
  const subs = d.db.pushTargets(offline).filter((s) => s.kind === "unifiedpush");
  if (subs.length === 0) return;
  const payload = JSON.stringify({ channel, message });
  const allowed = new Map<number, boolean>();
  for (const s of subs) {
    let ok = allowed.get(s.user_id);
    if (ok === undefined) {
      // At most one send burst per user per minute, across all of their endpoints.
      ok = d.limiter.allow(`push:${s.user_id}`, 3, 3 / 60);
      allowed.set(s.user_id, ok);
    }
    if (!ok) continue;
    void (d.fetcher ?? fetch)(s.endpoint, { method: "POST", body: payload, headers: { "content-type": "application/json", ttl: "86400" }, signal: AbortSignal.timeout(10_000) })
      .then((r) => {
        if (r.status === 404 || r.status === 410) d.db.forgetPush(s.endpoint);
      })
      .catch(() => {});
  }
}
