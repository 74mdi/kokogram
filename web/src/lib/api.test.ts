// A server that accepts the request and never answers. Measured before this bound existed: with /api/state held open, the
// page showed its cached chat list for 45 s and said nothing at all, so a stalled fetch looked exactly like a working app.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { Api, ApiError, REQUEST_LIMIT_MS } from './api';

describe('a request that is never answered', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.useRealTimers();
  });

  it('gives up after the limit instead of standing for ever', async () => {
    vi.useFakeTimers();
    let aborted = false;
    vi.stubGlobal('fetch', (_url: string, init: { signal: AbortSignal }) =>
      new Promise((_resolve, reject) => {
        init.signal.addEventListener('abort', () => {
          aborted = true;
          reject(new DOMException('aborted', 'AbortError'));
        });
      }),
    );
    const api = new Api('http://127.0.0.1:1', 'tok');
    const p = api.state();
    // Attach the rejection handler before the timer fires so the rejection is not unhandled in between.
    const settled = p.then(() => 'resolved', (e: unknown) => e);
    await vi.advanceTimersByTimeAsync(REQUEST_LIMIT_MS - 1);
    expect(aborted).toBe(false);
    await vi.advanceTimersByTimeAsync(1);
    const e = await settled;
    expect(aborted).toBe(true);
    expect(e).toBeInstanceOf(ApiError);
    expect((e as ApiError).status).toBe(0);
    expect((e as ApiError).message).toBe("Can't reach the server.");
  });

  it('does not keep a timer running after an answer that arrives', async () => {
    vi.useFakeTimers();
    let aborted = false;
    vi.stubGlobal('fetch', (_url: string, init: { signal: AbortSignal }) => {
      init.signal.addEventListener('abort', () => { aborted = true; });
      return Promise.resolve(new Response(JSON.stringify({ chats: [], devices: [] }), { status: 200, headers: { 'content-type': 'application/json' } }));
    });
    const api = new Api('http://127.0.0.1:1', 'tok');
    await api.state();
    await vi.advanceTimersByTimeAsync(REQUEST_LIMIT_MS * 2);
    expect(aborted).toBe(false);
  });
});
