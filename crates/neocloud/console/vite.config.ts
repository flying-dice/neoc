import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";
import path from "node:path";
import { defineConfig } from "vite";

// The console is served by every neocloud node at /console/ and embedded in the binary.
// `bun run dev` proxies the API to a node (NEOCLOUD_API, default http://127.0.0.1:8080).
const node = process.env.NEOCLOUD_API ?? "http://127.0.0.1:8080";

export default defineConfig({
  base: "/console/",
  plugins: [tailwindcss(), svelte()],
  resolve: { alias: { $lib: path.resolve("./src/lib") } },
  server: {
    port: 5173,
    proxy: { "/api": node, "/mcp": node, "/apps": node, "/healthz": node },
  },
  build: { outDir: "dist", emptyOutDir: true, chunkSizeWarningLimit: 1500 },
});
