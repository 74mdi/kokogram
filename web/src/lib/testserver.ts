// Starts the real Bun server for the web end-to-end tests. Each test file gets its own, so the sign-in limits do not add up.
import { spawn, type ChildProcess } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

/**
 * Waits for `ok`, up to `limitMs`. The budget is generous on purpose: fifteen seconds is a quiet
 * laptop's budget, and on a shared runner or a loaded machine a correct send can take far longer.
 * A real bug does not care about the budget - it fails at the same wait every time - so a longer
 * wait does not hide one.
 */
export async function until(what: string, ok: () => Promise<boolean> | boolean, limitMs = 60000): Promise<void> {
  const start = Date.now();
  while (!(await ok())) {
    if (Date.now() - start > limitMs) throw new Error(`timed out after ${Math.round(limitMs / 1000)}s waiting for: ` + what);
    await new Promise((r) => setTimeout(r, 40));
  }
}

export interface TestServer {
  url: string;
  stop(): void;
}

/** `slot` keeps the port of one test file apart from the others. */
export async function startServer(slot: number): Promise<TestServer> {
  const dir = mkdtempSync(join(tmpdir(), 'kokogram-web-e2e-'));
  const port = 31000 + slot * 1000 + (process.pid % 900);
  const child: ChildProcess = spawn('bun', [join(__dirname, '../../../server/src/main.ts')], { env: {
      ...process.env,
      KOKOGRAM_BIND: `127.0.0.1:${port}`,
      KOKOGRAM_DB: join(dir, 'server.db'),
      // The suite registers an account per client and one more per queue test, all from one address, so the server's
      // default registration burst is lower than the suite needs: without this the later tests fail with "slow down",
      // which looks like a rate limit in the product and is only the harness.
      KOKOGRAM_REG_BURST: '100',
    }, stdio: 'ignore' });
  const url = `http://127.0.0.1:${port}`;
  await until('server', async () => {
    try {
      return (await fetch(url + '/healthz')).ok;
    } catch {
      return false;
    }
  });
  return {
    url,
    stop() {
      child.kill();
      rmSync(dir, { recursive: true, force: true });
    }
  };
}
