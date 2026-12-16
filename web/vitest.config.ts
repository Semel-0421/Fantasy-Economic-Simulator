import { defineConfig } from 'vitest/config';

export default defineConfig({
  // Browser suites share the production build directory and measure frame timing.
  test: { environment: 'node', include: ['tests/**/*.test.{ts,mjs}'], exclude: ['tests/e2e/ui.test.ts'], testTimeout: 60000, fileParallelism: false },
});
