import { defineConfig } from '@playwright/test'

/**
 * The Skills page's headless UI checks: the page alone on the fake backend (`ui/stub.ts`), in a headless Chromium of
 * its own. They need no host and run nothing of another app: `bun run test:ui` in apps/skills.
 */
const PORT = Number(process.env.SKILLS_UI_PORT ?? 5391)

export default defineConfig({
  testDir: '.',
  testMatch: '*.ui.ts',
  outputDir: '../test-results/ui',
  workers: 1,
  reporter: 'list',
  use: { baseURL: `http://localhost:${PORT}/`, headless: true, reducedMotion: 'reduce', locale: 'en-GB' },
  webServer: { command: 'bunx vite --config ui/vite.config.ts', cwd: '..', port: PORT, reuseExistingServer: false }
})
