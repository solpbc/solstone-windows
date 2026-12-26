import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    environment: "jsdom",
    globals: false,
    setupFiles: ["./test/setup.ts"],
    include: ["test/**/*.test.ts"],
    // The default 5 s runs out on a build host shared with other builds, where these
    // take several times longer. A test that hangs still fails.
    testTimeout: 30_000,
  },
});
