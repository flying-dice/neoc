import { realpathSync } from 'node:fs'
import { join } from 'node:path'
import { defineConfig } from 'vite'
import { uikitResolve } from '../vite.config'

/** Where uikit-lit really is (a git install, or a developer's local link): Vite may serve its sources and fonts. */
const kit = realpathSync(join(import.meta.dirname, '../node_modules/uikit-lit'))

/**
 * The page on its own, for the headless UI checks (`bun run test:ui`): the app's own `src/main.ts` after `stub.ts`, which
 * stands in for the host's bridge over the fake backend. No host, no `vos()` plugin, nothing of another app.
 */
export default defineConfig({
  root: import.meta.dirname,
  resolve: uikitResolve,
  server: { port: Number(process.env.SKILLS_UI_PORT ?? 5391), strictPort: true, fs: { allow: ['../../..', kit] } },
  logLevel: 'warn'
})
