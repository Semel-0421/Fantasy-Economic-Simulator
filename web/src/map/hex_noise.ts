// Periodic, byte-quantised noise tiles for the hex terrain: the same texels feed the CPU reference and the shader.
// Pure TypeScript: no Pixi, no DOM.
import { valueNoise } from './gen/rng';
import type { Rgba } from './hex_raster';

/** Fixed noise seeds: the picture never depends on `Math.random` or iteration order. */
export const SEED_MACRO = 0x2b3c, SEED_WARP_X = 0x4a1d, SEED_WARP_Y = 0x5c0a, SEED_ROAD = 0x7e11, SEED_WATER = 0x3d95;

/**
 * Fine tile: 256 x 256 texels, one per logical px along y; x covers `finePeriodX`. Channels: R warp x, G warp y (cells 56 and 28), B road wobble, A water.
 * Macro tile: 128 x 128, 8 logical px per texel along y.
 */
export const FINE_SIZE = 256, MACRO_SIZE = 128, MACRO_PERIOD_Y = 1024;
export const FINE_TEXELS_PER_UNIT = 1, MACRO_TEXELS_PER_UNIT = MACRO_SIZE / MACRO_PERIOD_Y;
export interface NoiseTiles { fine: Rgba; macro: Rgba; finePeriodX: number; macroPeriodX: number }

/** Lattice cell sizes in logical px, before they are nudged to fit the periods whole. */
const CELL_WARP = 56, CELL_ROAD = 8, CELL_WATER = 18, CELL_MACRO = 160;
/** The warp's second octave (cell 28) has a quarter of the first's amplitude; with WARP_AMP 9 this keeps the warp injective (plan amendment 2026-12-05). */
const WARP_RATIO = 0.25;

const fade = (t: number): number => t * t * (3 - 2 * t);
const wrap = (i: number, n: number): number => (i % n + n) % n;

/**
 * Periodic value noise on a `cellsX` x `cellsY` lattice, the same values as `valueNoise` of gen/rng.ts (lattice points are read from it once,
 * then every sample is arithmetic on a table: building a tile is several times cheaper than hashing four lattice points per sample).
 */
function layerOf(seed: number, cellsX: number, cellsY: number): (x: number, y: number) => number {
  const source = valueNoise(seed, cellsX, cellsY), grid = new Float64Array(cellsX * cellsY);
  for (let iy = 0; iy < cellsY; iy++) for (let ix = 0; ix < cellsX; ix++) grid[iy * cellsX + ix] = source(ix, iy);
  return (x, y) => {
    const ix = Math.floor(x), iy = Math.floor(y), fx = fade(x - ix), fy = fade(y - iy);
    const x0 = wrap(ix, cellsX), x1 = wrap(ix + 1, cellsX), y0 = wrap(iy, cellsY) * cellsX, y1 = wrap(iy + 1, cellsY) * cellsX;
    const top = grid[y0 + x0]! + (grid[y0 + x1]! - grid[y0 + x0]!) * fx, bottom = grid[y1 + x0]! + (grid[y1 + x1]! - grid[y1 + x0]!) * fx;
    return top + (bottom - top) * fy;
  };
}

/** Fractal sum of periodic value noise octaves in lattice-cell units, roughly in [-1, 1]; each octave's amplitude is `ratio` times the previous one's. */
function fbm(seed: number, octaves: number, cellsX: number, cellsY: number, ratio = 0.5): (x: number, y: number) => number {
  const layers = Array.from({ length: octaves }, (_, i) => layerOf(seed + i * 1013, cellsX * 2 ** i, cellsY * 2 ** i));
  return (x, y) => {
    let sum = 0, amp = 0.5, freq = 1, norm = 0;
    for (const layer of layers) { sum += amp * layer(x * freq, y * freq); norm += amp; amp *= ratio; freq *= 2; }
    return sum / norm;
  };
}

const quantise = (n: number): number => Math.max(0, Math.min(255, Math.round((n + 1) * 127.5)));

