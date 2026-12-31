import { resolve } from "node:path";
import solid from "@solidjs/vite-plugin";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [solid(), tailwindcss()],
  clearScreen: false,
  // Without this, ui-sdk components throw in dev: its core must be one shared copy.
  optimizeDeps: { exclude: ["@ui-sdk/core"] },
  server: {
    port: 1420,
    strictPort: true,
  },
  build: {
    outDir: "dist",
    emptyOutDir: true,
    // Oldest webviews Tauri v2 targets: WKWebView on macOS 10.15+ and WebView2.
    target: process.env.TAURI_ENV_PLATFORM === "windows" ? "chrome105" : "safari13",
    minify: !process.env.TAURI_ENV_DEBUG,
    sourcemap: Boolean(process.env.TAURI_ENV_DEBUG),
    // The CSP has no data: source for fonts, so small font files must stay files.
    assetsInlineLimit: 0,
    rollupOptions: {
      input: {
        popover: resolve(import.meta.dirname, "popover.html"),
        main: resolve(import.meta.dirname, "main.html"),
      },
    },
  },
});
