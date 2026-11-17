// Fits one raw generated PNG to its asset contract and writes it where the UI loads it.
// Usage: node scripts/pixel-fit.mjs <raw.png> <asset-id> [--out <path>] [--hires [--fill <0-1>] [--area <0-1>] [--rim <px>]]
// --hires writes the 4x soft-edged full-colour file; its logical size is the manifest's `display` (Plan 7E), or LOGICAL_SIZE below for an
// entry without one. Default is the 12-colour native-size file.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { fitPixelArt } from './lib/pixel-fit.mjs';
import { fitPixelArtHiRes } from './lib/pixel-fit-hires.mjs';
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

/** Logical (display) size per asset family, in pixels. */
const LOGICAL_SIZE = [[/^good-/, [24, 24]], [/^(town|caravan)-/, [32, 32]], [/^player-marker$/, [16, 16]], [/^ui-frame$/, [32, 32]], [/^terrain-/, [28, 32]]];

const option = (args, name) => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined);

function fitHiRes(raw, id, contract, args) {
  const fill = Number(option(args, '--fill') ?? 1), rim = Number(option(args, '--rim') ?? 0);
  const area = option(args, '--area') === undefined ? undefined : Number(option(args, '--area'));
  if (!(fill > 0 && fill <= 1) || !Number.isInteger(rim) || rim < 0) throw new Error('--fill must be in (0, 1] and --rim a whole number of pixels');
  if (area !== undefined && !(area > 0 && area <= 1)) throw new Error('--area must be in (0, 1]');
  const display = manifest[id].display?.split('x').map(Number);
  const [width, height] = display ?? LOGICAL_SIZE.find(([pattern]) => pattern.test(id))?.[1] ?? [0, 0];
  if (!width) throw new Error(`No logical size known for ${id}`);
  const fitted = fitPixelArtHiRes(raw, { width, height, kind: contract.kind, fill, area, rim });
  console.log(`${id}: ${fitted.width}x${fitted.height} hi-res ${contract.kind}; fill ${fill}, area ${area ?? '-'}, rim ${rim}`);
  return fitted;
}

function main(args) {
  const [rawPath, id] = args;
  if (!rawPath || !id) throw new Error('Usage: node scripts/pixel-fit.mjs <raw.png> <asset-id> [--out <path>] [--hires [--fill <0-1>] [--area <0-1>] [--rim <px>]]');
  const contract = contractFor(id), raw = decodePng(readFileSync(rawPath));
  let fitted;
  if (args.includes('--hires')) fitted = fitHiRes(raw, id, contract, args);
  else {
    fitted = fitPixelArt(raw, contract);
    const { colorsBefore, remapped, paddingViolations } = fitted.report;
    console.log(`${id}: ${contract.width}x${contract.height} ${contract.kind}; source colours ${colorsBefore}, pixels remapped ${remapped}, padding hits ${paddingViolations}`);
    if (paddingViolations) throw new Error(`${id}: ${paddingViolations} pixels inside the ${SPRITE_PADDING} px padding; nothing written`);
  }
  const outPath = option(args, '--out') ?? fileURLToPath(new URL(`../public/assets/${contract.path}`, import.meta.url));
  mkdirSync(dirname(outPath), { recursive: true });
  writeFileSync(outPath, encodePng(fitted));
  console.log(`Wrote ${outPath}`);
}

try { main(process.argv.slice(2)); } catch (error) { console.error(error.message); process.exitCode = 1; }
