// Climate and biomes. Temperature falls with latitude and altitude (lapse rate). Prevailing winds
// follow the three-cell pattern (trade winds and polar easterlies blow west, westerlies blow east);
// air picks up moisture over water and drops it on land, most where it is forced uphill
// (orographic rain), leaving a rain shadow behind ranges. Biomes then follow a Whittaker-style
// temperature x moisture lookup, with elevation deciding hills and mountains.
import type { Grid } from './grid.ts';

/** The catalogue's terrain tags (plus water). */
export type Terrain = 'plains' | 'pasture' | 'forest' | 'hills' | 'mountain' | 'coast';
export type Biome = Terrain | 'water';

/** Share of each terrain in all land (design 7.1, placeholders). */
export const TERRAIN_MIX: Readonly<Record<Terrain, number>> = Object.freeze({
  plains: 0.25, pasture: 0.18, forest: 0.25, hills: 0.15, mountain: 0.08, coast: 0.09,
});

export interface Climate {
  /** Latitude in degrees per row (north positive). */
  latitude: Float32Array;
  temperature: Float32Array;
  rain: Float32Array;
}

interface Air {
  humid: number;
  prev: number;
}

/** One cell of a wind lap: air gains moisture over water and drops it on land, most where it climbs. */
interface RainFields {
  h: Float32Array;
  water: Uint8Array;
  temperature: Float32Array;
  rain: Float32Array;
}

function advanceAir(air: Air, i: number, record: boolean, zonal: number, { h, water, temperature, rain }: RainFields): void {
  if (water[i]) {
    air.humid = Math.min(1, air.humid + (temperature[i]! > 0 ? 0.22 : 0.1));
    if (record) rain[i] = 0.3 * air.humid;
    air.prev = Number.NaN;
    return;
  }
  // Coming ashore is not a climb; slopes inland are (orographic lift).
  const climb = Number.isNaN(air.prev) ? 0 : Math.max(0, h[i]! - air.prev);
  const fall = Math.min(air.humid, air.humid * (0.055 + 2.6 * climb));
  air.humid = Math.max(0, air.humid - fall * 0.9);
  if (record) rain[i] = Math.max(0, fall + zonal);
  air.prev = h[i]!;
}

function rainRow(grid: Grid, fields: RainFields, row: number, lat: number): void {
  const westward = lat < 30 || lat > 60;
  // Zonal background: wet near the equator (ITCZ), dry subtropics, wetter mid-latitudes.
  const zonal = 0.35 * Math.exp(-((lat / 9) ** 2)) - 0.18 * Math.exp(-(((lat - 27) / 8) ** 2)) + 0.08 * Math.exp(-(((lat - 50) / 10) ** 2));
  // The world wraps east-west, so air goes round: a first lap spins up the humidity, the second
  // records rain.
  const air: Air = { humid: 0.5, prev: Number.NaN };
  for (let k = 0; k < 2 * grid.cols; k++) {
    const lap = k % grid.cols, col = westward ? grid.cols - 1 - lap : lap, i = row * grid.cols + col;
    advanceAir(air, i, k >= grid.cols, zonal, fields);
  }
}

/** Air also mixes north and south a little: smooth rainfall over neighbours once. */
function smoothRain(grid: Grid, rain: Float32Array): Float32Array {
  const smooth = rain.slice();
  for (let i = 0; i < grid.size; i++) {
    let sum = rain[i]! * 2, w = 2;
    for (let n = 0; n < 6; n++) { const j = grid.nb[i * 6 + n]!; if (j >= 0) { sum += rain[j]!; w++; } }
    smooth[i] = sum / w;
  }
  return smooth;
}

export function climate(grid: Grid, h: Float32Array, water: Uint8Array, sea: number, peak: number, latTop: number, latBottom: number): Climate {
  const latitude = new Float32Array(grid.rows), temperature = new Float32Array(grid.size), rain = new Float32Array(grid.size);
  for (let row = 0; row < grid.rows; row++) latitude[row] = latTop + (latBottom - latTop) * row / Math.max(1, grid.rows - 1);
  for (let i = 0; i < grid.size; i++) {
    const lat = latitude[Math.floor(i / grid.cols)]!, height = Math.max(0, (h[i]! - sea) / Math.max(1e-6, peak - sea));
    temperature[i] = 28 - 0.52 * Math.abs(lat) - 24 * height;
  }
  const fields: RainFields = { h, water, temperature, rain };
  for (let row = 0; row < grid.rows; row++) rainRow(grid, fields, row, Math.abs(latitude[row]!));
  return { latitude, temperature, rain: smoothRain(grid, rain) };
}

/** The land cells, lowest value first. */
const byValue = (cells: number[], value: (i: number) => number): number[] =>
  [...cells].sort((a, b) => value(a) - value(b) || a - b);

/**
 * Terrain by rank within each part of the land, so that the shares of `TERRAIN_MIX` come out in every
 * one: the highest land is mountain, then hills. Low land at the open sea is coast where it is driest
 * and forest beyond the share of coast. Inland the wettest is forest (cold land sooner), the driest
 * pasture, the rest plains.
 */
export function biomes(h: Float32Array, parts: number[][], shore: Uint8Array, c: Climate): Biome[] {
  const out: Biome[] = Array.from(h, () => 'water');
  for (const cells of parts) paintPart(out, cells, h, shore, c);
  return out;
}

function paintPart(out: Biome[], cells: number[], h: Float32Array, shore: Uint8Array, c: Climate): void {
  const count = (share: number): number => Math.round(share * cells.length);
  const paint = (some: number[], terrain: Terrain): void => some.forEach((i) => { out[i] = terrain; });
  const wet = (i: number): number => c.rain[i]! + (c.temperature[i]! < 4 ? 0.03 : 0);

  const high = byValue(cells, (i) => -h[i]!), peaks = count(TERRAIN_MIX.mountain), slopes = peaks + count(TERRAIN_MIX.hills);
  paint(high.slice(0, peaks), 'mountain');
  paint(high.slice(peaks, slopes), 'hills');
  const low = high.slice(slopes), seaside = byValue(low.filter((i) => shore[i]), wet), beach = count(TERRAIN_MIX.coast);
  paint(seaside.slice(0, beach), 'coast');
  paint(seaside.slice(beach), 'forest');
  const inland = byValue(low.filter((i) => !shore[i]), wet);
  const woods = Math.max(0, count(TERRAIN_MIX.forest) - Math.max(0, seaside.length - beach));
  const dry = Math.min(count(TERRAIN_MIX.pasture), inland.length - Math.min(woods, inland.length));
  paint(inland, 'plains');
  paint(inland.slice(0, dry), 'pasture');
  if (woods) paint(inland.slice(-woods), 'forest');
}
