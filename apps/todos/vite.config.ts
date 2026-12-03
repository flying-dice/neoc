import { svelte } from '@sveltejs/vite-plugin-svelte'
import { vos } from '@vos/vite-plugin'
import { defineConfig, type Plugin } from 'vite'
import { sandboxSafeFramework7 } from './vite.sandbox'

/**
 * The page is built with Framework7, not the kit: keep the host's bridge (`/apps/bridge.js`, the globals `RPC` and
 * `vos`) and leave out the kit's stylesheet and script that `vos()` puts into every page, so that nothing of the kit's
 * styles reaches this frame and nothing of Framework7's leaves it.
 */
function withoutKit(): Plugin {
  return {
    name: 'todos:without-kit',
    transformIndexHtml: {
      order: 'post',
      handler: (html) => {
        return html.replace(/\s*<link[^>]*href="\/kit\/[^"]*"[^>]*>/g, '').replace(/\s*<script[^>]*src="\/kit\/[^"]*"[^>]*><\/script>/g, '')
      }
    }
  }
}

// `vos()` reads package.json (what the app is) and openrpc.json (its API), writes their types into types/ (nothing it
// generates runs), puts the host's tags into the page, compiles the backend (server/main.ts) to Luau, and builds the app ref into dist/.
export default defineConfig({
  plugins: [sandboxSafeFramework7(), svelte({ configFile: false }), vos(), withoutKit()]
})
