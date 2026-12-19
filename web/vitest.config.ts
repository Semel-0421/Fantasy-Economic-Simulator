import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    environment: 'node',
    include: ['tests/**/*.test.{ts,mjs}'],
    // Archive the engine bridge and browser suites, keeping the Node UI tests.
    exclude: [
      'tests/bridge.test.ts',
      'tests/e2e/**',
      'tests/ui/{flow,golden,guide,hex,i18n,names,play,presentation,review,shell}.test.ts',
    ],
    testTimeout: 60000,
  },
});
