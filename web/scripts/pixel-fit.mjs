// Fits one raw generated PNG to its asset contract and writes it where the UI loads it.
// Usage: node scripts/pixel-fit.mjs <raw.png> <asset-id> [--out <path>]
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { fitPixelArt } from './lib/pixel-fit.mjs';
import { decodePng, encodePng } from './lib/png-rgba.mjs';

const SPRITE_PADDING = 2;
const manifest = JSON.parse(readFileSync(new URL('../src/assets/manifest.json', import.meta.url), 'utf8'));

function contractFor(id) {
  const asset = manifest[id];
  if (!asset || !asset.path.endsWith('.png')) throw new Error(`Unknown image asset id ${id}`);
  const [width, height] = asset.size.split('x').map(Number);
  const kind = id.startsWith('terrain-') ? 'hex' : id === 'ui-frame' ? 'frame' : 'sprite';
  return { path: asset.path, width, height, kind, padding: kind === 'sprite' ? SPRITE_PADDING : 0 };
}

function main([rawPath, id, flag, outArg]) {
  if (!rawPath || !id || (flag && (flag !== '--out' || !outArg))) throw new Error('Usage: node scripts/pixel-fit.mjs <raw.png> <asset-id> [--out <path>]');
  const contract = contractFor(id);
  const fitted = fitPixelArt(decodePng(readFileSync(rawPath)), contract);
  const { colorsBefore, remapped, paddingViolations } = fitted.report;
  console.log(`${id}: ${contract.width}x${contract.height} ${contract.kind}; source colours ${colorsBefore}, pixels remapped ${remapped}, padding hits ${paddingViolations}`);
  if (paddingViolations) throw new Error(`${id}: ${paddingViolations} pixels inside the ${SPRITE_PADDING} px padding; nothing written`);
  const outPath = outArg ?? fileURLToPath(new URL(`../public/assets/${contract.path}`, import.meta.url));
  mkdirSync(dirname(outPath), { recursive: true });
  writeFileSync(outPath, encodePng(fitted));
  console.log(`Wrote ${outPath}`);
}

try { main(process.argv.slice(2)); } catch (error) { console.error(error.message); process.exitCode = 1; }
