// Writes map_tiles.csv of a data folder with the client's hex map generator. See README.md.
// Usage: node Tools/map-tiles/export_tiles.mjs <data folder> [--web <folder>] [--out <file>]
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const SEED = 'free-1';
const LEVELS = ['Continent', 'Nation', 'Region', 'City', 'Village'];
const HEADER = 'q,r,terrain,river,node';

/** The rows of a CSV without quoted fields, as objects by column name. */
function readRows(file) {
  const lines = readFileSync(file, 'utf8').replace(/^\uFEFF/, '').split(/\r?\n/)
    .filter((line) => line.trim() !== '' && !line.startsWith('#'));
  if (lines.some((line) => line.includes('"'))) throw new Error(`${file}: quoted fields are not supported.`);
  const columns = lines[0].split(',');
  return lines.slice(1).map((line) => {
    const fields = line.split(',');
    return Object.fromEntries(columns.map((column, i) => [column, fields[i] ?? '']));
  });
}

const ordinal = (a, b) => (a < b ? -1 : a > b ? 1 : 0);

/** The nodes in the engine's order (`build_nodes`): level, then parent index, then key. */
function engineNodes(rows) {
  const index = new Map(), nodes = [];
  LEVELS.forEach((name, level) => {
    rows.filter((row) => row.level === name)
      .map((row) => ({ key: row.key, level, parent: level === 0 ? -1 : index.get(row.parent), tags: row.tags }))
      .sort((a, b) => a.parent - b.parent || ordinal(a.key, b.key))
      .forEach((node) => {
        if (node.parent === undefined) throw new Error(`Node '${node.key}' has no parent of the level above.`);
        index.set(node.key, nodes.length);
        nodes.push({ ...node, id: nodes.length, tags: node.tags.split('|').map((tag) => tag.trim()).filter(Boolean) });
      });
  });
  if (nodes.length !== rows.length) throw new Error('A node has an unknown level.');
  return nodes;
}

/** Bundles the generator's entry; its texts are not needed, so the i18n import is a stub. */
async function loadGenerator(web) {
  const { build } = createRequire(join(web, 'package.json'))('esbuild');
  const stub = {
    name: 'i18n-stub',
    setup(b) {
      b.onResolve({ filter: /\/i18n$/ }, () => ({ path: 'i18n', namespace: 'stub' }));
      b.onLoad({ filter: /.*/, namespace: 'stub' }, () => ({ contents: 'export const t = (key) => key;' }));
    },
  };
  const { outputFiles } = await build({
    entryPoints: [join(web, 'src/map/hex_layout.ts')], bundle: true, write: false, format: 'esm', platform: 'node', plugins: [stub],
  });
  return import(`data:text/javascript;base64,${Buffer.from(outputFiles[0].contents).toString('base64')}`);
}

function tileFile(layout, nodes) {
  const lines = [`# cols=${layout.cols} rows=${layout.rows} wrap=1 seed=${layout.seed}`, HEADER];
  const tiles = [...layout.hexes.values()].sort((a, b) => a.r - b.r || a.q - b.q);
  if (tiles.length !== layout.cols * layout.rows) throw new Error('The generator left tiles out of its grid.');
  for (const { q, r, terrain, river } of tiles) {
    const id = layout.occupants.get(`${q},${r}`);
    lines.push([q, r, terrain, river ? 1 : '', id === undefined ? '' : nodes[id].key].join(','));
  }
  return `${lines.join('\n')}\n`;
}

const args = process.argv.slice(2);
const option = (name, fallback) => {
  const at = args.indexOf(name);
  return at < 0 ? fallback : args.splice(at, 2)[1];
};
const web = resolve(option('--web', join(dirname(fileURLToPath(import.meta.url)), '../../web')));
const out = option('--out', null);
const [folder] = args;
if (!folder) throw new Error('Usage: export_tiles.mjs <data folder> [--web <folder>] [--out <file>]');

const nodes = engineNodes(readRows(join(folder, 'map_nodes.csv')));
const { layoutHexMap } = await loadGenerator(web);
// Routes only paint the road flag, which the file does not hold.
const layout = layoutHexMap({ nodes, routes: [] }, SEED);
const target = out ?? join(folder, 'map_tiles.csv');
writeFileSync(target, tileFile(layout, nodes));
console.log(`${target}: ${layout.cols} x ${layout.rows} tiles, ${nodes.length} nodes, world seed ${layout.worldSeed}`);
