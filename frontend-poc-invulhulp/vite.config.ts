import { defineConfig } from 'vite';
import vue from '@vitejs/plugin-vue';

// Achter het poc-portaal staat deze app onder /invulhulp/; los draait hij op
// /. Er is geen backend: de kern van de chronolexografie-poc draait als WASM
// in de browser (src/kern.ts), op de bron die de build meegeeft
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
