import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    // The contrast test reads the stylesheets as text; Vitest blanks CSS unless told otherwise.
    css: { include: [/\.css/] },
  },
});
