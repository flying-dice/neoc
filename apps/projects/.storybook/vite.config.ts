import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'

// Stories only need Svelte. The app's build (../vite.config.ts) is not used: its `vos()` plugin writes the app's types,
// puts the host's tags into the page and builds the app ref into dist/, none of which a Storybook should do.
export default defineConfig({
  plugins: [svelte({ configFile: false })],
  build: { target: 'esnext' }
})
