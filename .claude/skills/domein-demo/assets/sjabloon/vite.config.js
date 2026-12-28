import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vite';
import vue from '@vitejs/plugin-vue';

const hier = dirname(fileURLToPath(import.meta.url));
// De bevindingen van de controle (tabblad Controle) staan in het dossier naast
// de app, of in de app zelf als er geen dossier is.
const dossier = existsSync(resolve(hier, '../dossier')) ? resolve(hier, '../dossier') : hier;
const validatiePad = resolve(dossier, 'validatie.json');

/** Alleen in de ontwikkelserver: de stand van de controle lezen en schrijven als bestand. */
const validatieBestand = () => ({
  name: 'validatie-bestand',
  configureServer(server) {
    server.middlewares.use('/__validatie', (req, res) => {
      res.setHeader('content-type', 'application/json');
      if (req.method === 'POST') {
        let body = '';
        req.on('data', (c) => { body += c; });
        req.on('end', () => {
          try {
            JSON.parse(body);
            mkdirSync(dirname(validatiePad), { recursive: true });
            writeFileSync(validatiePad, `${body}\n`);
            res.end('{"ok":true}');
          } catch { res.statusCode = 400; res.end('{"ok":false}'); }
        });
        return;
      }
      res.end(existsSync(validatiePad) ? readFileSync(validatiePad, 'utf8') : 'null');
    });
  },
});

// Later onder /<slug>/ achter het poc-portaal; los op /.
export default defineConfig({
  base: process.env.POC_BASE ?? '/',
  plugins: [
    vue({
      template: { compilerOptions: { isCustomElement: (tag) => tag.startsWith('nldd-') } },
    }),
    validatieBestand(),
  ],
  server: { port: Number(process.env.PORT ?? 3300), watch: { ignored: ['**/validatie.json'] } },
});
