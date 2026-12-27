// Makes the map of a data folder and writes its three files. See README.md.
// Usage: node Tools/map-tiles/export_tiles.mjs <data folder> [--out <folder>] [--check]
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';
import { findMap, RULES } from './search.ts';
import { Inspection } from './checks.ts';

const FILES = { tiles: 'map_tiles.csv', nodes: 'map_nodes.csv', routes: 'map_routes.csv' };
const args = process.argv.slice(2);
const taken = (name, values) => {
  const at = args.indexOf(name);
  return at < 0 ? null : args.splice(at, 1 + values).at(-1);
};
const checkOnly = taken('--check', 0) !== null, target = taken('--out', 1);
const [folder] = args;
if (!folder || args.length > 1) throw new Error('Usage: export_tiles.mjs <data folder> [--out <folder>] [--check]');

const rules = RULES[basename(resolve(folder))];
if (!rules) throw new Error(`No rules for '${folder}'; known: ${Object.keys(RULES).join(', ')}.`);
const out = target ?? join(folder, 'next');
const read = (from, name) => readFileSync(join(from, name), 'utf8');
const source = { nodes: read(folder, FILES.nodes), routes: read(folder, FILES.routes) };

const result = checkOnly
  ? new Inspection(Object.fromEntries(Object.entries(FILES).map(([key, name]) => [key, read(out, name)])), source.nodes, rules)
  : findMap(source, rules, (line) => console.error(line));
console.log(result.report.join('\n'));
if (result.faults.length) {
  console.error(['', 'FAILED', ...result.faults].join('\n'));
  process.exitCode = 1;
} else if (!checkOnly) {
  mkdirSync(out, { recursive: true });
  for (const [key, name] of Object.entries(FILES)) writeFileSync(join(out, name), result.files[key]);
  console.log(`\nAll checks pass. Written to ${out}`);
} else console.log('\nAll checks pass.');
