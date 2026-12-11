import { rename } from 'node:fs/promises';
import { join } from 'node:path';
import { defineConfig } from 'vite';
import type { Plugin } from 'vite';
import vue from '@vitejs/plugin-vue';

// The server in packages/regelhet serves the built app beside its API, on
// one origin, so the session cookie goes with every call. In development the
// dev server passes the API and the login through to that server
// (`just regelhet`, port 7180 by default).
const api = process.env.REGELHET_API ?? 'http://localhost:7180';

// One source, three builds, chosen by mode. Each lands in dist/<surface>/
// with an index.html, and the server serves the one of its
// REGELHET_SURFACE (packages/regelhet/src/surface.rs):
// - `--mode all` (the default): the combined app (index.html), both sides,
//   for a server on `all` in test mode;
// - `--mode burger`: the citizen's entry (burger.html), for the environment
//   of citizens;
// - `--mode backoffice`: the back office's entry (backoffice.html), for the
//   environment of employees.
interface Build {
  entry: string;
  outDir: string;
  /** Write the entry as index.html, where the server looks for it. */
  index: boolean;
}
const builds: Record<string, Build> = {
  all: { entry: 'index.html', outDir: 'dist/all', index: false },
  burger: { entry: 'burger.html', outDir: 'dist/burger', index: true },
  backoffice: { entry: 'backoffice.html', outDir: 'dist/backoffice', index: true },
};

/**
 * Rename the written page `entry` to index.html. On disk, after the bundle is
 * written: the bundler does not let a plugin rename an output in the bundle.
 */
function alsIndex(entry: string): Plugin {
  return {
    name: 'regelhet-als-index',
    apply: 'build',
    async writeBundle(options) {
      const dir = options.dir ?? 'dist';
      await rename(join(dir, entry), join(dir, 'index.html'));
    },
  };
}

export default defineConfig(({ mode }) => {
  const build = builds[mode];
  return {
    // The path the app is served under: `/` on its own, or one path such as
    // `/regelhet/` that the server also takes from REGELHET_BASE_PATH. The
    // image builds with `./`, a relative base: each instance of the server
    // then writes its own path into the page (packages/regelhet/src/
    // frontend.rs). Calls to the server go through src/gedeeld/basis.ts.
    base: process.env.POC_BASE ?? '/',
    plugins: [
      vue({
        template: {
          compilerOptions: {
            isCustomElement: (tag: string) => tag.startsWith('nldd-'),
          },
        },
      }),
      ...(build?.index ? [alsIndex(build.entry)] : []),
    ],
    build: {
      cssTarget: ['chrome123', 'edge123', 'firefox120', 'safari18'],
      outDir: build?.outDir ?? builds.all?.outDir,
      rollupOptions: { input: build?.entry ?? 'index.html' },
    },
    server: {
      host: '0.0.0.0',
      port: 7181,
      proxy: {
        '/api': api,
        '/auth': api,
      },
    },
  };
});
