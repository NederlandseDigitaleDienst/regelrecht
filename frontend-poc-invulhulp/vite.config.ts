import { defineConfig } from 'vite';
import vue from '@vitejs/plugin-vue';

// Behind the poc portal this app stands under /invulhulp/; on its own it runs
// on /. There is no backend: the kern of the chronolexografie poc runs as
// WASM in the browser (src/kern.ts), on the source the build gives it
// (scripts/copy-assets.js).
export default defineConfig({
  base: process.env.POC_BASE ?? '/',
  plugins: [
    vue({
      template: {
        compilerOptions: {
          isCustomElement: (tag: string) => tag.startsWith('nldd-'),
        },
      },
    }),
  ],
  server: {
    host: '0.0.0.0',
    port: 7190,
  },
});
