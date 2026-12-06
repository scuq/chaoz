import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// The server serves the client under /app (ADR-034). Each file in assets/ has a hash in its
// name, so the server gives it a long cache time.
export default defineConfig({
  base: "/app/",
  plugins: [svelte()],
  build: {
    target: "es2022",
    // No inline data addresses: the content security policy allows only files of the server.
    assetsInlineLimit: 0,
    modulePreload: { polyfill: false },
  },
  worker: { format: "es" },
  // The fonts are those of the macOS app.
  server: { fs: { allow: ["../.."] } },
});