/** One byte per texel of the field, written to `channel` of a tile that spans `periodX` x `periodY` logical px. */
function fillChannel(tile: Rgba, channel: number, seed: number, shape: { octaves: number; ratio?: number }, cell: number, periodX: number, periodY: number): void {
  const cellsX = Math.max(1, Math.round(periodX / cell)), cellsY = Math.max(1, Math.round(periodY / cell));
  const field = fbm(seed, shape.octaves, cellsX, cellsY, shape.ratio), stepX = periodX / tile.width, stepY = periodY / tile.height;
  for (let ty = 0; ty < tile.height; ty++) for (let tx = 0; tx < tile.width; tx++) {
    const o = (ty * tile.width + tx) * 4;
    tile.data[o + channel] = quantise(field((tx + 0.5) * stepX / (periodX / cellsX), (ty + 0.5) * stepY / (periodY / cellsY)));
  }
}

const blank = (size: number): Rgba => ({ width: size, height: size, data: new Uint8ClampedArray(size * size * 4).fill(255) });

/** Both tiles for a world `width` logical px round; each is periodic in x (a whole number of times round the world) and in y. */
export function noiseTiles(width: number): NoiseTiles {
  const finePeriodX = width / Math.max(1, Math.round(width / FINE_SIZE)), macroPeriodX = width / Math.max(1, Math.round(width / MACRO_PERIOD_Y));
  const fine = blank(FINE_SIZE), macro = blank(MACRO_SIZE);
  fillChannel(fine, 0, SEED_WARP_X, { octaves: 2, ratio: WARP_RATIO }, CELL_WARP, finePeriodX, FINE_SIZE);
  fillChannel(fine, 1, SEED_WARP_Y, { octaves: 2, ratio: WARP_RATIO }, CELL_WARP, finePeriodX, FINE_SIZE);
  fillChannel(fine, 2, SEED_ROAD, { octaves: 2 }, CELL_ROAD, finePeriodX, FINE_SIZE);
  fillChannel(fine, 3, SEED_WATER, { octaves: 2 }, CELL_WATER, finePeriodX, FINE_SIZE);
  fillChannel(macro, 0, SEED_MACRO, { octaves: 3 }, CELL_MACRO, macroPeriodX, MACRO_PERIOD_Y);
  for (let i = 0; i < macro.data.length; i += 4) { macro.data[i + 1] = macro.data[i]!; macro.data[i + 2] = macro.data[i]!; }
  return { fine, macro, finePeriodX, macroPeriodX };
}

/**
 * The noise field at a world point, in [-1, 1]: manual bilinear over the four surrounding texels with wrap.
 * The tile spans `periodX` x `periodY` logical px; it has `periodY * texelsPerUnit` rows and `tile.width` columns.
 * The shader mirrors this function line by line.
 */
export function sampleNoise(tile: Rgba, channel: 0 | 1 | 2 | 3, periodX: number, periodY: number, texelsPerUnit: number, x: number, y: number): number {
  const w = tile.width, h = Math.round(periodY * texelsPerUnit);
  const u = (x / periodX - Math.floor(x / periodX)) * w - 0.5, v = (y / periodY - Math.floor(y / periodY)) * h - 0.5;
  const iu = Math.floor(u), iv = Math.floor(v), fu = u - iu, fv = v - iv;
  const x0 = wrap(iu, w), x1 = wrap(iu + 1, w), y0 = wrap(iv, h), y1 = wrap(iv + 1, h), d = tile.data;
  const a = d[(y0 * w + x0) * 4 + channel]!, b = d[(y0 * w + x1) * 4 + channel]!, c = d[(y1 * w + x0) * 4 + channel]!, e = d[(y1 * w + x1) * 4 + channel]!;
  const top = a + (b - a) * fu, bottom = c + (e - c) * fu;
  return (top + (bottom - top) * fv) / 127.5 - 1;
}
