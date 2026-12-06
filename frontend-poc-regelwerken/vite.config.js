import { defineConfig } from 'vite';
import vue from '@vitejs/plugin-vue';

export default defineConfig({
  base: process.env.POC_BASE ?? '/',
  plugins: [
    vue({
      template: {
        compilerOptions: {
          isCustomElement: (tag) => tag.startsWith('nldd-'),
        },
      },
    }),
  ],
  // src/main.js sets up the store with top-level await (demo keys are created and the
  // published regelwerken signed while the page loads).
  build: { target: 'es2022' },
  server: {
    port: 5440,
  },
});
