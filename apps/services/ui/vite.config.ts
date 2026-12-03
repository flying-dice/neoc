import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'
import { sandboxSafeFramework7 } from '../vite.sandbox'

/**
 * The page on its own, for the headless UI checks (`bun run test:ui`): the app's own `src/main.ts` after `stub.ts`, which
 * stands in for the host's bridge over the fake backend. No host, no `vos()` plugin, nothing of another app.
 */
export default defineConfig({
  root: import.meta.dirname,
  plugins: [sandboxSafeFramework7(), svelte({ configFile: false })],
  server: { port: Number(process.env.SERVICES_UI_PORT ?? 5393), strictPort: true, fs: { allow: ['../../..'] } },
  logLevel: 'warn'
})
