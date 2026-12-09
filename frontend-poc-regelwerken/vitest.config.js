import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    // WebCrypto (Ed25519, SHA-256) is built into Node; the library needs no DOM.
    environment: 'node',
    include: ['src/**/*.test.js', 'tests/**/*.test.js'],
  },
});
