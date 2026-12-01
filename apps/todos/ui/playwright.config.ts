import { defineConfig } from '@playwright/test'

/**
 * The Todos page's headless UI checks: the page alone on the fake backend (`ui/stub.ts`), in a headless Chromium of
 * its own. They need no host and run nothing of another app: `bun run test:ui` in apps/todos.
 *
 *  - `todos.ui.ts`: the page from source (Vite), for layout, focus, keyboard and axe;
 *  - `overflow.ui.ts`: the page from source on phone sizes, where no screen may be wider than the phone;
 *  - `sandbox.ui.ts`: the built page (`vite build`) in a frame sandboxed as the host frames it.
 */
const PORT = Number(process.env.TODOS_UI_PORT ?? 5491)
const SANDBOX_PORT = Number(process.env.TODOS_SANDBOX_PORT ?? 5694)

export default defineConfig({
  testDir: '.',
  testMatch: '*.ui.ts',
  outputDir: '../test-results/ui',
  workers: 1,
  reporter: 'list',
  use: { baseURL: `http://localhost:${PORT}/`, headless: true, reducedMotion: 'reduce', locale: 'en-GB' },
  webServer: [
    { command: 'bunx vite --config ui/vite.config.ts', cwd: '..', port: PORT, reuseExistingServer: false },
    { command: 'bun run build && bun ui/sandbox-server.ts', cwd: '..', port: SANDBOX_PORT, reuseExistingServer: false, timeout: 120_000 }
  ]
})
