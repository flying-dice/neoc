import { svelte } from '@sveltejs/vite-plugin-svelte'
import { vos } from '@vos/vite-plugin'
import { defineConfig } from 'vite'

// `vos()` reads package.json (what the app is) and openrpc.json (its API), writes their types into types/ (nothing it
// generates runs), puts the host's bridge into the page, and builds the app ref into dist/. Projects is drawn with
// Framework7, so the kit (its sheet of the shell's base styles, and its elements) is left out of the page.
export default defineConfig({
  plugins: [svelte({ configFile: false }), vos({ kit: false })]
})
