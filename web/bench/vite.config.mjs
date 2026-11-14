// The full-scale CSVs (data/fullscale) and turns.json (engine/fixtures/fullscale) are served as static files
// from the repository, at the site root.
import { createReadStream, existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vite';

const roots = [
  fileURLToPath(new URL('../../data/fullscale/', import.meta.url)),
  fileURLToPath(new URL('../../engine/fixtures/fullscale/', import.meta.url)),
];

function serveFullscale() {
  return {
    name: 'serve-fullscale',
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        const name = (req.url ?? '').split('?')[0].replace(/^\//, '');
        if (!/^[a-z_]+\.(csv|json)$/.test(name)) return next();
        const file = roots.map((root) => root + name).find((path) => existsSync(path));
        if (!file) return next();
        res.setHeader('Content-Type', name.endsWith('.json') ? 'application/json' : 'text/csv');
        createReadStream(file).pipe(res);
      });
    },
  };
}

export default defineConfig({
  plugins: [serveFullscale()],
  worker: { format: 'es' },
});
