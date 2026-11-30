// Push to users with no live socket. UnifiedPush is a plain POST of {"chat":..} to the endpoint; Web Push sends the same
// bytes encrypted for the browser (RFC 8291) and signed with the server's VAPID key. Either way the push service never
// sees message text. Endpoints that answer 404 or 410 are forgotten.
import type { Db, PushSub } from "./db.ts";
import type { Hub } from "./hub.ts";
import type { Limiter } from "./limit.ts";
import { encryptPush, loadVapid, vapidAuth } from "./webpush.ts";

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
  const subs = d.db.pushTargets(offline).filter((s) => s.kind === "unifiedpush" || s.kind === "webpush");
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
    void send(d, s, payload)
      .then((r) => {
        if (r.status === 404 || r.status === 410) d.db.forgetPush(s.endpoint);
      })
      .catch(() => {});
  }
}

async function send(d: PushDeps, s: PushSub, payload: string): Promise<Response> {
  const f = d.fetcher ?? fetch;
  const signal = AbortSignal.timeout(10_000);
  if (s.kind === "unifiedpush") return f(s.endpoint, { method: "POST", body: payload, headers: { "content-type": "application/json", ttl: "86400" }, signal });
  const body = await encryptPush(new TextEncoder().encode(payload), s.p256dh!, s.auth!);
  const authorization = await vapidAuth(await loadVapid(d.db), s.endpoint);
  return f(s.endpoint, { method: "POST", body: body as unknown as BodyInit, headers: { "content-encoding": "aes128gcm", "content-type": "application/octet-stream", ttl: "86400", urgency: "high", authorization }, signal });
}
