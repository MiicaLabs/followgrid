import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    // TipTap builds a detached DOM element even when running headless.
    environment: "happy-dom",
  },
});
