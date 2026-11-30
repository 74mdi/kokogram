/** Token buckets keyed by string ("login:1.2.3.4", "ws:42"). Refill is continuous. Same numbers as the Rust limiter. */
export class Limiter {
  private b = new Map<string, { tokens: number; at: number }>();

  constructor(private clock: () => number = () => performance.now() / 1000) {}

  /** `burst` tokens max, refilled at `perSec`. Returns false when empty. */
  allow(key: string, burst: number, perSec: number): boolean {
    return this.allowCost(key, 1, burst, perSec);
  }

  /** Like allow, but one call costs `cost` tokens: byte-sized rate limits. */
  allowCost(key: string, cost: number, burst: number, perSec: number): boolean {
    const now = this.clock();
    if (this.b.size > 20_000) {
      for (const [k, v] of this.b) if (now - v.at >= 600) this.b.delete(k);
    }
    let e = this.b.get(key);
    if (!e) {
      e = { tokens: burst, at: now };
      this.b.set(key, e);
    }
    e.tokens = Math.min(e.tokens + (now - e.at) * perSec, burst);
    e.at = now;
    if (e.tokens >= cost) {
      e.tokens -= cost;
      return true;
    }
    return false;
  }
}
