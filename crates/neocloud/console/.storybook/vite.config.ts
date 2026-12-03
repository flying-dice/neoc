import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";
import path from "node:path";
import { defineConfig } from "vite";

// Stories only need Svelte and Tailwind. The console's own config (../vite.config.ts) serves under /console/ and proxies the API.
export default defineConfig({
  plugins: [tailwindcss(), svelte({ configFile: false })],
  resolve: { alias: { $lib: path.resolve(import.meta.dirname, "../src/lib") } },
  build: { target: "esnext", chunkSizeWarningLimit: 4000 },
});
