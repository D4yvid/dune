import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import basicSsl from '@vitejs/plugin-basic-ssl';
import { defineConfig } from 'vitest/config';

const useHttps = process.env.DUNE_HTTPS === '1';
/** Proxy /v1 (HTTP and WebSocket) to a running daemon, e.g. DUNE_DAEMON_URL=http://127.0.0.1:7777. */
const daemon = process.env.DUNE_DAEMON_URL;

export default defineConfig({
  server: {
    host: true,
    proxy: daemon ? { '/v1': { target: daemon, ws: true, changeOrigin: false } } : undefined,
  },
  build: { cssTarget: 'esnext' },
  plugins: [
    ...(useHttps ? [basicSsl()] : []),
    sveltekit({
      compilerOptions: { runes: true },
      adapter: adapter({ fallback: 'index.html' }),
      // Off until the frontend is done: a cached worker kept serving stale code.
      serviceWorker: { register: false },
    }),
  ],
  resolve: process.env.VITEST ? { conditions: ['browser'] } : undefined,
  test: {
    environment: 'jsdom',
    setupFiles: ['./vitest-setup.ts'],
    include: ['src/**/*.test.ts', 'scripts/**/*.test.ts'],
  },
});
