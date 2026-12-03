import { defineConfig } from '@playwright/test'

/**
 * The Skills page's headless UI checks: the page alone on the fake backend (`ui/stub.ts`), in a headless Chromium of
 * its own. They need no host and run nothing of another app: `bun run test:ui` in apps/skills.
 *
 *  - `skills.ui.ts`: the page from source (Vite), for layout, states, focus and the keyboard;
 *  - `overflow.ui.ts`: no screen wider than a phone;
 *  - `stability.ui.ts`: no window error (a ResizeObserver loop included) and no iOS text autosizing;
 *  - `touch.ui.ts`: touch feedback as UIKit gives it (rows that act, delayed highlight, no text selection);
 *  - `scroll.ui.ts`: a touch drag scrolls wherever it starts (CDP scroll gestures);
 *  - `sandbox.ui.ts`: the built page (`vite build`) in a frame sandboxed as the host frames it.
 */
const PORT = Number(process.env.SKILLS_UI_PORT ?? 5391)
const SANDBOX_PORT = Number(process.env.SKILLS_SANDBOX_PORT ?? 5672)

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
