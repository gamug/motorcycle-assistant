import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [svelte()],
  // The port that devUrl in src-tauri/tauri.conf.json names.
  server: { port: 1420, strictPort: true },
  // Tests need Svelte's browser build; its default build in Node cannot mount.
  resolve: process.env.VITEST ? { conditions: ["browser"] } : {},
  test: { environment: "jsdom" },
});
