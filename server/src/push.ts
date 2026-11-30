// Push to users with no live socket. UnifiedPush only for now: a plain POST of {"chat":..,"message":..} to the endpoint,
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

/** Called after envelopes are stored and delivered. Returns at once; sends run in the background. */
export function afterEnvelopes(d: PushDeps, author: number, targets: { uid: number; device_id: number }[], chat: number): void {
  const offline = [...new Set(targets.filter((t) => t.uid !== author && !d.hub.deviceOnline(t.uid, t.device_id)).map((t) => t.uid))];
  if (offline.length === 0) return;
  const subs = d.db.pushTargets(offline).filter((s) => s.kind === "unifiedpush");
  if (subs.length === 0) return;
  // The payload carries nothing about the message: just a nudge to connect.
  const payload = JSON.stringify({ chat });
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
