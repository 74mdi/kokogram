import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vitest/config';

// Dev only: same-origin /api and /ws go to the backend, so the browser never makes a cross-origin request.
// Point it elsewhere with KOKOGRAM_DEV_BACKEND=http://host:port.
const backend = process.env.KOKOGRAM_DEV_BACKEND ?? 'http://127.0.0.1:8080';

export default defineConfig({
  plugins: [sveltekit()],
  server: { proxy: { '/api': backend, '/healthz': backend, '/ws': { target: backend, ws: true } } },
  test: { include: ['src/**/*.test.ts'] }
});
