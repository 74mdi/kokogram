/** Full-jitter exponential backoff: a random delay between 0 and min(cap, base * 2^attempt). */
export function backoffDelay(attempt: number, rand: () => number = Math.random, base = 500, cap = 30000): number {
  return Math.floor(rand() * Math.min(cap, base * 2 ** Math.min(attempt, 20)));
}
